use super::*;

impl DockerModule {
    /// Lightweight polling refresh: only the container list, so states stay live
    /// without re-listing images/networks/volumes every few seconds.
    pub(super) fn refresh_containers(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = client.list_containers().await.map_err(|e| e.to_string());
            let _ = tx.send(Action::Docker(DockerAction::ContainersLoaded(res)));
        });
    }

    pub(super) fn on_tick(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.auto_refresh_ticks = self.auto_refresh_ticks.wrapping_add(1);
        if self.auto_refresh_ticks < AUTO_REFRESH_TICKS {
            return;
        }
        self.auto_refresh_ticks = 0;
        if self.modal != DockerModal::None
            || self.confirm_modal.is_some()
            || self.filter_mode
            || self.log_search_mode
            || !matches!(
                self.sub_tab,
                DockerSubTab::Containers | DockerSubTab::Compose
            )
        {
            return;
        }
        self.refresh_containers(tx);
    }

    pub(super) fn refresh_all(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.client.is_none() {
            let spec = match find_connection(&self.connections, &self.active_connection) {
                Some(found) => found,
                None => {
                    self.active_connection = DEFAULT_CONTEXT_NAME.to_string();
                    ConnectionSpec::default()
                }
            };
            if spec
                .host
                .as_deref()
                .is_some_and(|host| host.starts_with(SCHEME_SSH))
            {
                let tx = tx.clone();
                tokio::spawn(async move {
                    match DockerClient::connect_to(&spec).await {
                        Ok(client) => {
                            let _ = tx.send(Action::Docker(DockerAction::ConnectionChanged {
                                name: spec.name.clone(),
                                result: Ok(client),
                            }));
                        }
                        Err(e) => {
                            let _ = tx.send(Action::Notify {
                                message: format!("Connection to {} failed: {e}", spec.name),
                                is_error: true,
                            });
                        }
                    }
                });
                return;
            }
            self.client = DockerClient::connect_to_sync(&spec).ok();
        }
        let Some(client) = self.client.clone() else {
            self.connected = false;
            let _ = tx.send(Action::Docker(DockerAction::Connected(false)));
            return;
        };

        let tx_c = tx.clone();
        let client_c = client.clone();
        tokio::spawn(async move {
            match client_c.ping().await {
                Ok(()) => {
                    let _ = tx_c.send(Action::Docker(DockerAction::Connected(true)));
                    let res = client_c.list_containers().await.map_err(|e| e.to_string());
                    let _ = tx_c.send(Action::Docker(DockerAction::ContainersLoaded(res)));
                }
                Err(_) => {
                    let _ = tx_c.send(Action::Docker(DockerAction::Connected(false)));
                }
            }
        });

        let tx_i = tx.clone();
        let client_i = client.clone();
        tokio::spawn(async move {
            if client_i.ping().await.is_ok() {
                let res = client_i.list_images().await.map_err(|e| e.to_string());
                let _ = tx_i.send(Action::Docker(DockerAction::ImagesLoaded(res)));
            }
        });

        let tx_n = tx.clone();
        let client_n = client.clone();
        tokio::spawn(async move {
            if client_n.ping().await.is_ok() {
                let res = client_n.list_networks().await.map_err(|e| e.to_string());
                let _ = tx_n.send(Action::Docker(DockerAction::NetworksLoaded(res)));
            }
        });

        let tx_v = tx.clone();
        tokio::spawn(async move {
            if client.ping().await.is_ok() {
                let res = client.list_volumes().await.map_err(|e| e.to_string());
                let _ = tx_v.send(Action::Docker(DockerAction::VolumesLoaded(res)));
            }
        });
    }

    pub(super) fn stop_container_streams(&mut self) {
        if let Some(cancel) = self.log_cancel.take() {
            cancel.cancel();
        }
        if let Some(cancel) = self.stats_cancel.take() {
            cancel.cancel();
        }
        self.active_log_container = None;
        self.stats = None;
        self.stats_error = None;
        self.cpu_history.clear();
        self.mem_history.clear();
    }

    pub(super) fn on_container_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(c) = self.selected_container().cloned() else {
            return;
        };

        if self.active_log_container.as_deref() == Some(&c.id) {
            return;
        }

        // Cancel previous log + stats streams
        if let Some(cancel) = self.log_cancel.take() {
            cancel.cancel();
        }
        if let Some(cancel) = self.stats_cancel.take() {
            cancel.cancel();
        }

        self.logs.clear();
        self.log_scroll = 0;
        self.log_search.clear();
        self.log_search_mode = false;
        self.log_match_pos = None;
        self.inspect_detail = None;
        self.inspect_scroll = 0;
        self.stats = None;
        self.stats_error = None;
        self.cpu_history.clear();
        self.mem_history.clear();
        self.active_log_container = Some(c.id.clone());

        let Some(client) = self.client.clone() else {
            return;
        };

        // Start log stream
        let cancel = CancellationToken::new();
        self.log_cancel = Some(cancel.clone());
        let tx_logs = tx.clone();
        let cid_logs = c.id.clone();
        let client_logs = client.clone();
        tokio::spawn(async move {
            client_logs.stream_logs(cid_logs, tx_logs, cancel).await;
        });

        // Start live stats stream
        let stats_cancel = CancellationToken::new();
        self.stats_cancel = Some(stats_cancel.clone());
        let tx_stats = tx.clone();
        let cid_stats = c.id.clone();
        let client_stats = client.clone();
        tokio::spawn(async move {
            client_stats
                .stream_stats(cid_stats, tx_stats, stats_cancel)
                .await;
        });

        // Load inspect details
        let tx_inspect = tx.clone();
        let cid_inspect = c.id;
        tokio::spawn(async move {
            let res = client
                .inspect_container(&cid_inspect)
                .await
                .map_err(|e| e.to_string());
            let _ = tx_inspect.send(Action::Docker(DockerAction::DetailLoaded {
                container_id: cid_inspect,
                result: res,
            }));
        });
    }

    pub(super) fn on_image_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(img) = self.selected_image().cloned() else {
            self.image_detail = None;
            self.image_detail_error = None;
            self.active_image_id = None;
            return;
        };
        if self.active_image_id.as_deref() == Some(img.id.as_str()) && self.image_detail.is_some() {
            return;
        }
        self.active_image_id = Some(img.id.clone());
        self.image_detail = None;
        self.image_detail_error = None;
        self.inspect_scroll = 0;

        let Some(client) = self.client.clone() else {
            return;
        };
        let tx = tx.clone();
        let image_id = img.id.clone();
        tokio::spawn(async move {
            let res = client
                .inspect_image(&image_id)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Action::Docker(DockerAction::ImageDetailLoaded {
                image_id,
                result: res,
            }));
        });
    }

    pub(super) fn log_matches(&self) -> Vec<usize> {
        let q = self.log_search.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.logs
            .iter()
            .enumerate()
            .filter_map(|(idx, line)| line.to_lowercase().contains(&q).then_some(idx))
            .collect()
    }

    pub(super) fn jump_log_match(&mut self, forward: bool) {
        let matches = self.log_matches();
        if matches.is_empty() {
            self.log_match_pos = None;
            return;
        }
        let next_pos = if forward {
            match self.log_match_pos {
                Some(pos) if pos < matches.len() => (pos + 1) % matches.len(),
                _ => matches
                    .iter()
                    .position(|&ln| ln as u16 >= self.log_scroll)
                    .unwrap_or(0),
            }
        } else {
            match self.log_match_pos {
                Some(pos) if pos < matches.len() => (pos + matches.len() - 1) % matches.len(),
                _ => matches
                    .iter()
                    .rposition(|&ln| ln as u16 <= self.log_scroll)
                    .unwrap_or(matches.len() - 1),
            }
        };
        self.log_match_pos = Some(next_pos);
        self.auto_follow = false;
        self.log_scroll = matches[next_pos] as u16;
    }

    pub(super) fn start_pull(&mut self, image: String, tx: &mpsc::UnboundedSender<Action>) {
        let image = image.trim().to_string();
        if image.is_empty() {
            return;
        }
        if let Some(cancel) = self.pull_cancel.take() {
            cancel.cancel();
        }
        let Some(client) = self.client.clone() else {
            let _ = tx.send(Action::Notify {
                message: "Docker daemon not connected".to_string(),
                is_error: true,
            });
            return;
        };
        let cancel = CancellationToken::new();
        self.pull_cancel = Some(cancel.clone());
        self.pull_image = Some(image.clone());
        self.pull_status = Some(format!("Pulling {image}..."));
        let tx = tx.clone();
        tokio::spawn(async move {
            client.pull_image(image, tx, cancel).await;
        });
    }

    pub(super) fn start_exec(&mut self, command: String, tx: &mpsc::UnboundedSender<Action>) {
        let command = command.trim().to_string();
        if command.is_empty() {
            return;
        }
        let Some(client) = self.client.clone() else {
            let _ = tx.send(Action::Notify {
                message: "Docker daemon not connected".to_string(),
                is_error: true,
            });
            return;
        };
        let Some(c) = self.selected_container().cloned() else {
            let _ = tx.send(Action::Notify {
                message: "No container selected".to_string(),
                is_error: true,
            });
            return;
        };
        if !c.state.eq_ignore_ascii_case("running") {
            let _ = tx.send(Action::Notify {
                message: "Container must be running to exec".to_string(),
                is_error: true,
            });
            return;
        }

        self.pending_exec = Some((c.id.clone(), command.clone()));
        self.modal = DockerModal::ExecOutput {
            container: c.name.clone(),
            command: command.clone(),
            output: String::new(),
            scroll: 0,
            is_error: false,
            running: true,
        };

        let tx = tx.clone();
        tokio::spawn(async move {
            let res = client
                .exec_command(&c.id, &command)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Action::Docker(DockerAction::ExecFinished {
                container_id: c.id,
                command,
                result: res,
            }));
        });
    }

    pub(super) fn toggle_pause(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let Some(c) = self.selected_container().cloned() else {
            return;
        };
        let state = c.state.to_ascii_lowercase();
        if state != "running" && state != "paused" {
            let _ = tx.send(Action::Notify {
                message: "Container must be running or paused".to_string(),
                is_error: true,
            });
            return;
        }
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = if state == "paused" {
                client.unpause_container(&c.id).await
            } else {
                client.pause_container(&c.id).await
            };
            match res {
                Ok(()) => {
                    let verb = if state == "paused" {
                        "Unpaused"
                    } else {
                        "Paused"
                    };
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("{verb} container {}", c.name),
                        is_error: false,
                    }));
                }
                Err(e) => {
                    let verb = if state == "paused" {
                        "Unpause"
                    } else {
                        "Pause"
                    };
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("{verb} failed: {e}"),
                        is_error: true,
                    }));
                }
            }
        });
    }

    pub(super) fn move_selection(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        match self.sub_tab {
            DockerSubTab::Containers => {
                let len = if self.is_tree_mode() {
                    self.container_tree_rows().len()
                } else {
                    self.filtered_containers().len()
                };
                if len == 0 {
                    self.container_table_state.select(None);
                    return;
                }
                let current = self.container_table_state.selected().unwrap_or(0) as isize;
                let next = (current + delta).clamp(0, len as isize - 1) as usize;
                self.container_table_state.select(Some(next));
                self.on_container_selected(tx);
            }
            DockerSubTab::Images => {
                let len = self.filtered_images().len();
                if len == 0 {
                    self.image_table_state.select(None);
                    return;
                }
                let current = self.image_table_state.selected().unwrap_or(0) as isize;
                let next = (current + delta).clamp(0, len as isize - 1) as usize;
                self.image_table_state.select(Some(next));
                self.on_image_selected(tx);
            }
            DockerSubTab::Networks => {
                let len = self.filtered_networks().len();
                if len == 0 {
                    self.network_table_state.select(None);
                    return;
                }
                let current = self.network_table_state.selected().unwrap_or(0) as isize;
                let next = (current + delta).clamp(0, len as isize - 1) as usize;
                self.network_table_state.select(Some(next));
            }
            DockerSubTab::Volumes => {
                let len = self.filtered_volumes().len();
                if len == 0 {
                    self.volume_table_state.select(None);
                    return;
                }
                let current = self.volume_table_state.selected().unwrap_or(0) as isize;
                let next = (current + delta).clamp(0, len as isize - 1) as usize;
                self.volume_table_state.select(Some(next));
            }
            DockerSubTab::Compose => {
                self.move_compose_selection(delta, tx);
            }
        }
    }

    pub(super) fn toggle_start_stop(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let Some(c) = self.selected_container().cloned() else {
            return;
        };
        // Ignore repeated presses while an operation on the same container is in flight
        if self.pending_toggle.as_deref() == Some(c.id.as_str()) {
            return;
        }
        self.pending_toggle = Some(c.id.clone());

        let tx = tx.clone();
        let state = c.state.to_lowercase();
        let is_running = state == "running";
        let is_paused = state == "paused";
        let verb_ing = if is_running {
            "Stopping"
        } else if is_paused {
            "Unpausing"
        } else {
            "Starting"
        };
        let _ = tx.send(Action::Notify {
            message: format!("{verb_ing} container {}...", c.name),
            is_error: false,
        });

        tokio::spawn(async move {
            let res = if is_running {
                client.stop_container(&c.id).await
            } else if is_paused {
                client.unpause_container(&c.id).await
            } else {
                client.start_container(&c.id).await
            };

            match res {
                Ok(()) => {
                    let verb = if is_running {
                        "Stopped"
                    } else if is_paused {
                        "Unpaused"
                    } else {
                        "Started"
                    };
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("{verb} container {}", c.name),
                        is_error: false,
                    }));
                }
                Err(e) => {
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("Failed: {e}"),
                        is_error: true,
                    }));
                }
            }
        });
    }

    pub(super) fn restart_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let Some(c) = self.selected_container().cloned() else {
            return;
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            match client.restart_container(&c.id).await {
                Ok(()) => {
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("Restarted container {}", c.name),
                        is_error: false,
                    }));
                }
                Err(e) => {
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("Restart failed: {e}"),
                        is_error: true,
                    }));
                }
            }
        });
    }

    pub(super) fn execute_confirm(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(target) = self.confirm_modal.take() else {
            return;
        };
        let Some(client) = self.client.clone() else {
            return;
        };
        let tx = tx.clone();

        tokio::spawn(async move {
            match target {
                ConfirmTarget::Container { id, name } => {
                    match client.remove_container(&id, true).await {
                        Ok(()) => {
                            let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                                message: format!("Removed container {name}"),
                                is_error: false,
                            }));
                        }
                        Err(e) => {
                            let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                                message: format!("Remove failed: {e}"),
                                is_error: true,
                            }));
                        }
                    }
                }
                ConfirmTarget::Image { id, name } => match client.remove_image(&id, true).await {
                    Ok(()) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Removed image {name}"),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Remove image failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
                ConfirmTarget::Network { id, name } => match client.remove_network(&id).await {
                    Ok(()) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Removed network {name}"),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Remove network failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
                ConfirmTarget::ComposeDown { project } => {
                    let name = project.name.clone();
                    match client.run_compose(&project, ComposeAction::Down).await {
                        Ok(_) => {
                            let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                                message: format!("Stopped compose project {name}"),
                                is_error: false,
                            }));
                        }
                        Err(e) => {
                            let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                                message: format!("Compose down failed: {e}"),
                                is_error: true,
                            }));
                        }
                    }
                }
                ConfirmTarget::Volume { name } => match client.remove_volume(&name).await {
                    Ok(()) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Removed volume {name}"),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Remove volume failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
                ConfirmTarget::PruneContainers => match client.prune_containers().await {
                    Ok((n, bytes)) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!(
                                "Pruned {n} containers, reclaimed {}",
                                format_bytes_adaptive(bytes)
                            ),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Prune containers failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
                ConfirmTarget::PruneImages => match client.prune_images().await {
                    Ok((n, bytes)) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!(
                                "Pruned {n} images, reclaimed {}",
                                format_bytes_adaptive(bytes)
                            ),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Prune images failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
                ConfirmTarget::PruneVolumes => match client.prune_volumes().await {
                    Ok((n, bytes)) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!(
                                "Pruned {n} volumes, reclaimed {}",
                                format_bytes_adaptive(bytes)
                            ),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Prune volumes failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
                ConfirmTarget::PruneNetworks => match client.prune_networks().await {
                    Ok(n) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Pruned {n} networks"),
                            is_error: false,
                        }));
                    }
                    Err(e) => {
                        let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                            message: format!("Prune networks failed: {e}"),
                            is_error: true,
                        }));
                    }
                },
            }
        });
    }
}
