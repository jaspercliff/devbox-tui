use super::{click_kind::*, *};

impl DockerModule {
    pub(crate) fn handle_click_event(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let _ = b;
        let enter_key = || KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);

        match kind {
            SUB_TAB => {
                if self.confirm_modal.is_some() || !matches!(self.modal, DockerModal::None) {
                    return;
                }
                self.sub_tab = match a {
                    1 => DockerSubTab::Images,
                    2 => DockerSubTab::Networks,
                    3 => DockerSubTab::Volumes,
                    4 => DockerSubTab::Compose,
                    _ => DockerSubTab::Containers,
                };
                self.focus = FocusPane::List;
                self.stop_container_streams();
                match self.sub_tab {
                    DockerSubTab::Containers => {
                        if self.active_log_container.is_none() {
                            self.on_container_selected(tx);
                        }
                    }
                    DockerSubTab::Images => self.on_image_selected(tx),
                    DockerSubTab::Compose => self.on_compose_project_selected(tx),
                    _ => self.move_selection(0, tx),
                }
            }
            PANE => {
                if self.confirm_modal.is_some() || !matches!(self.modal, DockerModal::None) {
                    return;
                }
                self.focus = if a == 1 {
                    FocusPane::Detail
                } else {
                    FocusPane::List
                };
            }
            DETAIL_TAB => {
                if self.confirm_modal.is_some() || !matches!(self.modal, DockerModal::None) {
                    return;
                }
                self.focus = FocusPane::Detail;
                self.detail_tab = match a {
                    1 => DetailTab::Inspect,
                    2 => DetailTab::Stats,
                    _ => DetailTab::Logs,
                };
                if self.sub_tab == DockerSubTab::Containers
                    && self.active_log_container.is_none()
                    && !matches!(self.detail_tab, DetailTab::Inspect)
                {
                    self.on_container_selected(tx);
                }
            }
            ROW => {
                if self.confirm_modal.is_some()
                    || !matches!(self.modal, DockerModal::None)
                    || self.filter_mode
                {
                    return;
                }
                self.focus = FocusPane::List;
                let idx = a as usize;
                match self.sub_tab {
                    DockerSubTab::Containers => {
                        let rows = self.container_tree_rows();
                        let len = if self.is_tree_mode() {
                            rows.len()
                        } else {
                            self.filtered_containers().len()
                        };
                        if len == 0 {
                            return;
                        }
                        let row = idx.min(len - 1);
                        if self.is_tree_mode()
                            && matches!(rows.get(row), Some(ContainerTreeRow::Group { .. }))
                        {
                            self.container_table_state.select(Some(row));
                            self.toggle_tree_group(row, tx);
                            return;
                        }
                        self.container_table_state.select(Some(row));
                        self.on_container_selected(tx);
                        if double {
                            self.detail_tab = DetailTab::Logs;
                            self.focus = FocusPane::Detail;
                            self.on_container_selected(tx);
                        }
                    }
                    DockerSubTab::Images => {
                        let len = self.filtered_images().len();
                        if len == 0 {
                            return;
                        }
                        let row = idx.min(len - 1);
                        self.image_table_state.select(Some(row));
                        self.on_image_selected(tx);
                        if double {
                            self.focus = FocusPane::Detail;
                        }
                    }
                    DockerSubTab::Networks => {
                        let len = self.filtered_networks().len();
                        if len == 0 {
                            return;
                        }
                        self.network_table_state.select(Some(idx.min(len - 1)));
                    }
                    DockerSubTab::Volumes => {
                        let len = self.filtered_volumes().len();
                        if len == 0 {
                            return;
                        }
                        self.volume_table_state.select(Some(idx.min(len - 1)));
                    }
                    DockerSubTab::Compose => {
                        let len = self.compose_projects().len();
                        if len == 0 {
                            return;
                        }
                        self.compose_table_state.select(Some(idx.min(len - 1)));
                        self.on_compose_project_selected(tx);
                    }
                }
            }
            CONFIRM => {
                if self.confirm_modal.is_none() {
                    return;
                }
                if a == 1 {
                    self.execute_confirm(tx);
                } else {
                    self.confirm_modal = None;
                }
            }
            INPUT => match a {
                255 => {
                    self.handle_modal_key(enter_key(), tx);
                }
                254 => {
                    self.handle_modal_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), tx);
                }
                _ => {
                    if let DockerModal::Run { focus, fields } = &mut self.modal {
                        *focus = (a as usize).min(fields.len() - 1);
                    }
                }
            },
            FILE_ROW => {
                if let Some(browser) = &mut self.file_browser
                    && (browser.entries.len() as u16) > a
                {
                    browser.selected = a as usize;
                }
            }
            BACKEND_ROW => {
                if let DockerModal::BackendSelector { selected } = &mut self.modal
                    && (self.connections.len() as u16) > a
                {
                    *selected = a as usize;
                }
            }
            MODAL_ACTION => match a {
                MODAL_COPY => self.browser_start_copy(tx),
                MODAL_UP => self.start_compose_action(ComposeAction::Up, tx),
                MODAL_DOWN => self.confirm_compose_down(tx),
                MODAL_RESTART => self.start_compose_action(ComposeAction::Restart, tx),
                MODAL_LOGS => self.start_compose_action(ComposeAction::Logs, tx),
                MODAL_EDIT => self.open_compose_config(0, tx),
                MODAL_GOTO => {
                    self.modal = DockerModal::FileBrowserPath {
                        buffer: self
                            .file_browser
                            .as_ref()
                            .map(|b| b.current_dir.clone())
                            .unwrap_or_else(|| CONTAINER_ROOT.to_string()),
                    };
                }
                _ => {
                    self.handle_modal_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), tx);
                }
            },
            COMPOSE_CONFIG => {
                if self.confirm_modal.is_some() || !matches!(self.modal, DockerModal::None) {
                    return;
                }
                self.open_compose_config(a as usize, tx);
            }
            _ => {}
        }
    }
}
