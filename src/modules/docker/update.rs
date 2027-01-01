use super::*;

const CMD_PULL: &str = "pull";
const CMD_EXEC: &str = "exec";
const CMD_CP: &str = "cp";
const CMD_REFRESH: &str = "r";
const CMD_REFRESH_LONG: &str = "refresh";
const CMD_NETWORKS: &str = "networks";
const CMD_NETS: &str = "nets";
const CMD_VOLUMES: &str = "volumes";
const CMD_VOLS: &str = "vols";
const CMD_COMPOSE: &str = "compose";
const CMD_PROJECTS: &str = "projects";
const CMD_COMPOSE_PROJECTS: &str = "compose-projects";
const CMD_COMPOSE_UP: &str = "cup";
const CMD_COMPOSE_DOWN: &str = "cdown";
const CMD_COMPOSE_RESTART: &str = "crestart";
const CMD_COMPOSE_LOGS: &str = "clogs";
const CMD_CONTEXT: &str = "context";
const CMD_BACKEND: &str = "backend";
const CMD_RUN: &str = "run";
const CMD_PRUNE: &str = "prune";
const CMD_SAVE_LOGS: &str = "savelogs";
const CMD_SAVE_LOGS_SHORT: &str = "wlogs";

impl DockerModule {
    pub(super) fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if cmd == "ai" {
            self.request_ai_log_summary(tx);
            return true;
        }
        if let Some(rest) = cmd.strip_prefix(CMD_PULL) {
            let arg = rest.trim();
            if arg.is_empty() {
                self.sub_tab = DockerSubTab::Images;
                self.modal = DockerModal::Pull {
                    buffer: String::new(),
                };
            } else {
                self.start_pull(arg.to_string(), tx);
            }
            return true;
        }
        if let Some(rest) = cmd
            .strip_prefix(CMD_SAVE_LOGS)
            .or_else(|| cmd.strip_prefix(CMD_SAVE_LOGS_SHORT))
        {
            let arg = rest.trim();
            if arg.is_empty() {
                self.open_save_logs(tx);
            } else {
                self.save_logs_to_file(arg, tx);
            }
            return true;
        }

        if let Some(rest) = cmd.strip_prefix(CMD_EXEC) {
            let arg = rest.trim();
            if arg.is_empty() {
                if let Some(c) = self.selected_container() {
                    if c.state.eq_ignore_ascii_case("running") {
                        self.modal = DockerModal::Exec {
                            buffer: String::new(),
                        };
                    } else {
                        let _ = tx.send(Action::Notify {
                            message: "Container must be running to exec".to_string(),
                            is_error: true,
                        });
                    }
                }
            } else {
                self.start_exec(arg.to_string(), tx);
            }
            return true;
        }

        if let Some(rest) = cmd.strip_prefix(CMD_CP) {
            let arg = rest.trim();
            self.sub_tab = DockerSubTab::Containers;
            if arg.is_empty() {
                self.open_file_browser(CONTAINER_ROOT.to_string(), tx);
            } else {
                self.open_file_browser(arg.to_string(), tx);
            }
            return true;
        }

        if let Some(rest) = cmd
            .strip_prefix(CMD_CONTEXT)
            .or_else(|| cmd.strip_prefix(CMD_BACKEND))
        {
            let arg = rest.trim();
            if arg.is_empty() {
                self.open_backend_selector();
            } else {
                self.switch_connection(arg.to_string(), tx);
            }
            return true;
        }

