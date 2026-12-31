use std::path::PathBuf;

use tokio::process::Command;

use super::constants::*;
use super::state::{HOME_TILDE, ManualHost, ManualHostStore, SshHost, SshHostSource, SshOutput};

/// Return the user's `~/.ssh/config` path when `HOME` is available.
pub fn ssh_config_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(SSH_CONFIG_DIR)
            .join(SSH_CONFIG_FILE)
    })
}

/// Validate an SSH host alias or `user@host` target.
///
/// Only safe literal characters are allowed so the value can never be
/// interpreted as an ssh option or shell fragment.
pub fn is_valid_alias(raw: &str) -> bool {
    let alias = raw.trim();
    if alias.is_empty() || alias.len() > MAX_ALIAS_LEN || alias.starts_with('-') {
        return false;
    }
    let parts: Vec<&str> = alias.split(ALIAS_SEPARATOR).collect();
    if parts.len() > 2 || parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    alias
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@'))
}

pub fn is_valid_remote_host(raw: &str) -> bool {
    let host = raw.trim();
    !host.is_empty()
        && host.len() <= MAX_REMOTE_HOST_LEN
        && !host.contains(char::is_whitespace)
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

pub fn parse_port(raw: &str) -> Option<u16> {
    let port = raw.trim().parse::<u16>().ok()?;
    (MIN_PORT..=MAX_PORT).contains(&port).then_some(port)
}

/// Validate a host alias / `user@host` target and return the trimmed value.
pub fn validate_alias(raw: &str) -> Result<String, String> {
    let alias = raw.trim();
    if !is_valid_alias(alias) {
        return Err(format!("{MSG_INVALID_ALIAS}: {alias}"));
    }
    Ok(alias.to_string())
}

pub fn validate_command(raw: &str) -> Result<String, String> {
    let command = raw.trim();
    if command.is_empty() || command.len() > MAX_COMMAND_LEN || command.contains(['\0', '\r', '\n'])
    {
        return Err(MSG_INVALID_COMMAND.to_string());
    }
    Ok(command.to_string())
}

/// Validate an optional SSH username (letters, digits, `.`, `_`, `-`).
pub fn validate_username(raw: &str) -> Result<Option<String>, String> {
    let user = raw.trim();
    if user.is_empty() {
        return Ok(None);
    }
    let valid = user.len() <= MAX_USERNAME_LEN
        && !user.starts_with('-')
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !valid {
        return Err(MSG_INVALID_USER.to_string());
    }
    Ok(Some(user.to_string()))
}

/// Validate an optional identity file path (passed as its own argv token).
pub fn validate_identity_file(raw: &str) -> Result<Option<String>, String> {
    let path = raw.trim();
    if path.is_empty() {
        return Ok(None);
    }
    let valid =
        path.len() <= PATH_MAX_LEN && !path.starts_with('-') && !path.chars().any(char::is_control);
    if !valid {
        return Err(MSG_INVALID_IDENTITY.to_string());
    }
    Ok(Some(path.to_string()))
}

pub fn validate_remote_host(raw: &str) -> Result<String, String> {
    let host = raw.trim();
    if !is_valid_remote_host(host) {
        return Err(format!("{MSG_INVALID_REMOTE_HOST}: {host}"));
    }
    Ok(host.to_string())
}

/// Normalize a persisted manual host, dropping entries that fail validation.
pub fn normalize_manual_host(entry: &ManualHost) -> Option<ManualHost> {
    let alias = validate_alias(&entry.alias).ok()?;
    let hostname = validate_remote_host(&entry.hostname).ok()?;
    let user = validate_username(entry.user.as_deref().unwrap_or_default()).ok()?;
    let identity_file =
        validate_identity_file(entry.identity_file.as_deref().unwrap_or_default()).ok()?;
    let port = entry
        .port
        .filter(|port| (MIN_PORT..=MAX_PORT).contains(port));
    Some(ManualHost {
        alias,
        hostname,
        user,
        port,
        identity_file,
    })
}

/// Expand a leading `~` or `~/` in an identity file path for the `ssh -i` flag.
pub fn expand_identity_path(path: &str) -> String {
    let home = std::env::var(HOME_ENV).unwrap_or_default();
    if home.is_empty() {
        return path.to_string();
    }
    if path == HOME_TILDE {
        return home;
    }
    match path.strip_prefix(&format!("{HOME_TILDE}{PATH_SEPARATOR}")) {
        Some(rest) => format!("{home}{PATH_SEPARATOR}{rest}"),
        None => path.to_string(),
    }
}

/// Destination arguments (options + host) for a manual host, so connections
/// work without an `~/.ssh/config` entry.
pub fn build_manual_spec(host: &ManualHost) -> (Vec<String>, String) {
    let mut options = Vec::new();
    if let Some(port) = host.port {
        options.push(SSH_FLAG_PORT.to_string());
        options.push(port.to_string());
    }
    if let Some(user) = &host.user {
        options.push(SSH_FLAG_LOGIN.to_string());
        options.push(user.clone());
    }
    if let Some(identity) = &host.identity_file {
        options.push(SSH_FLAG_IDENTITY.to_string());
        options.push(expand_identity_path(identity));
    }
    (options, host.hostname.clone())
}

/// `~/.xdeck/ssh_hosts.json` holding connections added in the UI.
pub fn manual_hosts_path() -> Option<PathBuf> {
    crate::storage::state_dir().map(|dir| dir.join(MANUAL_HOSTS_FILE))
}

pub fn load_manual_hosts_from(path: &std::path::Path) -> Vec<ManualHost> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(store) = serde_json::from_str::<ManualHostStore>(&text) else {
        return Vec::new();
    };
    let mut hosts: Vec<ManualHost> = Vec::new();
    for entry in store.hosts {
        let Some(host) = normalize_manual_host(&entry) else {
            continue;
        };
        if hosts.iter().any(|existing| existing.alias == host.alias) {
            continue;
        }
        hosts.push(host);
        if hosts.len() >= MAX_HOSTS {
            break;
        }
    }
    hosts
}

