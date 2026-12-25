use super::*;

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
            DockerModal::ExecOutput {
                container,
                command,
                output,
                mut scroll,
                is_error,
                running,
            } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return true,
                    KeyCode::Char('j') | KeyCode::Down => scroll = scroll.saturating_add(2),
                    KeyCode::Char('k') | KeyCode::Up => scroll = scroll.saturating_sub(2),
                    KeyCode::Char('g') => scroll = 0,
                    KeyCode::Char('G') => scroll = scroll.saturating_add(500),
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
            DockerModal::CopyFile { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let path = buffer.trim().to_string();
                        if path.is_empty() {
                            self.modal = DockerModal::CopyFile { buffer };
                        } else {
                            self.start_copy_file(path, tx);
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = DockerModal::CopyFile { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = DockerModal::CopyFile { buffer };
                    }
                    _ => self.modal = DockerModal::CopyFile { buffer },
                }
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

    pub(super) fn start_copy_file(
        &mut self,
        container_path: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let Some(c) = self.selected_container().cloned() else {
            let _ = tx.send(Action::Notify {
                message: "Select a container first".to_string(),
                is_error: true,
            });
            return;
        };
        let tx = tx.clone();
        let dest_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let _ = tx.send(Action::Notify {
            message: format!("Copying {container_path} from {}...", c.name),
            is_error: false,
        });
        tokio::spawn(async move {
            match client
                .copy_from_container(&c.id, &container_path, &dest_dir)
                .await
            {
                Ok(path) => {
                    let _ = tx.send(Action::Notify {
                        message: format!("Copied to {}", path.display()),
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(Action::Notify {
                        message: format!("Copy failed: {e}"),
                        is_error: true,
                    });
                }
            }
        });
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