        match cmd {
            CMD_REFRESH | CMD_REFRESH_LONG => {
                self.refresh_all(tx);
                true
            }
            CMD_NETWORKS | CMD_NETS => {
                self.sub_tab = DockerSubTab::Networks;
                self.focus = FocusPane::List;
                self.stop_container_streams();
                true
            }
            CMD_VOLUMES | CMD_VOLS => {
                self.sub_tab = DockerSubTab::Volumes;
                self.focus = FocusPane::List;
                self.stop_container_streams();
                true
            }
            CMD_COMPOSE => {
                let prev = self.container_selection_key();
                self.sub_tab = DockerSubTab::Containers;
                self.focus = FocusPane::List;
                self.group_by_compose = !self.group_by_compose;
                self.select_container_by_key(prev);
                self.on_container_selected(tx);
                true
            }
            CMD_PROJECTS | CMD_COMPOSE_PROJECTS => {
                self.open_compose_tab(tx);
                true
            }
            CMD_COMPOSE_UP => {
                self.open_compose_tab(tx);
                self.start_compose_action(ComposeAction::Up, tx);
                true
            }
            CMD_COMPOSE_DOWN => {
                self.open_compose_tab(tx);
                self.confirm_compose_down(tx);
                true
            }
            CMD_COMPOSE_RESTART => {
                self.open_compose_tab(tx);
                self.start_compose_action(ComposeAction::Restart, tx);
                true
            }
            CMD_COMPOSE_LOGS => {
                self.open_compose_tab(tx);
                self.start_compose_action(ComposeAction::Logs, tx);
                true
            }
            CMD_RUN => {
                self.sub_tab = DockerSubTab::Containers;
                self.focus = FocusPane::List;
                self.modal = DockerModal::Run {
                    focus: 0,
                    fields: Default::default(),
                };
                true
            }
            CMD_PRUNE => {
                self.confirm_modal = Some(match self.sub_tab {
                    DockerSubTab::Containers => ConfirmTarget::PruneContainers,
                    DockerSubTab::Images => ConfirmTarget::PruneImages,
                    DockerSubTab::Networks => ConfirmTarget::PruneNetworks,
                    DockerSubTab::Volumes => ConfirmTarget::PruneVolumes,
                    DockerSubTab::Compose => ConfirmTarget::PruneContainers,
                });
                true
            }
            _ => false,
        }
    }
}

impl DockerModule {
    pub(super) fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        if matches!(action, Action::Tick) {
            self.on_tick(tx);
            return;
        }
        let Action::Docker(d_action) = action else {
            return;
        };