pub fn load_manual_hosts() -> Vec<ManualHost> {
    manual_hosts_path()
        .map(|path| load_manual_hosts_from(&path))
        .unwrap_or_default()
}

pub fn save_manual_hosts_to(path: &std::path::Path, hosts: &[ManualHost]) -> Result<(), String> {
    let store = ManualHostStore {
        hosts: hosts.to_vec(),
    };
    let text = serde_json::to_string_pretty(&store)
        .map_err(|err| format!("{MSG_HOST_SAVE_FAILED}{err}"))?;
    crate::storage::write_atomic(path, text.as_bytes())
        .map_err(|err| format!("{MSG_HOST_SAVE_FAILED}{err}"))
}

pub fn save_manual_hosts(hosts: &[ManualHost]) -> Result<(), String> {
    let path = manual_hosts_path()
        .ok_or_else(|| format!("{MSG_HOST_SAVE_FAILED}{MSG_STATE_DIR_UNAVAILABLE}"))?;
    save_manual_hosts_to(&path, hosts)
}

fn ssh_config_has_alias(alias: &str) -> bool {
    ssh_config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse_ssh_config(&text))
        .is_some_and(|hosts| hosts.iter().any(|host| host.alias == alias))
}

/// Resolve how `ssh` should address `alias`: `~/.ssh/config` entries keep
/// using the alias, manually added connections expand to explicit flags.
fn connection_spec(alias: &str) -> (Vec<String>, String) {
    if ssh_config_has_alias(alias) {
        return (Vec::new(), alias.to_string());
    }
    match load_manual_hosts()
        .into_iter()
        .find(|host| host.alias == alias)
    {
        Some(host) => build_manual_spec(&host),
        None => (Vec::new(), alias.to_string()),
    }
}

fn build_interactive_with(options: &[String], destination: &str) -> Vec<String> {
    let mut args = vec![SSH_FLAG_FORCE_TTY.to_string()];
    args.extend_from_slice(options);
    args.push(destination.to_string());
    args
}

fn build_command_with(options: &[String], destination: &str, command: &str) -> Vec<String> {
    let mut args = vec![
        SSH_FLAG_STDIN_NULL.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_BATCH_MODE.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_CONNECT_TIMEOUT.to_string(),
    ];
    args.extend_from_slice(options);
    args.push(destination.to_string());
    args.push(command.to_string());
    args
}

