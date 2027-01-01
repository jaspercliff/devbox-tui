use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};

use std::time::Duration;

use super::*;

pub const LABEL_COMPOSE_PROJECT: &str = "com.docker.compose.project";
pub const LABEL_COMPOSE_SERVICE: &str = "com.docker.compose.service";
pub const LABEL_COMPOSE_WORKING_DIR: &str = "com.docker.compose.project.working_dir";
pub const LABEL_COMPOSE_CONFIG_FILES: &str = "com.docker.compose.project.config_files";

pub const COMPOSE_SUBCOMMAND: &str = "compose";
pub const COMPOSE_OPT_PROJECT: &str = "-p";
pub const COMPOSE_OPT_PROJECT_DIR: &str = "--project-directory";
pub const COMPOSE_OPT_DETACHED: &str = "-d";
pub const COMPOSE_OPT_NO_COLOR: &str = "--no-color";
pub const COMPOSE_OPT_FOLLOW: &str = "-f";
pub const COMPOSE_OPT_TAIL: &str = "--tail";
pub const COMPOSE_TAIL_LINES: &str = "200";
pub const COMPOSE_ACTION_UP: &str = "up";
pub const COMPOSE_ACTION_DOWN: &str = "down";
pub const COMPOSE_ACTION_RESTART: &str = "restart";
pub const COMPOSE_ACTION_LOGS: &str = "logs";
pub const COMPOSE_CONFIG_SEPARATOR: char = ',';
pub const COMPOSE_CONFIG_SEPARATOR_ALT: char = ';';
pub const STANDALONE_GROUP: &str = "Standalone";
pub const CONTAINER_STATE_RUNNING: &str = "running";

use crate::modules::docker::ContainerTreeRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeAction {
    Up,
    Down,
    Restart,
    Logs,
}

impl ComposeAction {
    pub fn subcommand(self) -> &'static str {
        match self {
            Self::Up => COMPOSE_ACTION_UP,
            Self::Down => COMPOSE_ACTION_DOWN,
            Self::Restart => COMPOSE_ACTION_RESTART,
            Self::Logs => COMPOSE_ACTION_LOGS,
        }
    }

    pub fn gerund(self) -> &'static str {
        match self {
            Self::Up => "Starting",
            Self::Down => "Stopping",
            Self::Restart => "Restarting",
            Self::Logs => "Streaming logs for",
        }
    }
}

/// Group containers by `com.docker.compose.project` and recover the working
/// directory / config files from the compose labels.
pub fn discover_compose_projects(containers: &[ContainerItem]) -> Vec<ComposeProject> {
    let mut groups: HashMap<&str, Vec<&ContainerItem>> = HashMap::new();
    for c in containers {
        if let Some(name) = c.compose_project.as_deref()
            && !name.trim().is_empty()
        {
            groups.entry(name).or_default().push(c);
        }
    }

    let mut projects: Vec<ComposeProject> = groups
        .into_iter()
        .map(|(name, mut items)| {
            items.sort_by(|a, b| a.name.cmp(&b.name));
            let working_dir = items
                .iter()
                .filter_map(|c| c.compose_working_dir.as_ref())
                .find(|p| p.is_dir())
                .or_else(|| items.iter().find_map(|c| c.compose_working_dir.as_ref()))
                .cloned();
            let mut config_files = Vec::new();
            let mut services = Vec::new();
            for c in &items {
                if let Some(svc) = c.compose_service.as_deref()
                    && !svc.is_empty()
                    && !services.contains(&svc.to_string())
                {
                    services.push(svc.to_string());
                }
                if let Some(files) = c.compose_config_files.as_deref() {
                    config_files.extend(split_config_files(files));
                }
            }
            services.sort();
            config_files.sort();
            config_files.dedup();
            ComposeProject {
                name: name.to_string(),
                working_dir,
                config_files,
                containers: items.into_iter().cloned().collect(),
                services,
            }
        })
        .collect();
    projects.sort_by(|a, b| a.name.cmp(&b.name));
    projects
}

/// Build the collapsible directory tree for the container list.
/// `known_projects` keeps directory rows alive after their containers disappear.
pub fn build_container_tree(
    containers: &[&ContainerItem],
    collapsed: &HashSet<String>,
    known_projects: &HashSet<String>,
) -> Vec<ContainerTreeRow> {
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (index, container) in containers.iter().enumerate() {
        let name = container
            .compose_project
            .as_deref()
            .filter(|project| !project.is_empty())
            .unwrap_or(STANDALONE_GROUP);
        groups.entry(name.to_string()).or_default().push(index);
    }

    let mut names: Vec<String> = groups.keys().cloned().collect();
    names.extend(known_projects.iter().cloned());
    names.sort();
    names.dedup();
    if let Some(pos) = names.iter().position(|name| name == STANDALONE_GROUP) {
        let standalone = names.remove(pos);
        names.push(standalone);
    }

    let mut rows = Vec::new();
    for name in names {
        let indices = groups.get(&name).cloned().unwrap_or_default();
        let running = indices
            .iter()
            .filter(|index| {
                containers[**index]
                    .state
                    .eq_ignore_ascii_case(CONTAINER_STATE_RUNNING)
            })
            .count();
        let is_collapsed = collapsed.contains(&name);
        rows.push(ContainerTreeRow::Group {
            name: name.clone(),
            running,
            total: indices.len(),
            collapsed: is_collapsed,
        });
        if !is_collapsed {
            rows.extend(indices.into_iter().map(ContainerTreeRow::Container));
        }
    }
    rows
}