        match d_action {
            DockerAction::AiChunk { seq, chunk } => {
                if let Some(viewer) = &mut self.ai_viewer
                    && viewer.seq == *seq
                    && viewer.loading
                {
                    viewer.append_chunk(chunk);
                }
            }
            DockerAction::AiFinished { seq, result } => {
                if let Some(viewer) = &mut self.ai_viewer
                    && viewer.seq == *seq
                {
                    viewer.finish(result.clone());
                }
            }
            DockerAction::Connected(ok) => {
                self.connected = *ok;
                if !ok {
                    self.on_connection_failed(tx);
                }
            }
            DockerAction::ContainersLoaded(Ok(items)) => {
                let prev_key = self.container_selection_key().or_else(|| {
                    self.restore_container_id
                        .take()
                        .map(ContainerSelectionKey::Container)
                });
                self.containers = items.clone();
                self.remember_compose_projects();
                self.select_container_by_key(prev_key);
                let projects = self.compose_projects();
                if projects.is_empty() {
                    self.compose_table_state.select(None);
                } else if self.compose_table_state.selected().is_none() {
                    self.compose_table_state.select(Some(0));
                }
                // Polling must not start container log/stats streams from another sub-tab.
                if self.sub_tab == DockerSubTab::Containers {
                    self.on_container_selected(tx);
                }
            }
            DockerAction::ContainersLoaded(Err(err)) => {
                let _ = tx.send(Action::Notify {
                    message: format!("Docker error: {err}"),
                    is_error: true,
                });
            }
            DockerAction::ImagesLoaded(Ok(items)) => {
                let prev_id = self.selected_image().map(|i| i.id.clone());
                self.images = items.clone();
                let filtered = self.filtered_images();
                if filtered.is_empty() {
                    self.image_table_state.select(None);
                } else if let Some(pid) = prev_id {
                    let pos = filtered.iter().position(|i| i.id == pid).unwrap_or(0);
                    self.image_table_state.select(Some(pos));
                } else if self.image_table_state.selected().is_none() {
                    self.image_table_state.select(Some(0));
                }
                if self.sub_tab == DockerSubTab::Images {
                    self.on_image_selected(tx);
                }
            }
            DockerAction::ImagesLoaded(Err(_)) => {}
            DockerAction::NetworksLoaded(Ok(items)) => {
                let prev_id = self.selected_network().map(|n| n.id.clone());
                self.networks = items.clone();
                let filtered = self.filtered_networks();
                if filtered.is_empty() {
                    self.network_table_state.select(None);
                } else if let Some(pid) = prev_id {
                    let pos = filtered.iter().position(|n| n.id == pid).unwrap_or(0);
                    self.network_table_state.select(Some(pos));
                } else if self.network_table_state.selected().is_none() {
                    self.network_table_state.select(Some(0));
                }
            }
            DockerAction::NetworksLoaded(Err(_)) => {}
            DockerAction::VolumesLoaded(Ok(items)) => {
                let prev_name = self.selected_volume().map(|v| v.name.clone());
                self.volumes = items.clone();
                let filtered = self.filtered_volumes();
                if filtered.is_empty() {
                    self.volume_table_state.select(None);
                } else if let Some(pname) = prev_name {
                    let pos = filtered.iter().position(|v| v.name == pname).unwrap_or(0);
                    self.volume_table_state.select(Some(pos));
                } else if self.volume_table_state.selected().is_none() {
                    self.volume_table_state.select(Some(0));
                }
            }
            DockerAction::VolumesLoaded(Err(_)) => {}
            DockerAction::DetailLoaded {
                container_id,
                result,
            } => {
                if self.active_log_container.as_deref() == Some(container_id.as_str())
                    && let Ok(detail) = result
                {
                    self.inspect_detail = Some(detail.clone());
                }
            }
            DockerAction::LogLines {
                container_id,
                lines,
            } => {
                if self.active_log_container.as_deref() == Some(container_id.as_str()) {
                    append_log_lines(&mut self.logs, lines.iter().cloned());
                    self.log_match_pos = None;
                }
            }
            DockerAction::LogStreamEnded {
                container_id,
                error: Some(err),
            } => {
                if self.active_log_container.as_deref() == Some(container_id.as_str()) {
                    self.logs.push_back(format!("[stream ended: {err}]"));
                }
            }
            DockerAction::LogStreamEnded { error: None, .. } => {}
            DockerAction::OperationFinished { message, is_error } => {
                self.pending_toggle = None;
                let _ = tx.send(Action::Notify {
                    message: message.clone(),
                    is_error: *is_error,
                });
                if !is_error {
                    self.stop_container_streams();
                    self.refresh_all(tx);
                }
            }
            DockerAction::StatsUpdated {
                container_id,
                result,
            } => {
                if self.active_log_container.as_deref() == Some(container_id.as_str()) {
                    match result {
                        Ok(stats) => {
                            self.stats_error = None;
                            self.cpu_history
                                .push(stats.cpu_percent.clamp(0.0, 100.0).round() as u64);
                            self.mem_history
                                .push(stats.mem_percent.clamp(0.0, 100.0).round() as u64);
                            if self.cpu_history.len() > 60 {
                                self.cpu_history.remove(0);
                            }
                            if self.mem_history.len() > 60 {
                                self.mem_history.remove(0);
                            }
                            self.stats = Some(stats.clone());
                        }
                        Err(err) => {
                            self.stats_error = Some(err.clone());
                        }
                    }
                }
            }
            DockerAction::ImageDetailLoaded { image_id, result } => {
                if self.active_image_id.as_deref() == Some(image_id.as_str()) {
                    match result {
                        Ok(detail) => {
                            self.image_detail = Some(detail.clone());
                            self.image_detail_error = None;
                        }
                        Err(err) => {
                            self.image_detail = None;
                            self.image_detail_error = Some(err.clone());
                        }
                    }
                }
            }
            DockerAction::PullProgress { image, status } => {
                if self.pull_image.as_deref() == Some(image.as_str()) {
                    self.pull_status = Some(format!("Pulling {image}: {status}"));
                }
            }
            DockerAction::PullFinished { image, result } => {
                if self.pull_image.as_deref() != Some(image.as_str()) {
                    return;
                }
                self.pull_image = None;
                self.pull_status = None;
                self.pull_cancel = None;
                match result {
                    Ok(()) => {
                        let _ = tx.send(Action::Notify {
                            message: format!("Pulled image {image}"),
                            is_error: false,
                        });
                        self.refresh_all(tx);
                    }
                    Err(err) => {
                        let _ = tx.send(Action::Notify {
                            message: format!("Pull failed: {err}"),
                            is_error: true,
                        });
                    }
                }
            }
            DockerAction::ExecFinished {
                container_id,
                command,
                result,
            } => {
                let matches_pending = self
                    .pending_exec
                    .as_ref()
                    .is_some_and(|(id, cmd)| id == container_id && cmd == command);
                if matches_pending {
                    self.pending_exec = None;
                }
                if let DockerModal::ExecOutput {
                    container: _,
                    command: modal_cmd,
                    output,
                    running,
                    is_error,
                    ..
                } = &mut self.modal
                    && modal_cmd == command
                {
                    *running = false;
                    match result {
                        Ok(text) => {
                            *output = if text.is_empty() {
                                "(no output)".to_string()
                            } else {
                                text.clone()
                            };
                            *is_error = false;
                        }
                        Err(err) => {
                            *output = err.clone();
                            *is_error = true;
                        }
                    }
                }
            }
            DockerAction::FileListLoaded { request_id, result } => {
                let matches = self
                    .file_browser
                    .as_ref()
                    .is_some_and(|b| b.request_id == *request_id);
                if !matches {
                    return;
                }
                if let Some(browser) = &mut self.file_browser {
                    browser.loading = false;
                    match result {
                        Ok(entries) => {
                            browser.entries = entries.clone();
                            browser.selected = browser
                                .selected
                                .min(browser.entries.len().saturating_sub(1));
                            browser.status = None;
                        }
                        Err(err) => {
                            browser.entries.clear();
                            browser.selected = 0;
                            browser.status = Some(err.clone());
                        }
                    }
                }
            }
            DockerAction::ComposeLogLines { project, lines } => {
                if self.active_compose_project.as_deref() == Some(project.as_str()) {
                    append_compose_log_lines(&mut self.compose_logs, lines.iter().cloned());
                }
            }
            DockerAction::ComposeLogEnded {
                project,
                error: Some(err),
            } => {
                if self.active_compose_project.as_deref() == Some(project.as_str()) {
                    self.compose_logs
                        .push_back(format!("[compose logs ended: {err}]"));
                }
            }
            DockerAction::ComposeLogEnded { error: None, .. } => {}
            DockerAction::ComposeOperationFinished {
                project,
                action,
                result,
            } => {
                if let DockerModal::ComposeOutput {
                    project: modal_project,
                    action: modal_action,
                    output,
                    running,
                    is_error,
                    ..
                } = &mut self.modal
                    && modal_project == project
                    && modal_action == action
                {
                    *running = false;
                    match result {
                        Ok(text) => {
                            *output = if text.is_empty() {
                                "(no output)".to_string()
                            } else {
                                text.clone()
                            };
                            *is_error = false;
                        }
                        Err(err) => {
                            *output = err.clone();
                            *is_error = true;
                        }
                    }
                }
                if result.is_ok() {
                    self.refresh_all(tx);
                }
            }
            DockerAction::ConnectionChanged { name, result } => match result {
                Ok(client) => {
                    self.client = Some(client.clone());
                    self.connected = true;
                    self.failed_connections.clear();
                    self.active_connection = name.clone();
                    self.restore_connection = Some(name.clone());
                    self.stop_container_streams();
                    self.stop_compose_logs();
                    self.containers.clear();
                    self.images.clear();
                    self.networks.clear();
                    self.volumes.clear();
                    self.logs.clear();
                    self.compose_logs.clear();
                    self.file_browser = None;
                    self.modal = DockerModal::None;
                    let _ = tx.send(Action::Notify {
                        message: format!("Connected to {name}"),
                        is_error: false,
                    });
                    self.refresh_all(tx);
                }
                Err(err) => {
                    let _ = tx.send(Action::Notify {
                        message: format!("Connection to {name} failed: {err}"),
                        is_error: true,
                    });
                }
            },
        }
    }
}