fn build_forward_with(
    options: &[String],
    destination: &str,
    local_port: u16,
    remote_host: &str,
    remote_port: u16,
) -> Vec<String> {
    let mut args = vec![
        SSH_FLAG_NO_REMOTE_COMMAND.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_EXIT_ON_FORWARD_FAILURE.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_CONNECT_TIMEOUT.to_string(),
        SSH_FLAG_LOCAL_FORWARD.to_string(),
        format!("{LOCAL_FORWARD_BIND}:{local_port}:{remote_host}:{remote_port}"),
    ];
    args.extend_from_slice(options);
    args.push(destination.to_string());
    args
}

pub fn runtime_interactive_args(alias: &str) -> Vec<String> {
    let (options, destination) = connection_spec(alias);
    if options.is_empty() && destination == alias {
        return build_interactive_args(alias);
    }
    build_interactive_with(&options, &destination)
}

pub fn runtime_command_args(alias: &str, command: &str) -> Vec<String> {
    let (options, destination) = connection_spec(alias);
    if options.is_empty() && destination == alias {
        return build_command_args(alias, command);
    }
    build_command_with(&options, &destination, command)
}

pub fn runtime_transfer_args(alias: &str, remote_cmd: &str) -> Vec<String> {
    let (options, destination) = connection_spec(alias);
    let mut args = vec![
        SSH_FLAG_NO_TTY.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_BATCH_MODE.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_CONNECT_TIMEOUT.to_string(),
    ];
    args.extend(options);
    args.push(destination);
    args.push(remote_cmd.to_string());
    args
}

pub fn runtime_forward_args(
    alias: &str,
    local_port: u16,
    remote_host: &str,
    remote_port: u16,
) -> Vec<String> {
    let (options, destination) = connection_spec(alias);
    if options.is_empty() && destination == alias {
        return build_forward_args(alias, local_port, remote_host, remote_port);
    }
    build_forward_with(&options, &destination, local_port, remote_host, remote_port)
}

pub fn build_interactive_args(alias: &str) -> Vec<String> {
    vec![SSH_FLAG_FORCE_TTY.to_string(), alias.to_string()]
}

pub fn build_command_args(alias: &str, command: &str) -> Vec<String> {
    vec![
        SSH_FLAG_STDIN_NULL.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_BATCH_MODE.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_CONNECT_TIMEOUT.to_string(),
        alias.to_string(),
        command.to_string(),
    ]
}

pub fn build_forward_args(
    alias: &str,
    local_port: u16,
    remote_host: &str,
    remote_port: u16,
) -> Vec<String> {
    vec![
        SSH_FLAG_NO_REMOTE_COMMAND.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_EXIT_ON_FORWARD_FAILURE.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_CONNECT_TIMEOUT.to_string(),
        SSH_FLAG_LOCAL_FORWARD.to_string(),
        format!("{LOCAL_FORWARD_BIND}:{local_port}:{remote_host}:{remote_port}"),
        alias.to_string(),
    ]
}

