use super::*;

const CONTAINER_STATE_RUNNING: &str = "running";

impl DockerModule {
    pub(super) fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        // Confirm modal handling
        if self.confirm_modal.is_some() {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.execute_confirm(tx);
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_modal = None;
                }
                _ => {}
            }
            return;
        }

        // Pull / Exec / File browser / Compose output / Backend selector modal handling
        if self.handle_modal_key(key, tx) {
            return;
        }

        // Log search input handling
        if self.log_search_mode {
            match key.code {
                KeyCode::Esc => {
                    self.log_search.clear();
                    self.log_match_pos = None;
                    self.log_search_mode = false;
                }
                KeyCode::Enter => {
                    self.log_search_mode = false;
                    self.log_match_pos = None;
                    self.jump_log_match(true);
                }
                KeyCode::Backspace => {
                    self.log_search.pop();
                    self.log_match_pos = None;
                }
                KeyCode::Char(ch) => {
                    self.log_search.push(ch);
                    self.log_match_pos = None;
                }
                _ => {}
            }
            return;
        }

        // Search filter input handling
        if self.filter_mode {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.filter_mode = false;
                    self.move_selection(0, tx);
                }
                KeyCode::Backspace => {
                    self.filter_text.pop();
                    self.move_selection(0, tx);
                }
                KeyCode::Char(ch) => {
                    self.filter_text.push(ch);
                    self.move_selection(0, tx);
                }
                _ => {}
            }
            return;
        }

        // Ctrl+w window navigation
        if self.pending_ctrl_w {
            self.pending_ctrl_w = false;
            match key.code {
                KeyCode::Char('h') => self.focus = FocusPane::List,
                KeyCode::Char('l') => self.focus = FocusPane::Detail,
                KeyCode::Char('w') => {
                    self.focus = match self.focus {
                        FocusPane::List => FocusPane::Detail,
                        FocusPane::Detail => FocusPane::List,
                    };
                }
                _ => {}
            }
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('w') {
            self.pending_ctrl_w = true;
            self.pending_g = false;
            return;
        }

        // Ctrl+h / Ctrl+l direct window navigation
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('h') => {
                    self.focus = FocusPane::List;
                    return;
                }
                KeyCode::Char('l') => {
                    self.focus = FocusPane::Detail;
                    return;
                }
                _ => {}
            }
        }

        // Ctrl+d / Ctrl+u half-page scroll
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') => {
                    if self.focus == FocusPane::Detail {
                        match self.detail_tab {
                            DetailTab::Logs => {
                                if self.sub_tab == DockerSubTab::Compose {
                                    self.compose_log_follow = false;
                                    self.compose_log_scroll =
                                        self.compose_log_scroll.saturating_add(12);
                                } else {
                                    self.auto_follow = false;
                                    self.log_scroll = self.log_scroll.saturating_add(12);
                                }
                            }
                            DetailTab::Inspect => {
                                self.inspect_scroll = self.inspect_scroll.saturating_add(12);
                            }
                            DetailTab::Stats => {}
                        }
                    } else {
                        self.move_selection(10, tx);
                    }
                    return;
                }
                KeyCode::Char('u') => {
                    if self.focus == FocusPane::Detail {
                        match self.detail_tab {
                            DetailTab::Logs => {
                                if self.sub_tab == DockerSubTab::Compose {
                                    self.compose_log_follow = false;
                                    self.compose_log_scroll =
                                        self.compose_log_scroll.saturating_sub(12);
                                } else {
                                    self.auto_follow = false;
                                    self.log_scroll = self.log_scroll.saturating_sub(12);
                                }
                            }
                            DetailTab::Inspect => {
                                self.inspect_scroll = self.inspect_scroll.saturating_sub(12);
                            }
                            DetailTab::Stats => {}
                        }
                    } else {
                        self.move_selection(-10, tx);
                    }
                    return;
                }
                _ => {}
            }
        }

        // gg motion
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                if self.focus == FocusPane::Detail {
                    match self.detail_tab {
                        DetailTab::Logs => {
                            if self.sub_tab == DockerSubTab::Compose {
                                self.compose_log_follow = false;
                                self.compose_log_scroll = 0;
                            } else {
                                self.auto_follow = false;
                                self.log_scroll = 0;
                            }
                        }
                        DetailTab::Inspect => {
                            self.inspect_scroll = 0;
                        }
                        DetailTab::Stats => {}
                    }
                } else {
                    self.move_selection(-100_000, tx);
                }
                return;
            }
        }

        match key.code {
            KeyCode::Char('g') => {
                self.pending_g = true;
            }
            KeyCode::Char('G') => {
                if self.focus == FocusPane::Detail {
                    match self.detail_tab {
                        DetailTab::Logs => {
                            if self.sub_tab == DockerSubTab::Compose {
                                self.compose_log_follow = true;
                            } else {
                                self.auto_follow = true;
                            }
                        }
                        DetailTab::Inspect => {
                            self.inspect_scroll = self.inspect_scroll.saturating_add(500);
                        }
                        DetailTab::Stats => {}
                    }
                } else {
                    self.move_selection(100_000, tx);
                }
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    FocusPane::List => FocusPane::Detail,
                    FocusPane::Detail => FocusPane::List,
                };
            }
            KeyCode::Char('c') => {
                self.sub_tab = DockerSubTab::Containers;
                self.focus = FocusPane::List;
                if self.active_log_container.is_none() {
                    self.on_container_selected(tx);
                }
            }
            KeyCode::Char('m') => {
                self.open_compose_tab(tx);
            }
            KeyCode::Char('B') => {
                self.open_backend_selector();
            }
            KeyCode::Char('i') => {
                if self.focus == FocusPane::Detail {
                    self.detail_tab = DetailTab::Inspect;
                } else {
                    self.sub_tab = DockerSubTab::Images;
                    self.stop_container_streams();
                    self.on_image_selected(tx);
                }
            }
            KeyCode::Char('l') => {
                if self.sub_tab == DockerSubTab::Compose {
                    self.start_compose_action(ComposeAction::Logs, tx);
                } else {
                    self.detail_tab = DetailTab::Logs;
                    if self.sub_tab == DockerSubTab::Containers
                        && self.focus == FocusPane::Detail
                        && self.active_log_container.is_none()
                    {
                        self.on_container_selected(tx);
                    }
                }
            }
            KeyCode::Char('I') => {
                self.detail_tab = DetailTab::Inspect;
            }
            KeyCode::Char('S') => {
                self.detail_tab = DetailTab::Stats;
                if self.sub_tab == DockerSubTab::Containers && self.active_log_container.is_none() {
                    self.on_container_selected(tx);
                }
            }
            KeyCode::Char('r') => {
                self.refresh_all(tx);
                let _ = tx.send(Action::Notify {
                    message: "Refreshing Docker state...".to_string(),
                    is_error: false,
                });
            }
            KeyCode::Char('/') => {
                if self.focus == FocusPane::Detail {
                    if self.detail_tab == DetailTab::Logs
                        && self.sub_tab == DockerSubTab::Containers
                    {
                        self.log_search_mode = true;
                        self.log_match_pos = None;
                    }
                } else {
                    self.filter_mode = true;
                }
            }
            KeyCode::Char('n')
                if self.focus == FocusPane::Detail
                    && self.detail_tab == DetailTab::Logs
                    && !self.log_search.is_empty() =>
            {
                self.jump_log_match(true);
            }
            KeyCode::Char('N')
                if self.focus == FocusPane::Detail
                    && self.detail_tab == DetailTab::Logs
                    && !self.log_search.is_empty() =>
            {
                self.jump_log_match(false);
            }
            KeyCode::Char('n') if self.focus == FocusPane::List => {
                self.sub_tab = DockerSubTab::Networks;
                self.stop_container_streams();
                self.move_selection(0, tx);
            }
            KeyCode::Char('v') if self.focus == FocusPane::List => {
                self.sub_tab = DockerSubTab::Volumes;
                self.stop_container_streams();
                self.move_selection(0, tx);
            }
            KeyCode::Char('N') if self.focus == FocusPane::List => {
                self.modal = DockerModal::Run {
                    focus: 0,
                    fields: Default::default(),
                };
            }
            KeyCode::Char('o')
                if self.sub_tab == DockerSubTab::Containers && self.focus == FocusPane::List =>
            {
                let prev = self.selected_container().map(|c| c.id.clone());
                self.group_by_compose = !self.group_by_compose;
                let filtered = self.filtered_containers();
                if filtered.is_empty() {
                    self.container_table_state.select(None);
                } else if let Some(pid) = prev {
                    let pos = filtered.iter().position(|c| c.id == pid).unwrap_or(0);
                    self.container_table_state.select(Some(pos));
                } else {
                    self.container_table_state.select(Some(0));
                }
                self.on_container_selected(tx);
            }
            KeyCode::Char('y')
                if self.sub_tab == DockerSubTab::Containers && self.focus == FocusPane::List =>
            {
                self.open_file_browser(CONTAINER_ROOT.to_string(), tx);
            }
            KeyCode::Char('u') if self.sub_tab == DockerSubTab::Compose => {
                self.start_compose_action(ComposeAction::Up, tx);
            }
            KeyCode::Char('d') if self.sub_tab == DockerSubTab::Compose => {
                self.confirm_compose_down(tx);
            }
            KeyCode::Char('R') if self.sub_tab == DockerSubTab::Compose => {
                self.start_compose_action(ComposeAction::Restart, tx);
            }
            KeyCode::Char('X') if self.focus == FocusPane::List => {
                self.confirm_modal = Some(match self.sub_tab {
                    DockerSubTab::Containers => ConfirmTarget::PruneContainers,
                    DockerSubTab::Images => ConfirmTarget::PruneImages,
                    DockerSubTab::Networks => ConfirmTarget::PruneNetworks,
                    DockerSubTab::Volumes => ConfirmTarget::PruneVolumes,
                    DockerSubTab::Compose => ConfirmTarget::PruneContainers,
                });
            }
            KeyCode::Esc if !self.filter_text.is_empty() => {
                self.filter_text.clear();
                self.move_selection(0, tx);
            }
            KeyCode::Esc if !self.log_search.is_empty() => {
                self.log_search.clear();
                self.log_match_pos = None;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if self.focus == FocusPane::Detail {
                    match self.detail_tab {
                        DetailTab::Logs => {
                            if self.sub_tab == DockerSubTab::Compose {
                                self.compose_log_follow = false;
                                self.compose_log_scroll = self.compose_log_scroll.saturating_add(3);
                            } else {
                                self.auto_follow = false;
                                self.log_scroll = self.log_scroll.saturating_add(3);
                            }
                        }
                        DetailTab::Inspect => {
                            self.inspect_scroll = self.inspect_scroll.saturating_add(2);
                        }
                        DetailTab::Stats => {}
                    }
                } else if self.sub_tab == DockerSubTab::Compose {
                    self.move_compose_selection(1, tx);
                } else {
                    self.move_selection(1, tx);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.focus == FocusPane::Detail {
                    match self.detail_tab {
                        DetailTab::Logs => {
                            if self.sub_tab == DockerSubTab::Compose {
                                self.compose_log_follow = false;
                                self.compose_log_scroll = self.compose_log_scroll.saturating_sub(3);
                            } else {
                                self.auto_follow = false;
                                self.log_scroll = self.log_scroll.saturating_sub(3);
                            }
                        }
                        DetailTab::Inspect => {
                            self.inspect_scroll = self.inspect_scroll.saturating_sub(2);
                        }
                        DetailTab::Stats => {}
                    }
                } else if self.sub_tab == DockerSubTab::Compose {
                    self.move_compose_selection(-1, tx);
                } else {
                    self.move_selection(-1, tx);
                }
            }
            KeyCode::Char('s') if self.sub_tab == DockerSubTab::Containers => {
                self.toggle_start_stop(tx);
            }
            KeyCode::Char('R') if self.sub_tab == DockerSubTab::Containers => {
                self.restart_selected(tx);
            }
            KeyCode::Char('e') if self.sub_tab == DockerSubTab::Containers => {
                if let Some(c) = self.selected_container() {
                    if c.state.eq_ignore_ascii_case(CONTAINER_STATE_RUNNING) {
                        let spec = self
                            .client
                            .as_ref()
                            .map(|c| c.spec().clone())
                            .unwrap_or_default();
                        let _ = tx.send(Action::ExecShell {
                            container_id: c.id.clone(),
                            container_name: c.name.clone(),
                            cli: spec.kind.cli().to_string(),
                            env: spec.cli_env(),
                        });
                    } else {
                        let _ = tx.send(Action::Notify {
                            message: "Container must be running to exec shell".to_string(),
                            is_error: true,
                        });
                    }
                }
            }
            KeyCode::Char('x') | KeyCode::Delete => match self.sub_tab {
                DockerSubTab::Containers => {
                    if let Some(c) = self.selected_container() {
                        self.confirm_modal = Some(ConfirmTarget::Container {
                            id: c.id.clone(),
                            name: c.name.clone(),
                        });
                    }
                }
                DockerSubTab::Images => {
                    if let Some(img) = self.selected_image() {
                        self.confirm_modal = Some(ConfirmTarget::Image {
                            id: img.id.clone(),
                            name: img.repo_tags.clone(),
                        });
                    }
                }
                DockerSubTab::Networks => {
                    if let Some(net) = self.selected_network() {
                        self.confirm_modal = Some(ConfirmTarget::Network {
                            id: net.id.clone(),
                            name: net.name.clone(),
                        });
                    }
                }
                DockerSubTab::Volumes => {
                    if let Some(vol) = self.selected_volume() {
                        self.confirm_modal = Some(ConfirmTarget::Volume {
                            name: vol.name.clone(),
                        });
                    }
                }
                DockerSubTab::Compose => {
                    self.confirm_compose_down(tx);
                }
            },
            KeyCode::Char('f') => {
                if self.sub_tab == DockerSubTab::Compose {
                    self.compose_log_follow = !self.compose_log_follow;
                } else {
                    self.auto_follow = !self.auto_follow;
                }
            }
            KeyCode::Char('P') if self.sub_tab == DockerSubTab::Containers => {
                self.toggle_pause(tx);
            }
            KeyCode::Char('E') if self.sub_tab == DockerSubTab::Containers => {
                if let Some(c) = self.selected_container() {
                    if c.state.eq_ignore_ascii_case(CONTAINER_STATE_RUNNING) {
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
            }
            KeyCode::Char('p') if self.sub_tab == DockerSubTab::Images => {
                self.modal = DockerModal::Pull {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('C') => {
                if self.sub_tab == DockerSubTab::Compose {
                    self.compose_logs.clear();
                    self.compose_log_scroll = 0;
                } else {
                    self.logs.clear();
                    self.log_scroll = 0;
                    self.log_match_pos = None;
                }
            }
            _ => {}
        }
    }

    pub(super) fn move_compose_selection(
        &mut self,
        delta: isize,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let len = self.compose_projects().len();
        if len == 0 {
            self.compose_table_state.select(None);
            return;
        }
        let current = self.compose_table_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, len as isize - 1) as usize;
        self.compose_table_state.select(Some(next));
        self.on_compose_project_selected(tx);
    }
}