fn append_log_lines(
    logs: &mut std::collections::VecDeque<String>,
    lines: impl IntoIterator<Item = String>,
) {
    for line in lines {
        if logs.len() >= MAX_LOG_LINES {
            logs.pop_front();
        }
        logs.push_back(line);
    }
}

fn append_compose_log_lines(
    logs: &mut std::collections::VecDeque<String>,
    lines: impl IntoIterator<Item = String>,
) {
    for line in lines {
        if logs.len() >= MAX_COMPOSE_LOG_LINES {
            logs.pop_front();
        }
        logs.push_back(line);
    }
}

#[cfg(test)]
mod batch_log_tests {
    use super::*;

    #[tokio::test]
    async fn batched_log_lines_append_and_cap() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);
        module.active_log_container = Some("abc".to_string());
        module.log_match_pos = Some(0);
        let lines: Vec<String> = (0..(MAX_LOG_LINES + 5))
            .map(|i| format!("line {i}"))
            .collect();
        module.update(
            &Action::Docker(DockerAction::LogLines {
                container_id: "abc".to_string(),
                lines,
            }),
            &tx,
        );
        assert_eq!(module.logs.len(), MAX_LOG_LINES);
        assert_eq!(module.logs.front().map(String::as_str), Some("line 5"));
        assert!(module.log_match_pos.is_none());

        let (tx2, _rx2) = mpsc::unbounded_channel();
        let mut compose = DockerModule::new(&tx2);
        compose.active_compose_project = Some("proj".to_string());
        compose.update(
            &Action::Docker(DockerAction::ComposeLogLines {
                project: "proj".to_string(),
                lines: vec!["a".to_string(), "b".to_string()],
            }),
            &tx2,
        );
        assert_eq!(
            compose.compose_logs.iter().cloned().collect::<Vec<_>>(),
            vec!["a".to_string(), "b".to_string()]
        );
    }
}
