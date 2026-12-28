use super::*;

impl DockerClient {
    /// Create and start a container. Empty optional strings are ignored.
    pub async fn run_container(
        &self,
        image: &str,
        name: &str,
        cmd: &str,
        ports: &str,
        env: &str,
    ) -> Result<String> {
        let image = image.trim();
        if image.is_empty() {
            return Err(anyhow::anyhow!("image is required"));
        }
        let cmd_vec: Vec<String> = cmd.split_whitespace().map(|s| s.to_string()).collect();
        let env_vec: Vec<String> = env
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();

        let mut exposed_ports: HashMap<String, HashMap<(), ()>> = HashMap::new();
        let mut port_bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
        for spec in ports.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
            let (host, container) = match spec.split_once(':') {
                Some((h, c)) => (h.trim(), c.trim()),
                None => (spec, spec),
            };
            let container = if container.contains('/') {
                container.to_string()
            } else {
                format!("{container}/tcp")
            };
            exposed_ports.insert(container.clone(), HashMap::new());
            port_bindings.insert(
                container,
                Some(vec![PortBinding {
                    host_ip: None,
                    host_port: Some(host.to_string()),
                }]),
            );
        }

        let config = Config::<String> {
            image: Some(image.to_string()),
            cmd: if cmd_vec.is_empty() {
                None
            } else {
                Some(cmd_vec)
            },
            env: if env_vec.is_empty() {
                None
            } else {
                Some(env_vec)
            },
            exposed_ports: if exposed_ports.is_empty() {
                None
            } else {
                Some(exposed_ports)
            },
            host_config: if port_bindings.is_empty() {
                None
            } else {
                Some(HostConfig {
                    port_bindings: Some(port_bindings),
                    ..Default::default()
                })
            },
            ..Default::default()
        };

        let options = if name.trim().is_empty() {
            None
        } else {
            Some(CreateContainerOptions {
                name: name.trim().to_string(),
                platform: None,
            })
        };
        let created = self.inner.create_container(options, config).await?;
        self.inner
            .start_container(&created.id, None::<StartContainerOptions<String>>)
            .await?;
        Ok(created.id)
    }
}
