use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use super::*;

pub const ENV_DOCKER_HOST: &str = "DOCKER_HOST";
pub const ENV_CONTAINER_HOST: &str = "CONTAINER_HOST";
pub const ENV_DOCKER_CONTEXT: &str = "DOCKER_CONTEXT";
pub const ENV_DOCKER_CONFIG: &str = "DOCKER_CONFIG";
pub const ENV_DOCKER_CERT_PATH: &str = "DOCKER_CERT_PATH";
pub const ENV_DOCKER_TLS_VERIFY: &str = "DOCKER_TLS_VERIFY";
pub const ENV_XDG_RUNTIME_DIR: &str = "XDG_RUNTIME_DIR";
pub const ENV_HOME: &str = "HOME";
pub const ENV_UID: &str = "UID";

pub const DOCKER_DIR: &str = ".docker";
pub const DOCKER_CONFIG_FILE: &str = "config.json";
pub const CONTEXT_ENDPOINT_DOCKER: &str = "docker";
pub const DEFAULT_CONTEXT_NAME: &str = "default";
pub const ENV_CONNECTION_NAME: &str = "env";
pub const PODMAN_ENV_CONNECTION_NAME: &str = "podman-env";
pub const PODMAN_LOCAL_CONNECTION_NAME: &str = "podman-local";

pub const SCHEME_UNIX: &str = "unix://";
pub const SCHEME_NPIPE: &str = "npipe://";
pub const SCHEME_TCP: &str = "tcp://";
pub const SCHEME_HTTP: &str = "http://";
pub const SCHEME_HTTPS: &str = "https://";
pub const SCHEME_SSH: &str = "ssh://";

pub const PODMAN_SOCKET_SUFFIX: &str = "podman/podman.sock";
pub const PODMAN_MACHINE_SOCKET_SUFFIX: &str = "containers/podman/machine/podman.sock";
pub const PODMAN_SYSTEM_SOCKET: &str = "/var/run/podman/podman.sock";
pub const PODMAN_HOMEBREW_SOCKET: &str = "/opt/homebrew/var/run/podman/podman.sock";

pub const CONNECT_TIMEOUT_SECS: u64 = 10;
pub const SSH_TUNNEL_WAIT_SECS: u64 = 5;
pub const SSH_TUNNEL_POLL_MS: u64 = 100;
pub const EMPTY_CA_FILE: &str = "empty-ca.pem";
pub const SSH_SOCKET_PREFIX: &str = "xdeck-ssh-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackendKind {
    #[default]
    Docker,
    Podman,
}

