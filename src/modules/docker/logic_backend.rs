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
