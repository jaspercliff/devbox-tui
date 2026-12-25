use super::*;
use crate::modules::utils::tools::copy_to_clipboard;

const DEFAULT_NEW_REQUEST_NAME: &str = "New Request";
const DEFAULT_NEW_URL: &str = "https://";

impl HttpModule {
    pub(super) fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.handle_input_mode(key, tx) {
            return;
        }

        // Cancel in-flight request with Esc
        if key.code == KeyCode::Esc && self.is_sending {
            if let Some(cancel) = self.cancel_token.take() {
                cancel.cancel();
            }
            self.is_sending = false;
            return;
        }

        // Ctrl+w window navigation (h/j/k/l/w)
        if self.pending_ctrl_w {
            self.pending_ctrl_w = false;
            match key.code {
                KeyCode::Char('h') => self.focus = HttpFocus::Sidebar,
                KeyCode::Char('l') if self.focus == HttpFocus::Sidebar => {
                    self.focus = HttpFocus::UrlBar;
                }
                KeyCode::Char('k') => {
                    self.focus = match self.focus {
                        HttpFocus::Response => HttpFocus::Request,
                        HttpFocus::Request => HttpFocus::UrlBar,
                        other => other,
                    };
                }
                KeyCode::Char('j') => {
                    self.focus = match self.focus {
                        HttpFocus::UrlBar => HttpFocus::Request,
                        HttpFocus::Request => HttpFocus::Response,
                        other => other,
                    };
                }
                KeyCode::Char('w') => {
                    self.focus = match self.focus {
                        HttpFocus::Sidebar => HttpFocus::UrlBar,
                        HttpFocus::UrlBar => HttpFocus::Request,
                        HttpFocus::Request => HttpFocus::Response,
                        HttpFocus::Response => HttpFocus::Sidebar,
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

        // Ctrl+h/j/k/l direct window navigation
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('h') => {
                    self.focus = HttpFocus::Sidebar;
                    return;
                }
                KeyCode::Char('l') => {
                    if self.focus == HttpFocus::Sidebar {
                        self.focus = HttpFocus::UrlBar;
                    }
                    return;
                }
                KeyCode::Char('k') => {
                    self.focus = match self.focus {
                        HttpFocus::Response => HttpFocus::Request,
                        HttpFocus::Request => HttpFocus::UrlBar,
                        other => other,
                    };
                    return;
                }
                KeyCode::Char('j') => {
                    self.focus = match self.focus {
                        HttpFocus::UrlBar => HttpFocus::Request,
                        HttpFocus::Request => HttpFocus::Response,
                        other => other,
                    };
                    return;
                }
                _ => {}
            }
        }

        // Ctrl+d / Ctrl+u half-page scroll in Response
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') if self.focus == HttpFocus::Response => {
                    self.response_scroll = self.response_scroll.saturating_add(12);
                    return;
                }
                KeyCode::Char('u') if self.focus == HttpFocus::Response => {
                    self.response_scroll = self.response_scroll.saturating_sub(12);
                    return;
                }
                _ => {}
            }
        }

        // gg motion
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                match self.focus {
                    HttpFocus::Sidebar => match self.sidebar_tab {
                        SidebarTab::Collections if !self.collection_rows().is_empty() => {
                            self.sidebar_state.select(Some(0));
                        }
                        SidebarTab::History if !self.filtered_history_indices().is_empty() => {
                            self.history_state.select(Some(0));
                        }
                        _ => {}
                    },
                    HttpFocus::Response => {
                        self.response_scroll = 0;
                    }
                    _ => {}
                }
                return;
            }
        }

        if key.code == KeyCode::Char('g') && self.focus != HttpFocus::Response {
            self.pending_g = true;
            return;
        }
        if key.code == KeyCode::Char('G') {
            match self.focus {
                HttpFocus::Sidebar => match self.sidebar_tab {
                    SidebarTab::Collections => {
                        let len = self.collection_rows().len();
                        if len > 0 {
                            self.sidebar_state.select(Some(len - 1));
                        }
                        return;
                    }
                    SidebarTab::History => {
                        let len = self.filtered_history_indices().len();
                        if len > 0 {
                            self.history_state.select(Some(len - 1));
                        }
                        return;
                    }
                },
                HttpFocus::Response => {
                    self.response_scroll = self.response_scroll.saturating_add(500);
                    return;
                }
                _ => {}
            }
        }

        // Global within HTTP module
        match key.code {
            KeyCode::Char('/') if self.focus == HttpFocus::Sidebar => {
                self.open_sidebar_search();
                return;
            }
            KeyCode::Esc if self.focus == HttpFocus::Sidebar && !self.sidebar_search.is_empty() => {
                self.apply_sidebar_search(String::new());
                let _ = tx.send(Action::Notify {
                    message: "Cleared sidebar filter".to_string(),
                    is_error: false,
                });
                return;
            }
            KeyCode::Char('W') if self.focus == HttpFocus::Response => {
                if self.response.is_some() {
                    self.input_mode = InputMode::SaveResponse {
                        buffer: self.suggested_response_filename(),
                    };
                } else {
                    let _ = tx.send(Action::Notify {
                        message: "No response to save".to_string(),
                        is_error: true,
                    });
                }
                return;
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    HttpFocus::Sidebar => HttpFocus::UrlBar,
                    HttpFocus::UrlBar => HttpFocus::Request,
                    HttpFocus::Request => HttpFocus::Response,
                    HttpFocus::Response => HttpFocus::Sidebar,
                };
                return;
            }
            KeyCode::BackTab => {
                self.focus = match self.focus {
                    HttpFocus::Sidebar => HttpFocus::Response,
                    HttpFocus::UrlBar => HttpFocus::Sidebar,
                    HttpFocus::Request => HttpFocus::UrlBar,
                    HttpFocus::Response => HttpFocus::Request,
                };
                return;
            }
            KeyCode::Char('s') => {
                if self.focus == HttpFocus::Sidebar
                    && self.sidebar_tab == SidebarTab::History
                    && let Some(idx) = self.selected_history_index()
                    && let Some(entry) = self.history.get(idx).cloned()
                {
                    self.load_request(entry.spec);
                }
                self.send_request(tx);
                return;
            }
            KeyCode::Char('w') => {
                self.input_mode = InputMode::NamingSave {
                    buffer: String::new(),
                };
                return;
            }
            KeyCode::Char('r') => {
                if self.focus == HttpFocus::Sidebar && self.sidebar_tab == SidebarTab::Collections {
                    if let Some(CollectionRow::Request { index, .. }) = self.selected_row() {
                        let name = self.collections[index].name.clone();
                        self.input_mode = InputMode::RenamingRequest {
                            target_idx: Some(index),
                            buffer: name,
                        };
                    }
                } else {
                    self.input_mode = InputMode::RenamingRequest {
                        target_idx: None,
                        buffer: self.current.name.clone(),
                    };
                }
                return;
            }
            KeyCode::Char('y') => {
                if let Some(resp) = &self.response {
                    let body = resp.pretty_json.as_deref().unwrap_or(&resp.body);
                    match copy_to_clipboard(body) {
                        Ok(()) => {
                            let _ = tx.send(Action::Notify {
                                message: "Copied response body to clipboard".to_string(),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(Action::Notify {
                                message: err,
                                is_error: true,
                            });
                        }
                    }
                }
                return;
            }
            KeyCode::Char('n') => {
                // `n`/`N` in the Response pane jump between search matches,
                // so only treat them as "new request" elsewhere.
                if self.focus != HttpFocus::Response {
                    let folder = self.selected_folder();
                    self.load_request(HttpRequestSpec {
                        name: DEFAULT_NEW_REQUEST_NAME.to_string(),
                        url: DEFAULT_NEW_URL.to_string(),
                        body: String::new(),
                        folder,
                        ..Default::default()
                    });
                    self.focus = HttpFocus::UrlBar;
                    self.input_mode = InputMode::EditingUrl;
                    return;
                }
            }
            KeyCode::Char('E') => {
                self.input_mode = InputMode::EnvModal {
                    var_idx: 0,
                    editing_kv: None,
                };
                return;
            }
            KeyCode::Char('m') => {
                self.current.method = self.current.method.next();
                return;
            }
            KeyCode::Char('u') => {
                self.focus = HttpFocus::UrlBar;
                self.input_mode = InputMode::EditingUrl;
                return;
            }
            _ => {}
        }

        match self.focus {
            HttpFocus::Sidebar => match key.code {
                KeyCode::Char('H')
                | KeyCode::Left
                | KeyCode::Right
                | KeyCode::Char('[')
                | KeyCode::Char(']') => {
                    self.sidebar_tab = match self.sidebar_tab {
                        SidebarTab::Collections => SidebarTab::History,
                        SidebarTab::History => SidebarTab::Collections,
                    };
                }
                KeyCode::Char('j') | KeyCode::Down => match self.sidebar_tab {
                    SidebarTab::Collections => {
                        let len = self.collection_rows().len();
                        if len > 0 {
                            let cur = self.sidebar_state.selected().unwrap_or(0);
                            self.sidebar_state.select(Some((cur + 1).min(len - 1)));
                        }
                    }
                    SidebarTab::History => {
                        let len = self.filtered_history_indices().len();
                        if len > 0 {
                            let cur = self.history_state.selected().unwrap_or(0);
                            self.history_state.select(Some((cur + 1).min(len - 1)));
                        }
                    }
                },
                KeyCode::Char('k') | KeyCode::Up => match self.sidebar_tab {
                    SidebarTab::Collections => {
                        let cur = self.sidebar_state.selected().unwrap_or(0);
                        self.sidebar_state.select(Some(cur.saturating_sub(1)));
                    }
                    SidebarTab::History => {
                        let cur = self.history_state.selected().unwrap_or(0);
                        self.history_state.select(Some(cur.saturating_sub(1)));
                    }
                },
                KeyCode::Enter => match self.sidebar_tab {
                    SidebarTab::Collections => match self.selected_row() {
                        Some(CollectionRow::Folder {
                            path, collapsed, ..
                        }) => {
                            if collapsed {
                                self.collapsed.remove(&path);
                            } else {
                                self.collapsed.insert(path);
                            }
                        }
                        Some(CollectionRow::Request { index, .. }) => {
                            if let Some(spec) = self.collections.get(index).cloned() {
                                self.load_request(spec);
                            }
                        }
                        None => {}
                    },
                    SidebarTab::History => {
                        if let Some(idx) = self.selected_history_index()
                            && let Some(entry) = self.history.get(idx).cloned()
                        {
                            self.load_request(entry.spec);
                        }
                    }
                },
                KeyCode::Char('N') if self.sidebar_tab == SidebarTab::Collections => {
                    let prefill = self
                        .selected_folder()
                        .map(|f| format!("{f}/"))
                        .unwrap_or_default();
                    self.input_mode = InputMode::NewFolder { buffer: prefill };
                }
                KeyCode::Char('x') | KeyCode::Delete => match self.sidebar_tab {
                    SidebarTab::Collections => match self.selected_row() {
                        Some(CollectionRow::Folder { path, .. }) => {
                            let descendants = self
                                .folders
                                .iter()
                                .filter(|f| *f == &path || f.starts_with(&format!("{path}/")))
                                .count();
                            let requests = self
                                .collections
                                .iter()
                                .filter(|r| {
                                    r.folder.as_deref().is_some_and(|f| {
                                        f == path || f.starts_with(&format!("{path}/"))
                                    })
                                })
                                .count();
                            self.input_mode = InputMode::ConfirmDelete {
                                target: DeleteTarget::Folder {
                                    path,
                                    requests,
                                    folders: descendants,
                                },
                            };
                        }
                        Some(CollectionRow::Request { index, .. })
                            if index < self.collections.len() =>
                        {
                            let name = self.collections[index].name.clone();
                            self.input_mode = InputMode::ConfirmDelete {
                                target: DeleteTarget::Request { index, name },
                            };
                        }
                        _ => {}
                    },
                    SidebarTab::History => {
                        if let Some(idx) = self.selected_history_index()
                            && idx < self.history.len()
                        {
                            self.history.remove(idx);
                            save_history(&self.history);
                            self.clamp_sidebar_selection();
                        }
                    }
                },
                _ => {}
            },
            HttpFocus::UrlBar => match key.code {
                KeyCode::Left => self.current.method = self.current.method.prev(),
                KeyCode::Right => self.current.method = self.current.method.next(),
                KeyCode::Enter | KeyCode::Char('e') | KeyCode::Char('i') => {
                    self.input_mode = InputMode::EditingUrl;
                }
                _ => {}
            },
            HttpFocus::Request => match key.code {
                KeyCode::Left | KeyCode::Char('[') => {
                    self.request_tab = match self.request_tab {
                        RequestTab::Params => RequestTab::Auth,
                        RequestTab::Headers => RequestTab::Params,
                        RequestTab::Body => RequestTab::Headers,
                        RequestTab::Auth => RequestTab::Body,
                    };
                }
                KeyCode::Right | KeyCode::Char(']') => {
                    self.request_tab = match self.request_tab {
                        RequestTab::Params => RequestTab::Headers,
                        RequestTab::Headers => RequestTab::Body,
                        RequestTab::Body => RequestTab::Auth,
                        RequestTab::Auth => RequestTab::Params,
                    };
                }
                _ => match self.request_tab {
                    RequestTab::Params | RequestTab::Headers => {
                        let is_params = self.request_tab == RequestTab::Params;
                        let (list, idx) = if is_params {
                            (&mut self.current.params, &mut self.param_idx)
                        } else {
                            (&mut self.current.headers, &mut self.header_idx)
                        };

                        match key.code {
                            KeyCode::Char('j') | KeyCode::Down => {
                                if !list.is_empty() {
                                    *idx = (*idx + 1).min(list.len() - 1);
                                }
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                *idx = idx.saturating_sub(1);
                            }
                            KeyCode::Char(' ') => {
                                if let Some(pair) = list.get_mut(*idx) {
                                    pair.disabled = !pair.disabled;
                                }
                            }
                            KeyCode::Char('a') => {
                                list.push(KeyValuePair::new("", ""));
                                *idx = list.len() - 1;
                                self.input_mode = InputMode::EditingKv {
                                    is_params,
                                    index: *idx,
                                    editing_value: false,
                                    buffer: String::new(),
                                };
                            }
                            KeyCode::Enter | KeyCode::Char('e') => {
                                if let Some(pair) = list.get(*idx) {
                                    self.input_mode = InputMode::EditingKv {
                                        is_params,
                                        index: *idx,
                                        editing_value: false,
                                        buffer: pair.key.clone(),
                                    };
                                }
                            }
                            KeyCode::Char('x') | KeyCode::Delete if *idx < list.len() => {
                                list.remove(*idx);
                                if !list.is_empty() {
                                    *idx = (*idx).min(list.len() - 1);
                                }
                            }
                            _ => {}
                        }
                    }
                    RequestTab::Body => match key.code {
                        KeyCode::Char('B') => {
                            self.sync_body_from_editor();
                            self.current.body_type = if key.modifiers.contains(KeyModifiers::SHIFT)
                            {
                                self.current.body_type.prev()
                            } else {
                                self.current.body_type.next()
                            };
                            self.form_idx = 0;
                            let _ = tx.send(Action::Notify {
                                message: format!("Body mode: {}", self.current.body_type.label()),
                                is_error: false,
                            });
                        }
                        _ if self.current.body_type.is_kv() => {
                            let len = self.current.form_fields.len();
                            if self.form_idx >= len && len > 0 {
                                self.form_idx = len - 1;
                            }
                            match key.code {
                                KeyCode::Char('j') | KeyCode::Down => {
                                    if len > 0 {
                                        self.form_idx = (self.form_idx + 1).min(len - 1);
                                    }
                                }
                                KeyCode::Char('k') | KeyCode::Up => {
                                    self.form_idx = self.form_idx.saturating_sub(1);
                                }
                                KeyCode::Char(' ') => {
                                    if let Some(field) =
                                        self.current.form_fields.get_mut(self.form_idx)
                                    {
                                        field.disabled = !field.disabled;
                                    }
                                }
                                KeyCode::Char('f') | KeyCode::Char('F') => {
                                    if let Some(field) =
                                        self.current.form_fields.get_mut(self.form_idx)
                                    {
                                        field.is_file = !field.is_file;
                                    }
                                }
                                KeyCode::Char('a') => {
                                    self.current.form_fields.push(FormField::new("", "", false));
                                    self.form_idx = self.current.form_fields.len() - 1;
                                    self.input_mode = InputMode::EditingFormField {
                                        index: self.form_idx,
                                        editing_value: false,
                                        buffer: String::new(),
                                    };
                                }
                                KeyCode::Enter | KeyCode::Char('e') => {
                                    if let Some(field) = self.current.form_fields.get(self.form_idx)
                                    {
                                        self.input_mode = InputMode::EditingFormField {
                                            index: self.form_idx,
                                            editing_value: false,
                                            buffer: field.key.clone(),
                                        };
                                    }
                                }
                                KeyCode::Char('x') | KeyCode::Delete if self.form_idx < len => {
                                    self.current.form_fields.remove(self.form_idx);
                                    let new_len = self.current.form_fields.len();
                                    if new_len == 0 {
                                        self.form_idx = 0;
                                    } else {
                                        self.form_idx = self.form_idx.min(new_len - 1);
                                    }
                                }
                                _ => {}
                            }
                        }
                        KeyCode::Enter | KeyCode::Char('i') | KeyCode::Char('e') => {
                            self.input_mode = InputMode::EditingBody;
                        }
                        KeyCode::Char('F') => {
                            self.sync_body_from_editor();
                            if let Ok(v) =
                                serde_json::from_str::<serde_json::Value>(&self.current.body)
                                && let Ok(pretty) = serde_json::to_string_pretty(&v)
                            {
                                self.current.body = pretty;
                                self.body_editor = Self::make_textarea(&self.current.body);
                            }
                        }
                        _ => {}
                    },
                    RequestTab::Auth => match key.code {
                        KeyCode::Char('a') => {
                            self.current.auth = self.current.auth.next();
                        }
                        KeyCode::Enter | KeyCode::Char('e') => match &self.current.auth {
                            AuthConfig::Bearer { token } => {
                                self.input_mode = InputMode::EditingAuth {
                                    field_idx: 0,
                                    buffer: token.clone(),
                                };
                            }
                            AuthConfig::Basic { username, .. } => {
                                self.input_mode = InputMode::EditingAuth {
                                    field_idx: 0,
                                    buffer: username.clone(),
                                };
                            }
                            AuthConfig::ApiKey { key, .. } => {
                                self.input_mode = InputMode::EditingAuth {
                                    field_idx: 0,
                                    buffer: key.clone(),
                                };
                            }
                            AuthConfig::None | AuthConfig::Inherit => {}
                        },
                        _ => {}
                    },
                },
            },
            HttpFocus::Response => match key.code {
                KeyCode::Left | KeyCode::Char('[') | KeyCode::Right | KeyCode::Char(']') => {
                    self.response_tab = match self.response_tab {
                        ResponseTab::Body => ResponseTab::Headers,
                        ResponseTab::Headers => ResponseTab::Body,
                    };
                    self.response_scroll = 0;
                }
                KeyCode::Char('/') => {
                    self.input_mode = InputMode::SearchingResponse;
                    self.response_match_pos = None;
                }
                KeyCode::Esc if !self.response_search.is_empty() => {
                    self.reset_response_search();
                }
                KeyCode::Char('n') => {
                    self.jump_response_match(true);
                }
                KeyCode::Char('N') => {
                    self.jump_response_match(false);
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    self.response_scroll = self.response_scroll.saturating_add(3);
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.response_scroll = self.response_scroll.saturating_sub(3);
                }
                KeyCode::Char('g') => {
                    self.pending_g = true;
                }
                _ => {}
            },
        }
    }
}
