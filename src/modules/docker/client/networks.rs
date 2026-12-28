use super::*;

impl DockerClient {
    pub async fn list_networks(&self) -> Result<Vec<NetworkItem>> {
        let raw = self
            .inner
            .list_networks(None::<ListNetworksOptions<String>>)
            .await?;
        let items = raw
            .into_iter()
            .map(|n| {
                let id = n.id.unwrap_or_default();
                let short_id: String = id.chars().take(12).collect();
                let ipam = n.ipam.and_then(|i| i.config).unwrap_or_default();
                let subnet = ipam
                    .iter()
                    .filter_map(|c| c.subnet.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                let gateway = ipam
                    .iter()
                    .filter_map(|c| c.gateway.clone())
                    .collect::<Vec<_>>()
                    .join(", ");
                NetworkItem {
                    id,
                    short_id,
                    name: n.name.unwrap_or_else(|| "<none>".to_string()),
                    driver: n.driver.unwrap_or_else(|| "-".to_string()),
                    scope: n.scope.unwrap_or_else(|| "-".to_string()),
                    subnet,
                    gateway,
                    internal: n.internal.unwrap_or(false),
                    containers: n.containers.map(|c| c.len()).unwrap_or(0),
                }
            })
            .collect();
        Ok(items)
    }

    pub async fn list_volumes(&self) -> Result<Vec<VolumeItem>> {
        let resp = self
            .inner
            .list_volumes(None::<ListVolumesOptions<String>>)
            .await?;
        let items = resp
            .volumes
            .unwrap_or_default()
            .into_iter()
            .map(|v| {
                let created = v
                    .created_at
                    .map(|c| c.chars().take(16).collect::<String>().replace('T', " "))
                    .unwrap_or_default();
                let (size, ref_count) = match v.usage_data {
                    Some(u) => (
                        format_bytes_adaptive(u.size.max(0) as u64),
                        u.ref_count.max(0) as usize,
                    ),
                    None => ("-".to_string(), 0),
                };
                VolumeItem {
                    name: v.name,
                    driver: v.driver,
                    mountpoint: v.mountpoint,
                    created,
                    size,
                    ref_count,
                }
            })
            .collect();
        Ok(items)
    }

    pub async fn remove_network(&self, id: &str) -> Result<()> {
        self.inner.remove_network(id).await?;
        Ok(())
    }

    pub async fn remove_volume(&self, name: &str) -> Result<()> {
        self.inner
            .remove_volume(name, None::<bollard::volume::RemoveVolumeOptions>)
            .await?;
        Ok(())
    }

    /// Prune stopped containers. Returns (removed_count, reclaimed_bytes).
    pub async fn prune_containers(&self) -> Result<(usize, u64)> {
        let resp = self
            .inner
            .prune_containers(None::<PruneContainersOptions<String>>)
            .await?;
        Ok((
            resp.containers_deleted.map(|v| v.len()).unwrap_or(0),
            resp.space_reclaimed.unwrap_or(0).max(0) as u64,
        ))
    }

    /// Prune dangling images. Returns (removed_count, reclaimed_bytes).
    pub async fn prune_images(&self) -> Result<(usize, u64)> {
        let resp = self
            .inner
            .prune_images(None::<PruneImagesOptions<String>>)
            .await?;
        let removed = resp
            .images_deleted
            .unwrap_or_default()
            .into_iter()
            .filter(|i| i.deleted.is_some())
            .count();
        Ok((removed, resp.space_reclaimed.unwrap_or(0).max(0) as u64))
    }

    /// Prune unused volumes. Returns (removed_count, reclaimed_bytes).
    pub async fn prune_volumes(&self) -> Result<(usize, u64)> {
        let resp = self
            .inner
            .prune_volumes(None::<PruneVolumesOptions<String>>)
            .await?;
        Ok((
            resp.volumes_deleted.map(|v| v.len()).unwrap_or(0),
            resp.space_reclaimed.unwrap_or(0).max(0) as u64,
        ))
    }

    /// Prune unused networks. Returns removed count.
    pub async fn prune_networks(&self) -> Result<usize> {
        let resp = self
            .inner
            .prune_networks(None::<PruneNetworksOptions<String>>)
            .await?;
        Ok(resp.networks_deleted.map(|v| v.len()).unwrap_or(0))
    }
}
