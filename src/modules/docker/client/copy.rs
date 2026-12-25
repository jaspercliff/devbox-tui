use super::*;

impl DockerClient {
    pub async fn copy_from_container(
        &self,
        container_id: &str,
        container_path: &str,
        dest_dir: &Path,
    ) -> Result<PathBuf> {
        let options = Some(DownloadFromContainerOptions {
            path: container_path.to_string(),
        });
        let mut stream = Box::pin(self.inner.download_from_container(container_id, options));
        let mut archive = Vec::new();
        while let Some(chunk) = stream.next().await {
            archive.extend_from_slice(&chunk?);
        }
        let (name, data) = tar_first_file(&archive).ok_or_else(|| {
            anyhow::anyhow!("no regular file found in archive for '{container_path}'")
        })?;
        let file_name = Path::new(&name)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("container-file");
        let dest = dest_dir.join(file_name);
        std::fs::write(&dest, data)?;
        Ok(dest)
    }
}
