use super::*;

impl HttpModule {
    pub(super) fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if let Some(rest) = cmd.strip_prefix("env") {
            let arg = rest.trim();
            if arg.is_empty() {
                self.input_mode = InputMode::EnvModal {
                    var_idx: 0,
                    editing_kv: None,
                };
            } else if arg == "none" {
                self.set_active_env(None);
            } else if let Some(idx) = self
                .environments
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(arg))
            {
                self.set_active_env(Some(idx));
            } else {
                let _ = tx.send(Action::Notify {
                    message: format!("Unknown environment '{arg}'"),
                    is_error: true,
                });
            }
            return true;
        }
        if let Some(rest) = cmd.strip_prefix("curl ") {
            let full = format!("curl {rest}");
            self.import_path(&full, tx);
            return true;
        }
        if let Some(rest) = cmd.strip_prefix("extract ") {
            let mut parts = rest.split_whitespace();
            let Some(json_path) = parts.next() else {
                let _ = tx.send(Action::Notify {
                    message: "Usage: :extract <json.path> [env_var]".to_string(),
                    is_error: true,
                });
                return true;
            };
            let var_name = parts
                .next()
                .unwrap_or_else(|| json_path.rsplit('.').next().unwrap_or(json_path));
            let Some(resp) = &self.response else {
                let _ = tx.send(Action::Notify {
                    message: "No response yet to extract from".to_string(),
                    is_error: true,
                });
                return true;
            };
            match crate::modules::http::export::extract_json_path(&resp.body, json_path) {
                Ok(val) => {
                    let env_idx = self.active_env.unwrap_or(0);
                    if self.environments.is_empty() {
                        self.environments.push(HttpEnvironment {
                            name: "dev".to_string(),
                            vars: Vec::new(),
                        });
                    }
                    self.active_env = Some(env_idx);
                    let env = &mut self.environments[env_idx];
                    if let Some(existing) = env.vars.iter_mut().find(|v| v.key == var_name) {
                        existing.value = val.clone();
                        existing.enabled = true;
                    } else {
                        env.vars.push(KeyValuePair::new(var_name, val.clone()));
                    }
                    save_environments(&self.environments);
                    let env_name = self.environments[env_idx].name.clone();
                    let _ = tx.send(Action::Notify {
                        message: format!("Saved {{{{{var_name}}}}} = {val} in [{env_name}]"),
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
            return true;
        }
        if let Some(rest) = cmd.strip_prefix("import") {
            let path = rest.trim();
            if path.is_empty() {
                self.input_mode = InputMode::ImportPrompt {
                    buffer: String::new(),
                };
            } else {
                self.import_path(path, tx);
            }
            return true;
        }
        if let Some(rest) = cmd
            .strip_prefix("mkdir")
            .or_else(|| cmd.strip_prefix("folder"))
        {
            let arg = rest.trim();
            if arg.is_empty() {
                self.input_mode = InputMode::NewFolder {
                    buffer: String::new(),
                };
            } else {
                self.create_folder(arg, tx);
            }
            return true;
        }

        match cmd {
            "w" | "write" => {
                let name = self.current.name.clone();
                self.save_current_to_collection(name, tx);
                true
            }
            "send" | "s" => {
                self.send_request(tx);
                true
            }
            "fmt" | "format" => {
                self.sync_body_from_editor();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&self.current.body)
                    && let Ok(pretty) = serde_json::to_string_pretty(&v)
                {
                    self.current.body = pretty;
                    self.body_editor = Self::make_textarea(&self.current.body);
                }
                true
            }
            "export" | "curl" => {
                self.sync_body_from_editor();
                self.input_mode = InputMode::ExportModal {
                    format: ExportFormat::Curl,
                    scroll: 0,
                };
                true
            }
            "xh" => {
                self.sync_body_from_editor();
                self.input_mode = InputMode::ExportModal {
                    format: ExportFormat::Xh,
                    scroll: 0,
                };
                true
            }
            "bruno" => {
                self.sync_body_from_editor();
                self.input_mode = InputMode::ExportModal {
                    format: ExportFormat::Bruno,
                    scroll: 0,
                };
                true
            }
            "postman" => {
                self.sync_body_from_editor();
                self.input_mode = InputMode::ExportModal {
                    format: ExportFormat::Postman,
                    scroll: 0,
                };
                true
            }
            "saveresponse" | "saveresp" => {
                self.input_mode = InputMode::SaveResponse {
                    buffer: self.suggested_response_filename(),
                };
                true
            }
            _ => false,
        }
    }
}

impl HttpModule {
    pub(super) fn update(&mut self, action: &Action, _tx: &mpsc::UnboundedSender<Action>) {
        let Action::Http(http_action) = action else {
            return;
        };

        match http_action {
            HttpAction::ResponseReceived { request_id, result } => {
                if *request_id != self.active_request_id {
                    return;
                }
                self.is_sending = false;
                self.cancel_token = None;
                let spec_for_hist = self
                    .pending_request_spec
                    .take()
                    .unwrap_or_else(|| self.current.clone());

                match result {
                    Ok(data) => {
                        self.history.insert(
                            0,
                            HttpHistoryEntry {
                                timestamp: now_hms(),
                                status: Some(data.status),
                                duration_ms: Some(data.duration_ms),
                                error: None,
                                spec: spec_for_hist,
                            },
                        );
                        self.history.truncate(50);
                        self.history_state.select(Some(0));
                        save_history(&self.history);

                        self.response = Some(data.clone());
                        self.response_error = None;
                        self.response_scroll = 0;
                        self.response_match_pos = None;
                    }
                    Err(err) => {
                        self.history.insert(
                            0,
                            HttpHistoryEntry {
                                timestamp: now_hms(),
                                status: None,
                                duration_ms: None,
                                error: Some(err.clone()),
                                spec: spec_for_hist,
                            },
                        );
                        self.history.truncate(50);
                        self.history_state.select(Some(0));
                        save_history(&self.history);

                        self.response_error = Some(err.clone());
                    }
                }
            }
        }
    }
}
