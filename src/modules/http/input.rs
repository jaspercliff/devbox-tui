use super::*;

impl HttpModule {
    pub(super) fn handle_input_mode(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        match &mut self.input_mode {
            InputMode::Normal => return false,
            InputMode::EditingUrl => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    self.input_mode = InputMode::Normal;
                    self.send_request(tx);
                }
                KeyCode::Backspace => {
                    self.current.url.pop();
                }
                KeyCode::Char(c) => {
                    self.current.url.push(c);
                }
                _ => {}
            },
            InputMode::EditingBody => {
                if key.code == KeyCode::Esc {
                    self.sync_body_from_editor();
                    self.input_mode = InputMode::Normal;
                } else {
                    self.body_editor.input(key);
                }
            }
            InputMode::EditingKv {
                is_params,
                index,
                editing_value,
                buffer,
            } => {
                let list = if *is_params {
                    &mut self.current.params
                } else {
                    &mut self.current.headers
                };
                match key.code {
                    KeyCode::Esc => {
                        self.input_mode = InputMode::Normal;
                    }
                    KeyCode::Enter => {
                        if let Some(pair) = list.get_mut(*index) {
                            if *editing_value {
                                pair.value = buffer.clone();
                                self.input_mode = InputMode::Normal;
                            } else {
                                pair.key = buffer.clone();
                                *editing_value = true;
                                *buffer = pair.value.clone();
                            }
                        } else {
                            self.input_mode = InputMode::Normal;
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                    }
                    _ => {}
                }
            }
            InputMode::EditingFormField {
                index,
                editing_value,
                buffer,
            } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    if let Some(field) = self.current.form_fields.get_mut(*index) {
                        if *editing_value {
                            field.value = buffer.clone();
                            self.input_mode = InputMode::Normal;
                        } else {
                            field.key = buffer.clone();
                            *editing_value = true;
                            *buffer = field.value.clone();
                        }
                    } else {
                        self.input_mode = InputMode::Normal;
                    }
                }
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::EditingAuth { field_idx, buffer } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => match &mut self.current.auth {
                    AuthConfig::Bearer { token } => {
                        *token = buffer.clone();
                        self.input_mode = InputMode::Normal;
                    }
                    AuthConfig::Basic { username, password } => {
                        if *field_idx == 0 {
                            *username = buffer.clone();
                            *field_idx = 1;
                            *buffer = password.clone();
                        } else {
                            *password = buffer.clone();
                            self.input_mode = InputMode::Normal;
                        }
                    }
                    AuthConfig::None => {
                        self.input_mode = InputMode::Normal;
                    }
                },
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::NamingSave { buffer } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    let name = buffer.clone();
                    self.input_mode = InputMode::Normal;
                    self.save_current_to_collection(name, tx);
                }
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::NewFolder { buffer } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    let name = buffer.clone();
                    self.input_mode = InputMode::Normal;
                    self.create_folder(&name, tx);
                }
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::ExportModal { format, scroll } => {
                let cur_fmt = *format;
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.input_mode = InputMode::Normal;
                    }
                    KeyCode::Char('1') => {
                        *format = ExportFormat::Curl;
                        *scroll = 0;
                    }
                    KeyCode::Char('2') => {
                        *format = ExportFormat::Xh;
                        *scroll = 0;
                    }
                    KeyCode::Char('3') => {
                        *format = ExportFormat::Bruno;
                        *scroll = 0;
                    }
                    KeyCode::Char('4') => {
                        *format = ExportFormat::Postman;
                        *scroll = 0;
                    }
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                        *format = cur_fmt.next();
                        *scroll = 0;
                    }
                    KeyCode::Left | KeyCode::Char('h') => {
                        *format = cur_fmt.prev();
                        *scroll = 0;
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        *scroll = scroll.saturating_add(2);
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        *scroll = scroll.saturating_sub(2);
                    }
                    KeyCode::Char('y') | KeyCode::Enter => {
                        self.sync_body_from_editor();
                        let text = render_export(&self.current, cur_fmt);
                        match copy_to_clipboard(&text) {
                            Ok(()) => {
                                let _ = tx.send(Action::Notify {
                                    message: format!("Copied {} to clipboard", cur_fmt.label()),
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
                    KeyCode::Char('w') => {
                        self.sync_body_from_editor();
                        self.export_to_file(cur_fmt, tx);
                    }
                    _ => {}
                }
            }
            InputMode::ImportPrompt { buffer } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    let path = buffer.clone();
                    self.input_mode = InputMode::Normal;
                    self.import_path(&path, tx);
                }
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::ImportConflict => {
                if self.pending_import.is_none() {
                    self.input_mode = InputMode::Normal;
                    return true;
                }
                match key.code {
                    KeyCode::Esc => {
                        self.pending_import = None;
                        self.input_mode = InputMode::Normal;
                        let _ = tx.send(Action::Notify {
                            message: "Import cancelled".to_string(),
                            is_error: false,
                        });
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        if let Some(pending) = &mut self.pending_import {
                            let count = pending.conflicts.len();
                            pending.selected = (pending.selected + 1).min(count.saturating_sub(1));
                        }
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        if let Some(pending) = &mut self.pending_import {
                            pending.selected = pending.selected.saturating_sub(1);
                        }
                    }
                    KeyCode::Char('1') | KeyCode::Char('2') | KeyCode::Char('3') => {
                        let resolution = match key.code {
                            KeyCode::Char('1') => ConflictResolution::Overwrite,
                            KeyCode::Char('2') => ConflictResolution::KeepBoth,
                            _ => ConflictResolution::Skip,
                        };
                        if let Some(pending) = &mut self.pending_import
                            && let Some(c) = pending.conflicts.get_mut(pending.selected)
                        {
                            c.resolution = Some(resolution);
                        }
                    }
                    KeyCode::Char('o')
                    | KeyCode::Char('O')
                    | KeyCode::Char('b')
                    | KeyCode::Char('B')
                    | KeyCode::Char('s')
                    | KeyCode::Char('S')
                    | KeyCode::Enter => {
                        let force = key.code != KeyCode::Enter;
                        let default = match key.code {
                            KeyCode::Char('b') | KeyCode::Char('B') => ConflictResolution::KeepBoth,
                            KeyCode::Char('s') | KeyCode::Char('S') => ConflictResolution::Skip,
                            _ => ConflictResolution::Overwrite,
                        };
                        let Some(mut pending) = self.pending_import.take() else {
                            self.input_mode = InputMode::Normal;
                            return true;
                        };
                        for conflict in &mut pending.conflicts {
                            if force || conflict.resolution.is_none() {
                                conflict.resolution = Some(default);
                            }
                        }
                        self.input_mode = InputMode::Normal;
                        self.apply_import(&pending.bundle, &pending.conflicts, tx);
                    }
                    _ => {}
                }
                return true;
            }
            InputMode::SearchingSidebar { buffer, original } => match key.code {
                KeyCode::Esc => {
                    let original = original.clone();
                    self.apply_sidebar_search(original);
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    self.input_mode = InputMode::Normal;
                    if !self.sidebar_search.trim().is_empty() {
                        let _ = tx.send(Action::Notify {
                            message: format!("Sidebar filter: /{}", self.sidebar_search),
                            is_error: false,
                        });
                    }
                }
                KeyCode::Backspace => {
                    buffer.pop();
                    let next = buffer.clone();
                    self.apply_sidebar_search(next);
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                    let next = buffer.clone();
                    self.apply_sidebar_search(next);
                }
                _ => {}
            },
            InputMode::SaveResponse { buffer } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    let path = buffer.clone();
                    self.input_mode = InputMode::Normal;
                    self.save_response_to_file(&path, tx);
                }
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::SearchingResponse => match key.code {
                KeyCode::Esc => {
                    self.reset_response_search();
                    self.input_mode = InputMode::Normal;
                }
                KeyCode::Enter => {
                    self.input_mode = InputMode::Normal;
                    self.response_match_pos = None;
                    self.jump_response_match(true);
                }
                KeyCode::Backspace => {
                    self.response_search.pop();
                    self.response_match_pos = None;
                }
                KeyCode::Char(c) => {
                    self.response_search.push(c);
                    self.response_match_pos = None;
                }
                _ => {}
            },
            InputMode::EnvModal {
                var_idx,
                editing_kv,
            } => {
                if let Some((editing_val, buffer)) = editing_kv {
                    let Some(env_idx) = self.active_env else {
                        *editing_kv = None;
                        return true;
                    };
                    let Some(env) = self.environments.get_mut(env_idx) else {
                        *editing_kv = None;
                        return true;
                    };
                    match key.code {
                        KeyCode::Esc => *editing_kv = None,
                        KeyCode::Enter => {
                            if let Some(pair) = env.vars.get_mut(*var_idx) {
                                if *editing_val {
                                    pair.value = buffer.clone();
                                    *editing_kv = None;
                                    save_environments(&self.environments);
                                } else {
                                    pair.key = buffer.clone();
                                    *editing_val = true;
                                    *buffer = pair.value.clone();
                                }
                            } else {
                                *editing_kv = None;
                            }
                        }
                        KeyCode::Backspace => {
                            buffer.pop();
                        }
                        KeyCode::Char(c) => {
                            buffer.push(c);
                        }
                        _ => {}
                    }
                    return true;
                }

                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        save_environments(&self.environments);
                        self.input_mode = InputMode::Normal;
                    }
                    KeyCode::Char(c) if c.is_ascii_digit() => {
                        let digit = c.to_digit(10).unwrap_or(0) as usize;
                        let next = if digit == 0 {
                            None
                        } else if digit <= self.environments.len() {
                            Some(digit - 1)
                        } else {
                            self.active_env
                        };
                        self.active_env = next;
                        save_active_env(next);
                        *var_idx = 0;
                    }
                    KeyCode::Right | KeyCode::Char('l') if !self.environments.is_empty() => {
                        let next = match self.active_env {
                            None => Some(0),
                            Some(i) if i + 1 < self.environments.len() => Some(i + 1),
                            Some(_) => None,
                        };
                        self.active_env = next;
                        save_active_env(next);
                        *var_idx = 0;
                    }
                    KeyCode::Left | KeyCode::Char('h') if !self.environments.is_empty() => {
                        let prev = match self.active_env {
                            None => Some(self.environments.len() - 1),
                            Some(0) => None,
                            Some(i) => Some(i - 1),
                        };
                        self.active_env = prev;
                        save_active_env(prev);
                        *var_idx = 0;
                    }
                    KeyCode::Char('N') => {
                        self.input_mode = InputMode::EnvNamePrompt {
                            is_new: true,
                            buffer: String::new(),
                        };
                    }
                    KeyCode::Char('R') => {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get(env_idx)
                        {
                            self.input_mode = InputMode::EnvNamePrompt {
                                is_new: false,
                                buffer: env.name.clone(),
                            };
                        }
                    }
                    KeyCode::Char('D') => {
                        if let Some(env_idx) = self.active_env {
                            let removed = self.environments.remove(env_idx);
                            let next = if self.environments.is_empty() {
                                None
                            } else {
                                Some(env_idx.min(self.environments.len() - 1))
                            };
                            self.active_env = next;
                            save_active_env(next);
                            save_environments(&self.environments);
                            *var_idx = 0;
                            *editing_kv = None;
                            let _ = tx.send(Action::Notify {
                                message: format!("Deleted environment '{}'", removed.name),
                                is_error: false,
                            });
                        }
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get(env_idx)
                            && !env.vars.is_empty()
                        {
                            *var_idx = (*var_idx + 1).min(env.vars.len() - 1);
                        }
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        *var_idx = var_idx.saturating_sub(1);
                    }
                    KeyCode::Char(' ') => {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get_mut(env_idx)
                            && let Some(pair) = env.vars.get_mut(*var_idx)
                        {
                            pair.enabled = !pair.enabled;
                            save_environments(&self.environments);
                        }
                    }
                    KeyCode::Char('a') => {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get_mut(env_idx)
                        {
                            env.vars.push(KeyValuePair::new("", ""));
                            *var_idx = env.vars.len() - 1;
                            *editing_kv = Some((false, String::new()));
                        }
                    }
                    KeyCode::Enter | KeyCode::Char('e') => {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get(env_idx)
                            && let Some(pair) = env.vars.get(*var_idx)
                        {
                            *editing_kv = Some((false, pair.key.clone()));
                        }
                    }
                    KeyCode::Char('x') | KeyCode::Delete => {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get_mut(env_idx)
                            && *var_idx < env.vars.len()
                        {
                            env.vars.remove(*var_idx);
                            if !env.vars.is_empty() {
                                *var_idx = (*var_idx).min(env.vars.len() - 1);
                            }
                            save_environments(&self.environments);
                        }
                    }
                    _ => {}
                }
            }
            InputMode::EnvNamePrompt { is_new, buffer } => match key.code {
                KeyCode::Esc => {
                    self.input_mode = InputMode::EnvModal {
                        var_idx: 0,
                        editing_kv: None,
                    };
                }
                KeyCode::Enter => {
                    let name = buffer.trim().to_string();
                    if name.is_empty() {
                        let _ = tx.send(Action::Notify {
                            message: "Environment name cannot be empty".to_string(),
                            is_error: true,
                        });
                    } else if *is_new {
                        if self
                            .environments
                            .iter()
                            .any(|e| e.name.eq_ignore_ascii_case(&name))
                        {
                            let _ = tx.send(Action::Notify {
                                message: format!("Environment '{name}' already exists"),
                                is_error: true,
                            });
                        } else {
                            self.environments.push(HttpEnvironment {
                                name: name.clone(),
                                vars: vec![KeyValuePair::new("base_url", "https://")],
                            });
                            let idx = self.environments.len() - 1;
                            self.active_env = Some(idx);
                            save_active_env(Some(idx));
                            save_environments(&self.environments);
                            let _ = tx.send(Action::Notify {
                                message: format!("Created environment '{name}'"),
                                is_error: false,
                            });
                            self.input_mode = InputMode::EnvModal {
                                var_idx: 0,
                                editing_kv: None,
                            };
                        }
                    } else {
                        if let Some(env_idx) = self.active_env
                            && let Some(env) = self.environments.get_mut(env_idx)
                        {
                            let old_name = env.name.clone();
                            env.name = name.clone();
                            save_environments(&self.environments);
                            let _ = tx.send(Action::Notify {
                                message: format!("Renamed environment '{old_name}' -> '{name}'"),
                                is_error: false,
                            });
                            self.input_mode = InputMode::EnvModal {
                                var_idx: 0,
                                editing_kv: None,
                            };
                        } else {
                            self.input_mode = InputMode::Normal;
                        }
                    }
                }
                KeyCode::Backspace => {
                    buffer.pop();
                }
                KeyCode::Char(c) => {
                    buffer.push(c);
                }
                _ => {}
            },
            InputMode::ConfirmDelete { target } => {
                let target = target.clone();
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = InputMode::Normal;
                        match target {
                            DeleteTarget::Folder { path, .. } => self.delete_folder(&path, tx),
                            DeleteTarget::Request { index, .. } => self.delete_request(index, tx),
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = InputMode::Normal;
                    }
                    _ => {}
                }
            }
        }
        true
    }
}