impl BackendKind {
    pub fn cli(self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::Podman => "podman",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Docker => "Docker",
            Self::Podman => "Podman",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionSource {
    Default,
    Env,
    DockerContext,
    PodmanSocket,
}

impl ConnectionSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Env => "env",
            Self::DockerContext => "context",
            Self::PodmanSocket => "podman",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TlsConfig {
    pub ca: Option<PathBuf>,
    pub cert: Option<PathBuf>,
    pub key: Option<PathBuf>,
    pub verify: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionSpec {
    pub name: String,
    pub kind: BackendKind,
    pub host: Option<String>,
    pub context: Option<String>,
    pub tls: Option<TlsConfig>,
    pub source: ConnectionSource,
}

impl Default for ConnectionSpec {
    fn default() -> Self {
        Self {
            name: DEFAULT_CONTEXT_NAME.to_string(),
            kind: BackendKind::Docker,
            host: std::env::var(ENV_DOCKER_HOST)
                .ok()
                .filter(|v| !v.trim().is_empty()),
            context: None,
            tls: None,
            source: if std::env::var(ENV_DOCKER_HOST)
                .ok()
                .is_some_and(|v| !v.trim().is_empty())
            {
                ConnectionSource::Env
            } else {
                ConnectionSource::Default
            },
        }
    }
}

impl ConnectionSpec {
    pub fn display_host(&self) -> String {
        self.host
            .clone()
            .unwrap_or_else(|| "local socket".to_string())
    }

    pub fn description(&self) -> String {
        format!(
            "{} · {} [{}]",
            self.kind.label(),
            self.display_host(),
            self.source.label()
        )
    }

    /// Environment variables passed to CLI child processes (compose, exec shell)
    /// so they target the same daemon as the API client.
    pub fn cli_env(&self) -> Vec<(String, String)> {
        let mut env = Vec::new();
        match self.kind {
            BackendKind::Docker => {
                if let Some(context) = &self.context {
                    env.push((ENV_DOCKER_CONTEXT.to_string(), context.clone()));
                }
                if let Some(host) = &self.host {
                    env.push((ENV_DOCKER_HOST.to_string(), host.clone()));
                }
                if let Some(tls) = &self.tls {
                    let cert_dir = tls
                        .cert
                        .as_ref()
                        .and_then(|p| p.parent())
                        .or_else(|| tls.ca.as_ref().and_then(|p| p.parent()));
                    if let Some(dir) = cert_dir {
                        env.push((ENV_DOCKER_CERT_PATH.to_string(), dir.display().to_string()));
                    }
                    if tls.verify {
                        env.push((ENV_DOCKER_TLS_VERIFY.to_string(), "1".to_string()));
                    }
                }
            }
            BackendKind::Podman => {
                if let Some(host) = &self.host {
                    env.push((ENV_CONTAINER_HOST.to_string(), host.clone()));
                }
            }
        }
        env
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DockerConfigFile {
    #[serde(default, alias = "Contexts")]
    contexts: Vec<DockerContextEntry>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DockerContextEntry {
    #[serde(default, alias = "Name")]
    name: String,
    #[serde(default, alias = "Endpoints")]
    endpoints: HashMap<String, DockerEndpoint>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DockerEndpoint {
    #[serde(default, alias = "Host")]
    host: String,
    #[serde(default, alias = "tlsCA")]
    tls_ca: Option<String>,
    #[serde(default, alias = "tlsCert")]
    tls_cert: Option<String>,
    #[serde(default, alias = "tlsKey")]
    tls_key: Option<String>,
    #[serde(default, alias = "tlsVerify")]
    tls_verify: Option<bool>,
    #[serde(default, alias = "SkipTLSVerify")]
    skip_tls_verify: Option<bool>,
}

/// Discover Docker contexts, environment overrides and local Podman sockets.
/// The first returned spec is the preferred default connection.
pub fn discover_connections() -> Vec<ConnectionSpec> {
    let mut specs = Vec::new();
    let mut seen_names = HashSet::new();
    let mut seen_hosts = HashSet::new();

    let config_dir = docker_config_dir();
    let config_path = config_dir.join(DOCKER_CONFIG_FILE);
    let preferred_context = std::env::var(ENV_DOCKER_CONTEXT)
        .ok()
        .filter(|v| !v.trim().is_empty());

    if let Ok(text) = std::fs::read_to_string(&config_path) {
        for spec in parse_docker_config(&text, &config_dir) {
            if seen_names.insert(spec.name.clone()) {
                if let Some(host) = &spec.host {
                    seen_hosts.insert(host.clone());
                }
                specs.push(spec);
            }
        }
    }

    // Prefer the context explicitly requested by DOCKER_CONTEXT.
    if let Some(preferred) = &preferred_context
        && let Some(pos) = specs.iter().position(|s| s.name == *preferred)
    {
        let chosen = specs.remove(pos);
        specs.insert(0, chosen);
    }

    if let Ok(host) = std::env::var(ENV_CONTAINER_HOST)
        && !host.trim().is_empty()
    {
        let host = host.trim().to_string();
        seen_hosts.insert(host.clone());
        specs.insert(
            0,
            ConnectionSpec {
                name: PODMAN_ENV_CONNECTION_NAME.to_string(),
                kind: BackendKind::Podman,
                host: Some(host),
                context: None,
                tls: None,
                source: ConnectionSource::Env,
            },
        );
    }

    if let Ok(host) = std::env::var(ENV_DOCKER_HOST)
        && !host.trim().is_empty()
    {
        let host = host.trim().to_string();
        let kind = if host.to_lowercase().contains("podman") {
            BackendKind::Podman
        } else {
            BackendKind::Docker
        };
        let tls = env_tls();
        if !preferred_context.as_deref().is_some_and(|name| {
            specs
                .iter()
                .any(|s| s.name == name && s.host.as_deref() == Some(host.as_str()))
        }) {
            specs.insert(
                0,
                ConnectionSpec {
                    name: ENV_CONNECTION_NAME.to_string(),
                    kind,
                    host: Some(host.clone()),
                    context: None,
                    tls,
                    source: ConnectionSource::Env,
                },
            );
        }
        seen_hosts.insert(host);
    }

    // The local Docker daemon is the preferred default; podman sockets are
    // only offered as extra backends, never chosen ahead of it.
    let default = ConnectionSpec::default();
    let default_host = default.host.clone();
    if default_host
        .as_deref()
        .is_none_or(|h| !seen_hosts.contains(h))
    {
        specs.push(default);
    }

    for socket in podman_socket_candidates() {
        let host = format!("{SCHEME_UNIX}{}", socket.display());
        if seen_hosts.contains(&host) {
            continue;
        }
        specs.push(ConnectionSpec {
            name: PODMAN_LOCAL_CONNECTION_NAME.to_string(),
            kind: BackendKind::Podman,
            host: Some(host),
            context: None,
            tls: None,
            source: ConnectionSource::PodmanSocket,
        });
        break;
    }

    specs
}

/// Cheap reachability check before a connection is chosen or restored.
/// TCP/HTTP endpoints are left to the async ping; local socket paths can be
/// verified synchronously so a stale context never becomes the active backend.
pub fn connection_is_available(spec: &ConnectionSpec) -> bool {
    let Some(host) = spec.host.as_deref() else {
        return true;
    };
    let Some(path) = host.strip_prefix(SCHEME_UNIX) else {
        return true;
    };
    Path::new(path).exists()
}

/// Parse `~/.docker/config.json` contexts into connection specs.
pub fn parse_docker_config(text: &str, config_dir: &Path) -> Vec<ConnectionSpec> {
    let Ok(cfg) = serde_json::from_str::<DockerConfigFile>(text) else {
        return Vec::new();
    };
    cfg.contexts
        .into_iter()
        .filter_map(|entry| {
            let endpoint = entry.endpoints.get(CONTEXT_ENDPOINT_DOCKER)?;
            let host = endpoint.host.trim().to_string();
            if host.is_empty() || entry.name == DEFAULT_CONTEXT_NAME {
                return None;
            }
            let tls = context_tls(endpoint, config_dir);
            let kind = if entry.name.to_lowercase().contains("podman")
                || host.to_lowercase().contains("podman")
            {
                BackendKind::Podman
            } else {
                BackendKind::Docker
            };
            Some(ConnectionSpec {
                name: entry.name,
                kind,
                host: Some(host),
                context: None,
                tls,
                source: ConnectionSource::DockerContext,
            })
        })
        .collect()
}

pub fn find_connection(specs: &[ConnectionSpec], name: &str) -> Option<ConnectionSpec> {
    specs.iter().find(|s| s.name == name).cloned()
}

fn context_tls(endpoint: &DockerEndpoint, config_dir: &Path) -> Option<TlsConfig> {
    let verify = endpoint.tls_verify.unwrap_or(false)
        || endpoint.skip_tls_verify == Some(false)
        || endpoint.tls_ca.is_some();
    if !verify {
        return None;
    }
    let resolve = |raw: &Option<String>| {
        raw.as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| resolve_cert_path(s, config_dir))
    };
    Some(TlsConfig {
        ca: resolve(&endpoint.tls_ca),
        cert: resolve(&endpoint.tls_cert),
        key: resolve(&endpoint.tls_key),
        verify: true,
    })
}

fn env_tls() -> Option<TlsConfig> {
    let verify = std::env::var(ENV_DOCKER_TLS_VERIFY)
        .ok()
        .is_some_and(|v| v == "1");
    let cert_path = std::env::var(ENV_DOCKER_CERT_PATH).ok();
    if !verify && cert_path.is_none() {
        return None;
    }
    let dir = cert_path
        .map(PathBuf::from)
        .unwrap_or_else(docker_config_dir);
    Some(TlsConfig {
        ca: Some(dir.join("ca.pem")),
        cert: Some(dir.join("cert.pem")),
        key: Some(dir.join("key.pem")),
        verify,
    })
}

fn resolve_cert_path(raw: &str, config_dir: &Path) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        config_dir.join(path)
    }
}

pub fn docker_config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var(ENV_DOCKER_CONFIG)
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    std::env::var_os(ENV_HOME)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(DOCKER_DIR)
}

fn podman_socket_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var(ENV_XDG_RUNTIME_DIR)
        && !dir.trim().is_empty()
    {
        candidates.push(PathBuf::from(dir).join(PODMAN_SOCKET_SUFFIX));
    }
    if let Ok(home) = std::env::var(ENV_HOME)
        && !home.trim().is_empty()
    {
        candidates.push(
            PathBuf::from(home)
                .join(".local/share")
                .join(PODMAN_MACHINE_SOCKET_SUFFIX),
        );
    }
    if let Ok(uid) = std::env::var(ENV_UID)
        && !uid.trim().is_empty()
    {
        candidates.push(PathBuf::from(format!("/run/user/{uid}")).join(PODMAN_SOCKET_SUFFIX));
    }
    candidates.push(PathBuf::from(PODMAN_SYSTEM_SOCKET));
    candidates.push(PathBuf::from(PODMAN_HOMEBREW_SOCKET));
    candidates.retain(|p| p.exists());
    candidates
}

/// Owns an SSH port-forwarding child process; killing it releases the local socket.
pub(crate) struct SshTunnelGuard {
    child: tokio::process::Child,
    socket_path: PathBuf,
}

impl Drop for SshTunnelGuard {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

impl DockerClient {
    pub async fn connect_to(spec: &ConnectionSpec) -> Result<Self> {
        if spec
            .host
            .as_deref()
            .is_some_and(|h| h.starts_with(SCHEME_SSH))
        {
            let host = spec.host.as_deref().unwrap_or_default();
            let (child, local_socket) = spawn_ssh_tunnel(host).await?;
            let addr = format!("{SCHEME_UNIX}{}", local_socket.display());
            let inner =
                Docker::connect_with_socket(&addr, CONNECT_TIMEOUT_SECS, API_DEFAULT_VERSION)?;
            return Ok(Self {
                inner,
                spec: spec.clone(),
                ssh_guard: Some(Arc::new(SshTunnelGuard {
                    child,
                    socket_path: local_socket,
                })),
            });
        }
        Self::connect_to_sync(spec)
    }

    /// Connect without spawning an SSH tunnel; used during synchronous startup.
    pub fn connect_to_sync(spec: &ConnectionSpec) -> Result<Self> {
        let inner = match spec.host.as_deref() {
            None => Docker::connect_with_local_defaults()?,
            Some(host) if host.starts_with(SCHEME_SSH) => {
                anyhow::bail!("SSH context requires async connect_to: {host}");
            }
            Some(host) if host.starts_with(SCHEME_UNIX) || host.starts_with(SCHEME_NPIPE) => {
                Docker::connect_with_socket(host, CONNECT_TIMEOUT_SECS, API_DEFAULT_VERSION)?
            }
            Some(host)
                if host.starts_with(SCHEME_TCP)
                    || host.starts_with(SCHEME_HTTP)
                    || host.starts_with(SCHEME_HTTPS) =>
            {
                if let Some(tls) = spec.tls.as_ref()
                    && tls.verify
                {
                    let (key, cert, ca) = tls_paths(tls)?;
                    Docker::connect_with_ssl(
                        host,
                        &key,
                        &cert,
                        &ca,
                        CONNECT_TIMEOUT_SECS,
                        API_DEFAULT_VERSION,
                    )?
                } else if host.starts_with(SCHEME_HTTPS) {
                    Docker::connect_with_ssl_defaults()?
                } else {
                    Docker::connect_with_http(host, CONNECT_TIMEOUT_SECS, API_DEFAULT_VERSION)?
                }
            }
            Some(host) => {
                anyhow::bail!("unsupported Docker host scheme: {host}");
            }
        };
        Ok(Self {
            inner,
            spec: spec.clone(),
            ssh_guard: None,
        })
    }

    pub fn spec(&self) -> &ConnectionSpec {
        &self.spec
    }
}

fn tls_paths(tls: &TlsConfig) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let empty_ca = std::env::temp_dir().join(EMPTY_CA_FILE);
    if !empty_ca.exists() {
        std::fs::write(&empty_ca, b"")?;
    }
    let ca = tls.ca.clone().unwrap_or(empty_ca);
    let cert = tls
        .cert
        .clone()
        .unwrap_or_else(|| std::env::temp_dir().join(format!("{EMPTY_CA_FILE}.missing-cert")));
    let key = tls
        .key
        .clone()
        .unwrap_or_else(|| std::env::temp_dir().join(format!("{EMPTY_CA_FILE}.missing-key")));
    Ok((key, cert, ca))
}

async fn spawn_ssh_tunnel(host: &str) -> Result<(tokio::process::Child, PathBuf)> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let local_socket = std::env::temp_dir().join(format!("{SSH_SOCKET_PREFIX}{unique}.sock"));
    if local_socket.exists() {
        std::fs::remove_file(&local_socket)?;
    }

    let url = host.trim_start_matches(SCHEME_SSH);
    let (authority, remote_path) = url.split_once('/').unwrap_or((url, "/var/run/docker.sock"));
    let remote_path = if remote_path.is_empty() {
        "/var/run/docker.sock"
    } else {
        remote_path
    };
    let (host_part, port) = match authority.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !h.ends_with(']') => (h, Some(p)),
        _ => (authority, None),
    };
    let mut cmd = tokio::process::Command::new("ssh");
    cmd.arg("-N")
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("ServerAliveInterval=30");
    if let Some(port) = port {
        cmd.arg("-p").arg(port);
    }
    cmd.arg("-L")
        .arg(format!("{}:{remote_path}", local_socket.display()))
        .arg(host_part)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| anyhow::anyhow!("SSH Docker context requires the `ssh` CLI ({e})"))?;

    let attempts = SSH_TUNNEL_WAIT_SECS * 1000 / SSH_TUNNEL_POLL_MS;
    for _ in 0..attempts {
        if local_socket.exists() {
            return Ok((child, local_socket));
        }
        if let Ok(Some(status)) = child.try_wait() {
            anyhow::bail!("SSH Docker tunnel exited with status {status}");
        }
        tokio::time::sleep(Duration::from_millis(SSH_TUNNEL_POLL_MS)).await;
    }
    let _ = child.start_kill();
    let _ = std::fs::remove_file(&local_socket);
    anyhow::bail!("SSH Docker tunnel did not become ready within {SSH_TUNNEL_WAIT_SECS}s");
}