pub fn compose_args_for(
    kind: BackendKind,
    project: &ComposeProject,
    action: ComposeAction,
) -> Vec<String> {
    let mut args = vec![
        kind.cli().to_string(),
        COMPOSE_SUBCOMMAND.to_string(),
        COMPOSE_OPT_PROJECT.to_string(),
        project.name.clone(),
    ];
    if let Some(dir) = &project.working_dir {
        args.push(COMPOSE_OPT_PROJECT_DIR.to_string());
        args.push(dir.display().to_string());
    }
    args.push(action.subcommand().to_string());
    match action {
        ComposeAction::Up => args.push(COMPOSE_OPT_DETACHED.to_string()),
        ComposeAction::Logs => {
            args.push(COMPOSE_OPT_FOLLOW.to_string());
            args.push(COMPOSE_OPT_TAIL.to_string());
            args.push(COMPOSE_TAIL_LINES.to_string());
            args.push(COMPOSE_OPT_NO_COLOR.to_string());
        }
        ComposeAction::Down | ComposeAction::Restart => {}
    }
    args
}

impl DockerClient {
    pub fn compose_args(&self, project: &ComposeProject, action: ComposeAction) -> Vec<String> {
        compose_args_for(self.spec.kind, project, action)
    }

    fn compose_command(
        &self,
        project: &ComposeProject,
        action: ComposeAction,
    ) -> Result<tokio::process::Command> {
        if let Some(dir) = &project.working_dir
            && !dir.is_dir()
        {
            anyhow::bail!("compose working directory not found: {}", dir.display());
        }
        let args = self.compose_args(project, action);
        let mut cmd = tokio::process::Command::new(&args[0]);
        cmd.args(&args[1..])
            .kill_on_drop(true)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in self.spec.cli_env() {
            cmd.env(key, value);
        }
        Ok(cmd)
    }

    pub async fn run_compose(
        &self,
        project: &ComposeProject,
        action: ComposeAction,
    ) -> Result<String> {
        let output = self.compose_command(project, action)?.output().await?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !output.status.success() {
            let detail = if stderr.is_empty() { stdout } else { stderr };
            anyhow::bail!(
                "`{}` failed ({}): {}",
                action.subcommand(),
                output.status,
                if detail.is_empty() {
                    "no output".to_string()
                } else {
                    detail
                }
            );
        }
        Ok(if stdout.is_empty() { stderr } else { stdout })
    }

    pub async fn stream_compose_logs(
        &self,
        project: &ComposeProject,
        tx: mpsc::UnboundedSender<Action>,
        cancel: CancellationToken,
    ) {
        let mut cmd = match self.compose_command(project, ComposeAction::Logs) {
            Ok(cmd) => cmd,
            Err(e) => {
                let _ = tx.send(Action::Docker(DockerAction::ComposeLogEnded {
                    project: project.name.clone(),
                    error: Some(e.to_string()),
                }));
                return;
            }
        };
        cmd.stderr(Stdio::null());
        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => {
                let _ = tx.send(Action::Docker(DockerAction::ComposeLogEnded {
                    project: project.name.clone(),
                    error: Some(format!("failed to start `compose logs`: {e}")),
                }));
                return;
            }
        };
        let Some(stdout) = child.stdout.take() else {
            return;
        };
        let mut lines = BufReader::new(stdout).lines();
        let name = project.name.clone();
        let mut batch: Vec<String> = Vec::with_capacity(LOG_BATCH_MAX_LINES);
        let flush = |batch: &mut Vec<String>| {
            if batch.is_empty() {
                return;
            }
            let _ = tx.send(Action::Docker(DockerAction::ComposeLogLines {
                project: name.clone(),
                lines: std::mem::take(batch),
            }));
        };
        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    flush(&mut batch);
                    let _ = child.kill().await;
                    break;
                }
                _ = tokio::time::sleep(Duration::from_millis(LOG_BATCH_FLUSH_MS)), if !batch.is_empty() => {
                    flush(&mut batch);
                }
                line = lines.next_line() => {
                    match line {
                        Ok(Some(line)) => {
                            batch.push(line);
                            if batch.len() >= LOG_BATCH_MAX_LINES {
                                flush(&mut batch);
                            }
                        }
                        Ok(None) => {
                            flush(&mut batch);
                            break;
                        }
                        Err(e) => {
                            flush(&mut batch);
                            let _ = tx.send(Action::Docker(DockerAction::ComposeLogEnded {
                                project: name.clone(),
                                error: Some(e.to_string()),
                            }));
                            break;
                        }
                    }
                }
            }
        }
        let _ = child.wait().await;
    }
}

pub fn split_config_files(raw: &str) -> Vec<PathBuf> {
    raw.split([COMPOSE_CONFIG_SEPARATOR, COMPOSE_CONFIG_SEPARATOR_ALT])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}
