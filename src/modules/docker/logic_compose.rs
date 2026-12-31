use super::*;

const MSG_NO_COMPOSE_PROJECT: &str = "No compose project selected";
const MSG_NO_COMPOSE_CONFIG: &str = "No compose config file for this project";
const MSG_COMPOSE_CONFIG_MISSING: &str = "Compose config file not found: ";

impl DockerModule {
    pub(super) fn open_compose_tab(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.sub_tab = DockerSubTab::Compose;
        self.focus = FocusPane::List;
        self.stop_container_streams();
        let projects = self.compose_projects();
        if projects.is_empty() {
            self.compose_table_state.select(None);
            self.active_compose_project = None;
        } else if self.compose_table_state.selected().is_none() {
            self.compose_table_state.select(Some(0));
        }
        self.on_compose_project_selected(tx);
    }

    pub(super) fn stop_compose_logs(&mut self) {
        if let Some(cancel) = self.compose_log_cancel.take() {
            cancel.cancel();
        }
        self.active_compose_project = None;
        self.compose_logs.clear();
        self.compose_log_scroll = 0;
    }

    pub(super) fn on_compose_project_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(project) = self.selected_compose_project() else {
            return;
        };
        if self.active_compose_project.as_deref() == Some(project.name.as_str()) {
            return;
        }
        self.stop_compose_logs();
        self.active_compose_project = Some(project.name.clone());
        self.start_compose_action(ComposeAction::Logs, tx);
    }

    /// Open the selected compose project's `index`-th config file in the
    /// external editor (`$EDITOR` / host Neovim), matching Git's open-file flow.
    pub(super) fn open_compose_config(&self, index: usize, tx: &mpsc::UnboundedSender<Action>) {
        let Some(project) = self.selected_compose_project() else {
            let _ = tx.send(Action::Notify {
                message: MSG_NO_COMPOSE_PROJECT.to_string(),
                is_error: true,
            });
            return;
        };
        let Some(path) = project.config_files.get(index) else {
            let _ = tx.send(Action::Notify {
                message: MSG_NO_COMPOSE_CONFIG.to_string(),
                is_error: true,
            });
            return;
        };
        if !path.is_file() {
            let _ = tx.send(Action::Notify {
                message: format!("{MSG_COMPOSE_CONFIG_MISSING}{}", path.display()),
                is_error: true,
            });
            return;
        }
        let _ = tx.send(Action::OpenCode {
            file: path.to_string_lossy().into_owned(),
            line: None,
            symbol: None,
            reload_git: false,
        });
    }

    pub(super) fn confirm_compose_down(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(project) = self.selected_compose_project() else {
            let _ = tx.send(Action::Notify {
                message: "Select a compose project first".to_string(),
                is_error: true,
            });
            return;
        };
        self.confirm_modal = Some(ConfirmTarget::ComposeDown { project });
    }

    pub(super) fn start_compose_action(
        &mut self,
        action: ComposeAction,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(client) = self.client.clone() else {
            let _ = tx.send(Action::Notify {
                message: "Docker daemon not connected".to_string(),
                is_error: true,
            });
            return;
        };
        let Some(project) = self.selected_compose_project() else {
            let _ = tx.send(Action::Notify {
                message: "Select a compose project first".to_string(),
                is_error: true,
            });
            return;
        };
        let name = project.name.clone();
        let tx = tx.clone();

        if action == ComposeAction::Logs {
            self.stop_compose_logs();
            self.active_compose_project = Some(name.clone());
            let cancel = CancellationToken::new();
            self.compose_log_cancel = Some(cancel.clone());
            tokio::spawn(async move {
                client.stream_compose_logs(&project, tx, cancel).await;
            });
            return;
        }

        self.modal = DockerModal::ComposeOutput {
            project: name.clone(),
            action,
            output: String::new(),
            scroll: 0,
            is_error: false,
            running: true,
        };
        let _ = tx.send(Action::Notify {
            message: format!("{} compose project {}...", action.gerund(), name),
            is_error: false,
        });
        tokio::spawn(async move {
            let result = client
                .run_compose(&project, action)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Action::Docker(DockerAction::ComposeOperationFinished {
                project: name,
                action,
                result,
            }));
        });
    }
}
