use super::*;

impl DockerClient {
    pub async fn ping(&self) -> Result<()> {
        self.inner.ping().await?;
        Ok(())
    }

    pub async fn list_containers(&self) -> Result<Vec<ContainerItem>> {
        let options = Some(ListContainersOptions::<String> {
            all: true,
            ..Default::default()
        });
        let raw = self.inner.list_containers(options).await?;

        let items = raw
            .into_iter()
            .map(|c| {
                let id = c.id.unwrap_or_default();
                let short_id: String = id.chars().take(12).collect();
                let name = c
                    .names
                    .and_then(|n| n.into_iter().next())
                    .map(|n| n.trim_start_matches('/').to_string())
                    .unwrap_or_else(|| short_id.clone());
                let image = c.image.unwrap_or_else(|| "<none>".to_string());
                let state = c.state.unwrap_or_else(|| "unknown".to_string());
                let status = c.status.unwrap_or_default();

                let ports = c
                    .ports
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| {
                        let priv_port = p.private_port;
                        let typ = p.typ.map(|t| t.to_string()).unwrap_or_default();
                        match p.public_port {
                            Some(pub_port) => format!("{pub_port}->{priv_port}/{typ}"),
                            None => format!("{priv_port}/{typ}"),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");

                let labels = c.labels.unwrap_or_default();
                let compose_project = labels
                    .get(LABEL_COMPOSE_PROJECT)
                    .filter(|v| !v.is_empty())
                    .cloned();
                let compose_service = labels
                    .get(LABEL_COMPOSE_SERVICE)
                    .filter(|v| !v.is_empty())
                    .cloned();
                let compose_working_dir = labels
                    .get(LABEL_COMPOSE_WORKING_DIR)
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from);
                let compose_config_files = labels
                    .get(LABEL_COMPOSE_CONFIG_FILES)
                    .filter(|v| !v.is_empty())
                    .cloned();

                ContainerItem {
                    id,
                    short_id,
                    name,
                    image,
                    state,
                    status,
                    ports,
                    compose_project,
                    compose_service,
                    compose_working_dir,
                    compose_config_files,
                }
            })
            .collect();

        Ok(items)
    }

    pub async fn list_images(&self) -> Result<Vec<ImageItem>> {
        let options = Some(ListImagesOptions::<String> {
            all: false,
            ..Default::default()
        });
        let raw = self.inner.list_images(options).await?;

        let items = raw
            .into_iter()
            .map(|img| {
                let id = img.id;
                let short_id = id.trim_start_matches("sha256:").chars().take(12).collect();
                let repo_tags = if img.repo_tags.is_empty() {
                    "<none>:<none>".to_string()
                } else {
                    img.repo_tags.join(", ")
                };
                let size = format_bytes(img.size);
                let created = DateTime::<Utc>::from_timestamp(img.created, 0)
                    .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_default();

                ImageItem {
                    id,
                    short_id,
                    repo_tags,
                    size,
                    created,
                }
            })
            .collect();

        Ok(items)
    }
}
