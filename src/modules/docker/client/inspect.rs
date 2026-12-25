use super::*;

impl DockerClient {
    pub async fn inspect_container(&self, id: &str) -> Result<ContainerDetail> {
        let info = self.inner.inspect_container(id, None).await?;
        let name = info
            .name
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_string();
        let config = info.config.unwrap_or_default();
        let image = config.image.unwrap_or_default();
        let state = info
            .state
            .and_then(|s| s.status)
            .map(|s| s.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let cmd = config.cmd.unwrap_or_default().join(" ");
        let env = config.env.unwrap_or_default();

        let mounts = info
            .mounts
            .unwrap_or_default()
            .into_iter()
            .map(|m| {
                let src = m.source.unwrap_or_default();
                let dst = m.destination.unwrap_or_default();
                let mode = m.mode.unwrap_or_default();
                if mode.is_empty() {
                    format!("{src} -> {dst}")
                } else {
                    format!("{src} -> {dst} ({mode})")
                }
            })
            .collect();

        let networks = info
            .network_settings
            .as_ref()
            .and_then(|ns| ns.networks.as_ref())
            .map(|nets| {
                nets.iter()
                    .map(|(k, v)| {
                        let ip = v.ip_address.as_deref().unwrap_or("-");
                        format!("{k}: {ip}")
                    })
                    .collect()
            })
            .unwrap_or_default();

        let ports = info
            .network_settings
            .and_then(|ns| ns.ports)
            .unwrap_or_else(HashMap::new)
            .into_iter()
            .map(|(container_port, bindings)| {
                let host = bindings
                    .unwrap_or_default()
                    .into_iter()
                    .map(|b| {
                        format!(
                            "{}:{}",
                            b.host_ip.unwrap_or_else(|| "0.0.0.0".to_string()),
                            b.host_port.unwrap_or_default()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                if host.is_empty() {
                    container_port
                } else {
                    format!("{host} -> {container_port}")
                }
            })
            .collect();

        Ok(ContainerDetail {
            id: id.to_string(),
            name,
            image,
            state,
            cmd,
            mounts,
            networks,
            env,
            ports,
        })
    }
}
