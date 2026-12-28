use super::*;

const SCROLL_STEP: u16 = 3;
const PAGE_SCROLL_STEP: u16 = 12;
const EDGE_SCROLL_ADD: u16 = 500;
const EDGE_LIST_STEP: isize = 100_000;

impl DockerModule {
    pub(super) fn handle_modal_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        if matches!(self.modal, DockerModal::None) {
            return false;
        }
        match std::mem::replace(&mut self.modal, DockerModal::None) {
            DockerModal::None => false,
            DockerModal::Pull { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let image = buffer.trim().to_string();
                        if image.is_empty() {
                            self.modal = DockerModal::Pull { buffer };
                        } else {
                            self.start_pull(image, tx);
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = DockerModal::Pull { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = DockerModal::Pull { buffer };
                    }
                    _ => self.modal = DockerModal::Pull { buffer },
                }
                true
            }
            DockerModal::Exec { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let command = buffer.trim().to_string();
                        if command.is_empty() {
                            self.modal = DockerModal::Exec { buffer };
                        } else {
                            self.start_exec(command, tx);
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = DockerModal::Exec { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = DockerModal::Exec { buffer };
                    }
                    _ => self.modal = DockerModal::Exec { buffer },
                }
                true
            }
            DockerModal::SaveLogs { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let path = buffer.trim().to_string();
                        if path.is_empty() {
                            self.modal = DockerModal::SaveLogs { buffer };
                        } else {
                            self.modal = DockerModal::None;
                            self.save_logs_to_file(&path, tx);
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = DockerModal::SaveLogs { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = DockerModal::SaveLogs { buffer };
                    }
                    _ => self.modal = DockerModal::SaveLogs { buffer },
                }
                true
            }
            DockerModal::ExecOutput {
                container,
                command,
                output,
                mut scroll,
                is_error,
                running,
            } => {
                if self.pending_g {
                    self.pending_g = false;
                    if key.code == KeyCode::Char('g') {
                        scroll = 0;
                    }
                    self.modal = DockerModal::ExecOutput {
                        container,
                        command,
                        output,
                        scroll,
                        is_error,
                        running,
                    };
                    return true;
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return true,
                    KeyCode::Char('j') | KeyCode::Down => {
                        scroll = scroll.saturating_add(SCROLL_STEP)
                    }
                    KeyCode::Char('k') | KeyCode::Up => scroll = scroll.saturating_sub(SCROLL_STEP),
                    KeyCode::Char('g') => self.pending_g = true,
                    KeyCode::Char('G') => scroll = scroll.saturating_add(EDGE_SCROLL_ADD),
                    KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        scroll = scroll.saturating_add(PAGE_SCROLL_STEP);
                    }
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        scroll = scroll.saturating_sub(PAGE_SCROLL_STEP);
                    }
                    KeyCode::Char('y') => {
                        let text = if output.is_empty() {
                            format!("$ {command}\n(no output)")
                        } else {
                            format!("$ {command}\n{output}")
                        };
                        match copy_to_clipboard(&text) {
                            Ok(()) => {
                                let _ = tx.send(Action::Notify {
                                    message: "Copied exec output to clipboard".to_string(),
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
                    _ => {}
                }
                self.modal = DockerModal::ExecOutput {
                    container,
                    command,
                    output,
                    scroll,
                    is_error,
                    running,
                };
                true
            }
            DockerModal::ComposeOutput {
                project,
                action,
                output,
                mut scroll,
                is_error,
                running,
            } => {
                if self.pending_g {
                    self.pending_g = false;
                    if key.code == KeyCode::Char('g') {
                        scroll = 0;
                    }
                    self.modal = DockerModal::ComposeOutput {
                        project,
                        action,
                        output,
                        scroll,
                        is_error,
                        running,
                    };
                    return true;
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return true,
                    KeyCode::Char('j') | KeyCode::Down => {
                        scroll = scroll.saturating_add(SCROLL_STEP)
                    }
                    KeyCode::Char('k') | KeyCode::Up => scroll = scroll.saturating_sub(SCROLL_STEP),
                    KeyCode::Char('g') => self.pending_g = true,
                    KeyCode::Char('G') => scroll = scroll.saturating_add(EDGE_SCROLL_ADD),
                    KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        scroll = scroll.saturating_add(PAGE_SCROLL_STEP);
                    }
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        scroll = scroll.saturating_sub(PAGE_SCROLL_STEP);
                    }
                    KeyCode::Char('y') => match copy_to_clipboard(&output) {
                        Ok(()) => {
                            let _ = tx.send(Action::Notify {
                                message: "Copied compose output to clipboard".to_string(),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(Action::Notify {
                                message: err,
                                is_error: true,
                            });
                        }
                    },
                    _ => {}
                }
                self.modal = DockerModal::ComposeOutput {
                    project,
                    action,
                    output,
                    scroll,
                    is_error,
                    running,
                };
                true
            }
            DockerModal::FileBrowser => {
                if self.pending_g {
                    self.pending_g = false;
                    if key.code == KeyCode::Char('g') {
                        self.browser_move(-EDGE_LIST_STEP);
                    }
                    self.modal = DockerModal::FileBrowser;
                    return true;
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.close_file_browser();
                        return true;
                    }
                    KeyCode::Char('j') | KeyCode::Down => self.browser_move(1),
                    KeyCode::Char('k') | KeyCode::Up => self.browser_move(-1),
                    KeyCode::Char('g') => self.pending_g = true,
                    KeyCode::Char('G') | KeyCode::End => self.browser_move(EDGE_LIST_STEP),
                    KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => self.browser_enter(tx),
                    KeyCode::Backspace | KeyCode::Char('h') | KeyCode::Left => {
                        self.browser_parent(tx);
                    }
                    KeyCode::Char('v') | KeyCode::Char(' ') => self.browser_toggle_mark(),
                    KeyCode::Char('V') => self.browser_mark_all(),
                    KeyCode::Char('y') => self.browser_start_copy(tx),
                    KeyCode::Char('/') => {
                        self.modal = DockerModal::FileBrowserPath {
                            buffer: self
                                .file_browser
                                .as_ref()
                                .map(|b| b.current_dir.clone())
                                .unwrap_or_else(|| CONTAINER_ROOT.to_string()),
                        };
                    }
                    _ => {}
                }
                self.modal = DockerModal::FileBrowser;
                true
            }
            DockerModal::FileBrowserPath { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {
                        self.modal = DockerModal::FileBrowser;
                    }
                    KeyCode::Enter => {
                        let path = buffer.trim().to_string();
                        self.modal = DockerModal::FileBrowser;
                        self.load_file_browser_dir(path, tx);
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = DockerModal::FileBrowserPath { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = DockerModal::FileBrowserPath { buffer };
                    }
                    _ => self.modal = DockerModal::FileBrowserPath { buffer },
                }
                true
            }
            DockerModal::BackendSelector { mut selected } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return true,
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(self.connections.len().saturating_sub(1));
                    }
                    KeyCode::Char('k') | KeyCode::Up => selected = selected.saturating_sub(1),
                    KeyCode::Enter => {
                        if let Some(spec) = self.connections.get(selected).cloned() {
                            self.modal = DockerModal::None;
                            self.switch_connection(spec.name, tx);
                            return true;
                        }
                    }
                    _ => {}
                }
                self.modal = DockerModal::BackendSelector { selected };
                true
            }
            DockerModal::Run {
                mut focus,
                mut fields,
            } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Tab | KeyCode::Down => {
                        focus = (focus + 1) % fields.len();
                        self.modal = DockerModal::Run { focus, fields };
                    }
                    KeyCode::BackTab | KeyCode::Up => {
                        focus = (focus + fields.len() - 1) % fields.len();
                        self.modal = DockerModal::Run { focus, fields };
                    }
                    KeyCode::Enter => {
                        let image = fields[0].trim().to_string();
                        if image.is_empty() {
                            self.modal = DockerModal::Run { focus: 0, fields };
                            let _ = tx.send(Action::Notify {
                                message: "Image is required".to_string(),
                                is_error: true,
                            });
                        } else {
                            self.start_run(fields, tx);
                        }
                    }
                    KeyCode::Backspace => {
                        fields[focus].pop();
                        self.modal = DockerModal::Run { focus, fields };
                    }
                    KeyCode::Char(c) => {
                        fields[focus].push(c);
                        self.modal = DockerModal::Run { focus, fields };
                    }
                    _ => self.modal = DockerModal::Run { focus, fields },
                }
                true
            }
        }
    }

    pub(super) fn start_run(&mut self, fields: [String; 5], tx: &mpsc::UnboundedSender<Action>) {
        let Some(client) = self.client.clone() else {
            let _ = tx.send(Action::Notify {
                message: "Docker daemon not connected".to_string(),
                is_error: true,
            });
            return;
        };
        let tx = tx.clone();
        let [image, name, ports, env, cmd] = fields;
        let label = if name.trim().is_empty() {
            image.clone()
        } else {
            name.trim().to_string()
        };
        tokio::spawn(async move {
            match client
                .run_container(&image, &name, &cmd, &ports, &env)
                .await
            {
                Ok(id) => {
                    let short: String = id.chars().take(12).collect();
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("Started container {label} ({short})"),
                        is_error: false,
                    }));
                }
                Err(e) => {
                    let _ = tx.send(Action::Docker(DockerAction::OperationFinished {
                        message: format!("Run failed: {e}"),
                        is_error: true,
                    }));
                }
            }
        });
    }
}
