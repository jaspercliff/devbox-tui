use super::*;

impl DockerModule {
    pub(super) fn open_backend_selector(&mut self) {
        let mut specs = discover_connections();
        if specs.is_empty() {
            specs.push(ConnectionSpec::default());
        }
        let selected = specs
            .iter()
            .position(|s| s.name == self.active_connection)
            .unwrap_or(0);
        self.connections = specs;
        self.modal = DockerModal::BackendSelector { selected };
    }

    /// A ping failure used to leave an empty list with no explanation. Try the
    /// next usable backend, otherwise tell the user why the view is empty.
    pub(super) fn on_connection_failed(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let failed = self.active_connection.clone();
        self.failed_connections.insert(failed.clone());
        let next = self
            .connections
            .iter()
            .find(|s| {
                s.name != failed
                    && !self.failed_connections.contains(&s.name)
                    && connection_is_available(s)
            })
            .map(|s| s.name.clone());
        if let Some(name) = next {
            let _ = tx.send(Action::Notify {
                message: format!("{failed} unreachable, switching to {name}"),
                is_error: true,
            });
            self.switch_connection(name, tx);
        } else {
            let _ = tx.send(Action::Notify {
                message: format!("Docker daemon unreachable ({failed})"),
                is_error: true,
            });
        }
    }

    pub(super) fn switch_connection(&mut self, name: String, tx: &mpsc::UnboundedSender<Action>) {
        let Some(spec) = find_connection(&self.connections, &name) else {
            let _ = tx.send(Action::Notify {
                message: format!("Unknown connection: {name}"),
                is_error: true,
            });
            return;
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = DockerClient::connect_to(&spec)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Action::Docker(DockerAction::ConnectionChanged {
                name: spec.name.clone(),
                result,
            }));
        });
    }
}
