use super::*;

pub const CONTAINER_ROOT: &str = "/";
pub const PATH_SEPARATOR: char = '/';
pub const PARENT_SEGMENT: &str = "..";
pub const CURRENT_SEGMENT: &str = ".";
pub const DEFAULT_COPY_FILENAME: &str = "container-file";

/// Normalize a path inside the container: must be absolute, no `..` segments.
pub fn normalize_container_path(path: &str) -> Result<String> {
    let path = path.trim();
    if !path.starts_with(CONTAINER_ROOT) {
        anyhow::bail!("container path must be absolute: {path}");
    }
    let mut parts = Vec::new();
    for part in path.split(PATH_SEPARATOR) {
        if part.is_empty() || part == CURRENT_SEGMENT {
            continue;
        }
        if part == PARENT_SEGMENT {
            anyhow::bail!("container path must not contain '..': {path}");
        }
        parts.push(part);
    }
    Ok(format!("{CONTAINER_ROOT}{}", parts.join("/")))
}

pub fn parent_container_path(path: &str) -> String {
    let trimmed = path.trim_end_matches(PATH_SEPARATOR);
    match trimmed.rfind(PATH_SEPARATOR) {
        Some(0) => CONTAINER_ROOT.to_string(),
        Some(idx) => trimmed[..idx].to_string(),
        None => CONTAINER_ROOT.to_string(),
    }
}

fn basename(path: &str) -> String {
    path.trim_end_matches(PATH_SEPARATOR)
        .rsplit(PATH_SEPARATOR)
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_COPY_FILENAME)
        .to_string()
}

async fn download_tar(
    client: &DockerClient,
    container_id: &str,
    container_path: &str,
) -> Result<Vec<u8>> {
    let options = Some(DownloadFromContainerOptions {
        path: container_path.to_string(),
    });
    let mut stream = Box::pin(client.inner.download_from_container(container_id, options));
    let mut archive = Vec::new();
    while let Some(chunk) = stream.next().await {
        archive.extend_from_slice(&chunk?);
    }
    Ok(archive)
}

fn strip_root_prefix<'a>(name: &'a str, root: &str) -> Option<&'a str> {
    let root = root.trim_end_matches(PATH_SEPARATOR);
    if root.is_empty() {
        return Some(name);
    }
    name.strip_prefix(root)?.strip_prefix(PATH_SEPARATOR)
}

/// Parse direct children from a container tar archive without needing a daemon.
pub fn parse_directory_entries(
    archive: &[u8],
    requested_path: &str,
) -> Result<Vec<ContainerFileEntry>> {
    let path = normalize_container_path(requested_path)?;
    let entries = parse_tar_entries(archive);
    let Some(first) = entries.first() else {
        anyhow::bail!("no such file or directory in container: {path}");
    };

    let base_dir = if first.is_dir() {
        path.clone()
    } else {
        parent_container_path(&path)
    };
    let base_display = base_dir.trim_end_matches(PATH_SEPARATOR);
    let prefix = first.name.trim_end_matches(PATH_SEPARATOR);

    let mut children: HashMap<String, ContainerFileEntry> = HashMap::new();
    for entry in entries.iter().skip(1) {
        let Some(rest) = entry.name.strip_prefix(prefix) else {
            continue;
        };
        let rest = rest.trim_start_matches(PATH_SEPARATOR);
        let (child_name, has_nested) = match rest.split_once(PATH_SEPARATOR) {
            Some((name, tail)) => (name.trim_end_matches(PATH_SEPARATOR), !tail.is_empty()),
            None => (rest.trim_end_matches(PATH_SEPARATOR), false),
        };
        if child_name.is_empty() || child_name == CURRENT_SEGMENT || child_name == PARENT_SEGMENT {
            continue;
        }
        let is_dir = entry.is_dir() || has_nested || rest.ends_with(PATH_SEPARATOR);
        let full_path = if base_display.is_empty() {
            format!("{CONTAINER_ROOT}{child_name}")
        } else {
            format!("{base_display}/{child_name}")
        };
        let candidate = ContainerFileEntry {
            name: child_name.to_string(),
            path: full_path,
            is_dir,
            is_symlink: entry.is_symlink(),
            link_target: entry.link_target.clone(),
            size: entry.is_regular().then_some(entry.data.len() as u64),
        };
        children
            .entry(candidate.name.clone())
            .and_modify(|existing| {
                // Prefer a real directory entry over a synthetic/nested one.
                if candidate.is_dir && !existing.is_dir {
                    *existing = candidate.clone();
                } else if candidate.size.is_some() && existing.size.is_none() {
                    existing.size = candidate.size;
                }
            })
            .or_insert(candidate);
    }

    if children.is_empty() && !first.is_dir() {
        let name = basename(&path);
        return Ok(vec![ContainerFileEntry {
            name,
            path,
            is_dir: false,
            is_symlink: first.is_symlink(),
            link_target: first.link_target.clone(),
            size: first.is_regular().then_some(first.data.len() as u64),
        }]);
    }

    let mut list: Vec<ContainerFileEntry> = children.into_values().collect();
    list.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(list)
}

impl DockerClient {
    /// List direct children of a directory (or a single file) inside a container.
    pub async fn list_container_dir(
        &self,
        container_id: &str,
        container_path: &str,
    ) -> Result<Vec<ContainerFileEntry>> {
        let path = normalize_container_path(container_path)?;
        let archive = download_tar(self, container_id, &path).await?;
        parse_directory_entries(&archive, &path)
    }

    /// Copy one or more container files/directories out to `dest_dir`,
    /// preserving relative directory structure and blocking path traversal.
    pub async fn download_container_paths(
        &self,
        container_id: &str,
        paths: &[String],
        dest_dir: &Path,
    ) -> Result<usize> {
        let mut copied = 0usize;
        for raw_path in paths {
            let path = normalize_container_path(raw_path)?;
            let archive = download_tar(self, container_id, &path).await?;
            let entries = parse_tar_entries(&archive);
            let Some(first) = entries.first() else {
                anyhow::bail!("no such file or directory in container: {path}");
            };
            let root = first.name.trim_end_matches(PATH_SEPARATOR);
            let is_single_file = !first.is_dir() && entries.len() == 1;
            let dir_prefix = if path == CONTAINER_ROOT || is_single_file {
                None
            } else {
                Some(basename(&path))
            };

            for entry in &entries {
                if !entry.is_regular() {
                    continue;
                }
                let rel = if is_single_file {
                    basename(&path)
                } else {
                    let stripped = strip_root_prefix(&entry.name, root)
                        .map(|s| s.trim_start_matches(PATH_SEPARATOR).to_string())
                        .unwrap_or_default();
                    match &dir_prefix {
                        Some(prefix) if !stripped.is_empty() => format!("{prefix}/{stripped}"),
                        _ => stripped,
                    }
                };
                if rel.is_empty() {
                    continue;
                }
                let Some(dest) = safe_join(dest_dir, &rel) else {
                    anyhow::bail!("unsafe path in container archive: {}", entry.name);
                };
                if dest.exists() {
                    anyhow::bail!("destination already exists: {}", dest.display());
                }
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&dest, entry.data)?;
                copied += 1;
            }
        }
        Ok(copied)
    }
}
