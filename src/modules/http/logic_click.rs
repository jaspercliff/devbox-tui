use super::{click_kind::*, *};

impl HttpModule {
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
        let esc_key = || KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);

        match kind {
            SIDEBAR_TAB => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Sidebar;
                self.sidebar_tab = if a == 1 {
                    SidebarTab::History
                } else {
                    SidebarTab::Collections
                };
                self.clamp_sidebar_selection();
            }
            PANE => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = match a {
                    1 => HttpFocus::UrlBar,
                    2 => HttpFocus::Request,
                    3 => HttpFocus::Response,
                    _ => HttpFocus::Sidebar,
                };
            }
            SIDEBAR_ROW => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Sidebar;
                let row = a as usize;
                match self.sidebar_tab {
                    SidebarTab::Collections => {
                        let len = self.collection_rows().len();
                        if len == 0 {
                            return;
                        }
                        self.sidebar_state.select(Some(row.min(len - 1)));
                    }
                    SidebarTab::History => {
                        let len = self.filtered_history_indices().len();
                        if len == 0 {
                            return;
                        }
                        self.history_state.select(Some(row.min(len - 1)));
                    }
                }
                if double {
                    self.handle_key(enter_key(), tx);
                }
            }
            REQUEST_TAB => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Request;
                self.request_tab = match a {
                    1 => RequestTab::Headers,
                    2 => RequestTab::Body,
                    3 => RequestTab::Auth,
                    _ => RequestTab::Params,
                };
            }
            RESPONSE_TAB => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Response;
                self.response_tab = if a == 1 {
                    ResponseTab::Headers
                } else {
                    ResponseTab::Body
                };
            }
            BODY_TYPE => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Request;
                self.request_tab = RequestTab::Body;
                let Some(target) = BodyType::ALL.get(a as usize).copied() else {
                    return;
                };
                if self.current.body_type != target {
                    self.sync_body_from_editor();
                    self.current.body_type = target;
                    self.form_idx = 0;
                    self.notify_body_mode(tx);
                }
            }
            KV_ROW => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Request;
                let row = a as usize;
                let editor = b;
                if editor <= 1 {
                    self.request_tab = if editor == 0 {
                        RequestTab::Params
                    } else {
                        RequestTab::Headers
                    };
                }
                match (editor, self.request_tab) {
                    (0, _) => {
                        if row < self.current.params.len() {
                            self.param_idx = row;
                        }
                    }
                    (1, _) => {
                        if row < self.current.headers.len() {
                            self.header_idx = row;
                        }
                    }
                    (2, RequestTab::Body) if row < self.current.form_fields.len() => {
                        self.form_idx = row;
                    }
                    _ => {}
                }
                if double {
                    self.handle_key(enter_key(), tx);
                }
            }
            SEND => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.send_request(tx);
            }
            URL_EDIT => {
                if double && self.input_mode == InputMode::Normal {
                    if a == 1 {
                        self.focus = HttpFocus::Request;
                        self.request_tab = RequestTab::Body;
                        self.input_mode = InputMode::EditingBody;
                    } else {
                        self.focus = HttpFocus::UrlBar;
                        self.input_mode = InputMode::EditingUrl;
                    }
                }
            }
            CONFIRM => {
                if !matches!(self.input_mode, InputMode::ConfirmDelete { .. }) {
                    return;
                }
                self.handle_key(if a == 1 { enter_key() } else { esc_key() }, tx);
            }
            INPUT => match a {
                255 => {
                    self.handle_input_mode(enter_key(), tx);
                }
                254 => {
                    self.handle_input_mode(esc_key(), tx);
                }
                _ => {}
            },
            MODAL_OPTION => {
                self.focus = HttpFocus::Sidebar;
            }
            DOC_PANE => {
                if self.input_mode != InputMode::Normal {
                    return;
                }
                self.focus = HttpFocus::Request;
                if double {
                    self.start_doc_edit();
                }
            }
            WORKSPACE_PICKER_ROW => {
                if !self.workspace_picker.active {
                    return;
                }
                self.workspace_picker.select_filtered_row(a as usize);
                if double {
                    self.handle_key(enter_key(), tx);
                }
            }
            WORKSPACE_PICKER_DISMISS if self.workspace_picker.active => {
                self.workspace_picker.close();
            }
            _ => {}
        }
    }
}
