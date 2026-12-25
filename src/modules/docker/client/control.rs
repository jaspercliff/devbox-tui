use super::*;

impl DockerClient {
    pub async fn start_container(&self, id: &str) -> Result<()> {
        self.inner
            .start_container(id, None::<StartContainerOptions<String>>)
            .await?;
        Ok(())
    }

    pub async fn stop_container(&self, id: &str) -> Result<()> {
        self.inner
            .stop_container(id, Some(StopContainerOptions { t: 5 }))
            .await?;
        Ok(())
    }

    pub async fn restart_container(&self, id: &str) -> Result<()> {
        self.inner
            .restart_container(id, Some(RestartContainerOptions { t: 5 }))
            .await?;
        Ok(())
    }

    pub async fn remove_container(&self, id: &str, force: bool) -> Result<()> {
        self.inner
            .remove_container(
                id,
                Some(RemoveContainerOptions {
                    force,
                    ..Default::default()
                }),
            )
            .await?;
        Ok(())
    }

    pub async fn remove_image(&self, id: &str, force: bool) -> Result<()> {
        self.inner
            .remove_image(
                id,
                Some(RemoveImageOptions {
                    force,
                    ..Default::default()
                }),
                None,
            )
            .await?;
        Ok(())
    }

    pub async fn inspect_image(&self, id: &str) -> Result<ImageDetail> {
        let info = self.inner.inspect_image(id).await?;
        let config = info.config.unwrap_or_default();
        let join = |v: Option<Vec<String>>| v.unwrap_or_default().join(" ");

        let exposed_ports = config
            .exposed_ports
            .unwrap_or_default()
            .into_keys()
            .collect::<Vec<_>>();
        let mut volumes = config
            .volumes
            .unwrap_or_default()
            .into_keys()
            .collect::<Vec<_>>();
        volumes.sort();

        Ok(ImageDetail {
            id: info.id.unwrap_or_else(|| id.to_string()),
            tags: info.repo_tags.unwrap_or_default(),
            size: info
                .size
                .map(format_bytes)
                .unwrap_or_else(|| "-".to_string()),
            created: info
                .created
                .map(|c| c.replace('T', " ").chars().take(19).collect())
                .unwrap_or_default(),
            os: info.os.unwrap_or_default(),
            arch: info.architecture.unwrap_or_default(),
            cmd: join(config.cmd),
            entrypoint: join(config.entrypoint),
            workdir: config.working_dir.unwrap_or_default(),
            user: config.user.unwrap_or_default(),
            env: config.env.unwrap_or_default(),
            exposed_ports,
            volumes,
            layers: info
                .root_fs
                .and_then(|r| r.layers)
                .map(|l| l.len())
                .unwrap_or(0),
        })
    }

    pub async fn pause_container(&self, id: &str) -> Result<()> {
        self.inner.pause_container(id).await?;
        Ok(())
    }

    pub async fn unpause_container(&self, id: &str) -> Result<()> {
        self.inner.unpause_container(id).await?;
        Ok(())
    }
}