/// Parse the concrete `Host` blocks of an OpenSSH client config.
///
/// Wildcard patterns, `Match` blocks and `Include` directives are ignored;
/// authentication actually happens through the system `ssh` binary, which
/// evaluates the full config including dynamic conditions. Git hosting entries
/// (dedicated `git` user) are skipped because they are not interactive hosts.
pub fn parse_ssh_config(text: &str) -> Vec<SshHost> {
    let mut hosts: Vec<SshHost> = Vec::new();
    let mut current: Vec<SshHost> = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(CONFIG_COMMENT_PREFIX) {
            continue;
        }
        let Some((keyword, value)) = split_keyword(line) else {
            continue;
        };
        match keyword.as_str() {
            CONFIG_KEY_HOST => {
                flush_block(&mut current, &mut hosts);
                for alias in value.split_whitespace() {
                    if is_concrete_alias(alias)
                        && let Ok(alias) = validate_alias(alias)
                    {
                        current.push(SshHost {
                            alias: alias.clone(),
                            hostname: alias,
                            user: None,
                            port: None,
                            identity_file: None,
                            proxy_jump: None,
                            source: SshHostSource::SshConfig,
                        });
                    }
                }
            }
            CONFIG_KEY_MATCH => flush_block(&mut current, &mut hosts),
            CONFIG_KEY_HOSTNAME => {
                if let Some(first) = value.split_whitespace().next() {
                    for host in &mut current {
                        host.hostname = first.to_string();
                    }
                }
            }
            CONFIG_KEY_USER => {
                if let Some(first) = value.split_whitespace().next() {
                    for host in &mut current {
                        host.user = Some(first.to_string());
                    }
                }
            }
            CONFIG_KEY_PORT => {
                if let Some(port) = value.split_whitespace().find_map(parse_port) {
                    for host in &mut current {
                        host.port = Some(port);
                    }
                }
            }
            CONFIG_KEY_IDENTITY_FILE => {
                if let Some(first) = value.split_whitespace().next() {
                    for host in &mut current {
                        host.identity_file = Some(first.to_string());
                    }
                }
            }
            CONFIG_KEY_PROXY_JUMP => {
                if let Some(first) = value.split_whitespace().next() {
                    for host in &mut current {
                        host.proxy_jump = Some(first.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    flush_block(&mut current, &mut hosts);
    hosts
}

fn is_interactive_host(user: Option<&str>) -> bool {
    user != Some(GIT_SSH_USER)
}

fn flush_block(current: &mut Vec<SshHost>, hosts: &mut Vec<SshHost>) {
    for host in current.drain(..) {
        if !is_interactive_host(host.user.as_deref()) {
            continue;
        }
        if !hosts.iter().any(|h| h.alias == host.alias) {
            hosts.push(host);
        }
    }
}

fn is_concrete_alias(alias: &str) -> bool {
    !alias
        .chars()
        .any(|c| CONFIG_WILDCARD_CHARS.contains(&c) || c == '!' || c == '>')
}

fn split_keyword(line: &str) -> Option<(String, &str)> {
    let line = if line.len() > MAX_CONFIG_LINE_LEN {
        &line[..MAX_CONFIG_LINE_LEN]
    } else {
        line
    };
    let pos = line.find(|c: char| c.is_whitespace() || c == CONFIG_ASSIGNMENT_SEPARATOR)?;
    let keyword = line[..pos].to_ascii_lowercase();
    let value = line[pos..]
        .trim_start_matches(|c: char| c.is_whitespace() || c == CONFIG_ASSIGNMENT_SEPARATOR)
        .trim();
    if keyword.is_empty() || value.is_empty() {
        None
    } else {
        Some((keyword, value))
    }
}

/// Collect hosts from `~/.ssh/config`, UI-added manual connections and
/// `config.json` `ssh_hosts`.
pub fn load_hosts() -> Vec<SshHost> {
    let mut hosts = ssh_config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse_ssh_config(&text))
        .unwrap_or_default();

    for manual in load_manual_hosts() {
        if hosts.len() >= MAX_HOSTS {
            break;
        }
        if hosts.iter().any(|h| h.alias == manual.alias) {
            continue;
        }
        hosts.push(manual.to_ssh_host());
    }

    for alias in &crate::config::get().ssh_hosts {
        if !is_valid_alias(alias) || hosts.len() >= MAX_HOSTS {
            continue;
        }
        let alias = alias.trim().to_string();
        if hosts.iter().any(|h| h.alias == alias) {
            continue;
        }
        let (user, hostname) = match alias.split_once(ALIAS_SEPARATOR) {
            Some((u, h)) => (Some(u.to_string()), h.to_string()),
            None => (None, alias.clone()),
        };
        if !is_interactive_host(user.as_deref()) {
            continue;
        }
        hosts.push(SshHost {
            alias,
            hostname,
            user,
            port: None,
            identity_file: None,
            proxy_jump: None,
            source: SshHostSource::UserConfig,
        });
    }
    hosts.truncate(MAX_HOSTS);
    hosts
}

/// Run a single non-interactive command on `alias` and capture its output.
pub async fn run_remote_command(alias: &str, command: &str) -> Result<SshOutput, String> {
    let output = Command::new(SSH_BIN)
        .args(runtime_command_args(alias, command))
        .output()
        .await
        .map_err(|e| format!("{MSG_SSH_NOT_FOUND}: {e}"))?;

    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    if text.len() > MAX_OUTPUT_CHARS {
        text.truncate(MAX_OUTPUT_CHARS);
        text.push('\n');
        text.push_str(MSG_OUTPUT_TRUNCATED);
    }
    Ok(SshOutput {
        alias: alias.to_string(),
        command: command.to_string(),
        text,
        exit_code: output.status.code(),
        is_error: !output.status.success(),
    })
}
