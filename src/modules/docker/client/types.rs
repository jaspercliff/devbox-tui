pub(crate) use std::collections::{HashMap, HashSet};
pub(crate) use std::path::{Path, PathBuf};
pub(crate) use std::sync::Arc;

pub(crate) use anyhow::Result;
pub(crate) use bollard::{
    API_DEFAULT_VERSION, Docker,
    container::{
        Config, CreateContainerOptions, DownloadFromContainerOptions, ListContainersOptions,
        LogsOptions, PruneContainersOptions, RemoveContainerOptions, RestartContainerOptions,
        StartContainerOptions, Stats, StatsOptions, StopContainerOptions,
    },
    exec::{CreateExecOptions, StartExecOptions, StartExecResults},
    image::{CreateImageOptions, ListImagesOptions, PruneImagesOptions, RemoveImageOptions},
    models::{HostConfig, PortBinding},
    network::{ListNetworksOptions, PruneNetworksOptions},
    volume::{ListVolumesOptions, PruneVolumesOptions},
};
pub(crate) use chrono::{DateTime, Utc};
pub(crate) use futures_util::StreamExt;
pub(crate) use tokio::sync::mpsc;
pub(crate) use tokio_util::sync::CancellationToken;

use super::backend::{ConnectionSpec, SshTunnelGuard};
use super::helpers::compute_cpu_percent;
pub(crate) use crate::action::{Action, DockerAction};

#[derive(Debug, Clone)]
pub struct ContainerItem {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
    /// `com.docker.compose.project` label, if the container belongs to a compose project.
    pub compose_project: Option<String>,
    pub compose_service: Option<String>,
    /// `com.docker.compose.project.working_dir` label (directory of compose.yaml).
    pub compose_working_dir: Option<PathBuf>,
    /// `com.docker.compose.project.config_files` label.
    pub compose_config_files: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ComposeProject {
    pub name: String,
    pub working_dir: Option<PathBuf>,
    pub config_files: Vec<PathBuf>,
    pub containers: Vec<ContainerItem>,
    pub services: Vec<String>,
}

impl ComposeProject {
    pub fn running_count(&self) -> usize {
        self.containers
            .iter()
            .filter(|c| c.state.eq_ignore_ascii_case("running"))
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerFileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub link_target: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct NetworkItem {
    pub id: String,
    pub short_id: String,
    pub name: String,
    pub driver: String,
    pub scope: String,
    pub subnet: String,
    pub gateway: String,
    pub internal: bool,
    pub containers: usize,
}

#[derive(Debug, Clone)]
pub struct VolumeItem {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
    pub created: String,
    pub size: String,
    pub ref_count: usize,
}

#[derive(Debug, Clone)]
pub struct ImageItem {
    pub id: String,
    pub short_id: String,
    pub repo_tags: String,
    pub size: String,
    pub created: String,
}

#[derive(Debug, Clone)]
pub struct ContainerDetail {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub cmd: String,
    pub mounts: Vec<String>,
    pub networks: Vec<String>,
    pub env: Vec<String>,
    pub ports: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ContainerStats {
    pub cpu_percent: f64,
    pub mem_usage: u64,
    pub mem_limit: u64,
    pub mem_percent: f64,
    pub net_rx: u64,
    pub net_tx: u64,
    pub blk_read: u64,
    pub blk_write: u64,
    pub pids: u64,
}

impl ContainerStats {
    pub fn from_bollard(stats: &Stats) -> Self {
        let cpu_percent = compute_cpu_percent(stats);

        let mem_usage = stats.memory_stats.usage.unwrap_or(0);
        let mem_limit = stats.memory_stats.limit.unwrap_or(0);
        let mem_percent = if mem_limit > 0 {
            (mem_usage as f64 / mem_limit as f64) * 100.0
        } else {
            0.0
        };

        let (mut net_rx, mut net_tx) = (0u64, 0u64);
        if let Some(networks) = &stats.networks {
            for net in networks.values() {
                net_rx += net.rx_bytes;
                net_tx += net.tx_bytes;
            }
        } else if let Some(net) = &stats.network {
            net_rx = net.rx_bytes;
            net_tx = net.tx_bytes;
        }

        let (mut blk_read, mut blk_write) = (0u64, 0u64);
        if let Some(entries) = &stats.blkio_stats.io_service_bytes_recursive {
            for entry in entries {
                match entry.op.to_ascii_lowercase().as_str() {
                    "read" => blk_read += entry.value,
                    "write" => blk_write += entry.value,
                    _ => {}
                }
            }
        }

        let pids = stats.pids_stats.current.unwrap_or(stats.num_procs as u64);

        Self {
            cpu_percent,
            mem_usage,
            mem_limit,
            mem_percent,
            net_rx,
            net_tx,
            blk_read,
            blk_write,
            pids,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ImageDetail {
    pub id: String,
    pub tags: Vec<String>,
    pub size: String,
    pub created: String,
    pub os: String,
    pub arch: String,
    pub cmd: String,
    pub entrypoint: String,
    pub workdir: String,
    pub user: String,
    pub env: Vec<String>,
    pub exposed_ports: Vec<String>,
    pub volumes: Vec<String>,
    pub layers: usize,
}

#[derive(Clone)]
pub struct DockerClient {
    pub(super) inner: Docker,
    pub(super) spec: ConnectionSpec,
    pub(super) ssh_guard: Option<Arc<SshTunnelGuard>>,
}

impl std::fmt::Debug for DockerClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockerClient")
            .field("connection", &self.spec.name)
            .field("host", &self.spec.host)
            .field("ssh_tunnel", &self.ssh_guard.is_some())
            .finish()
    }
}
