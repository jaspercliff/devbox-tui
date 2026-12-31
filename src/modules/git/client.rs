use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tokio::process::Command;

use crate::cli_trace;

use super::{
    blame::{BlameLine, parse_blame_porcelain},
    compare::{ConflictChoice, ConflictSides, resolve_all_conflict_hunks},
    constants::*,
    editor::{message_editor_command, sequence_editor_command},
    graph::{GraphRow, parse_graph_log},
    hunk::{DiffFile, parse_diff_files},
    rebase::{RebaseTodoItem, encode_editor_queue, parse_todo_log, render_todo_script},
    worktree::{WorktreeItem, apply_merged_branches, parse_worktree_list},
};

static REPO_DIR: OnceLock<Mutex<PathBuf>> = OnceLock::new();
/// Working directory captured when the process starts; independent of the
/// Git module's session restoration and runtime repository switching.
static STARTUP_DIR: OnceLock<PathBuf> = OnceLock::new();

fn repo_dir_lock() -> &'static Mutex<PathBuf> {
    REPO_DIR
        .get_or_init(|| Mutex::new(std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))))
}

pub fn repo_dir() -> PathBuf {
    repo_dir_lock()
        .lock()
        .map(|d| d.clone())
        .unwrap_or_else(|_| {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from(DEFAULT_WORK_DIR))
        })
}

pub fn set_repo_dir(path: PathBuf) {
    if let Ok(mut guard) = repo_dir_lock().lock() {
        *guard = path;
    }
}

/// Validate that `path` is inside a Git worktree and make it the active repo.
pub async fn switch_repo(path: &str) -> Result<String, String> {
    let candidate = PathBuf::from(path);
    if !candidate.exists() {
        return Err(format!("{ERR_REPO_NOT_FOUND}{path}"));
    }
    let top = run_git_in(&candidate, CMD_TOPLEVEL).await?;
    let top = PathBuf::from(top.trim());
    set_repo_dir(top.clone());
    Ok(format!("{MSG_SWITCHED_REPO}{}", top.display()))
}

pub fn is_git_repo(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    let output = std::process::Command::new(GIT_BIN)
        .current_dir(path)
        .args(CMD_TOPLEVEL)
        .envs(GIT_NON_INTERACTIVE_ENV)
        .output();
    output.is_ok_and(|o| o.status.success())
}

fn repo_root_in(dir: &Path) -> Option<PathBuf> {
    if !is_git_repo(dir) {
        return None;
    }
    let output = std::process::Command::new(GIT_BIN)
        .current_dir(dir)
        .args(CMD_TOPLEVEL)
        .envs(GIT_NON_INTERACTIVE_ENV)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let top = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!top.is_empty()).then(|| PathBuf::from(top))
}

fn repo_name(root: &Path) -> Option<String> {
    root.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
}

/// Root of the currently active Git worktree, or `None` when the active
/// directory is not inside a repository.
pub fn active_repo_root() -> Option<PathBuf> {
    repo_root_in(&repo_dir())
}

fn startup_dir() -> &'static PathBuf {
    STARTUP_DIR
        .get_or_init(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(DEFAULT_WORK_DIR)))
}

/// Root of the Git worktree the process was launched in. Session restoration
/// may point `repo_dir()` at another repository, so Todo uses this instead to
/// link the directory the user actually started the app from.
pub fn startup_repo_root() -> Option<PathBuf> {
    repo_root_in(startup_dir())
}

/// Repository that should be active when a session starts: the worktree the
/// process was launched in always wins, so running xdeck from another checkout
/// never shows the previously used repository. The session's saved repository
/// is only a fallback when launched outside any Git worktree.
pub fn initial_repo_dir(
    startup_repo: Option<PathBuf>,
    saved_repo: Option<&str>,
) -> Option<PathBuf> {
    startup_repo.or_else(|| {
        saved_repo
            .map(PathBuf::from)
            .filter(|path| is_git_repo(path))
    })
}

/// Directory name of the currently active repository.
pub fn active_repo_name() -> Option<String> {
    active_repo_root().and_then(|root| repo_name(&root))
}

/// Directory name of the repository at startup; used by the Todo module to
/// create/select a per-repository collection.
pub fn startup_repo_name() -> Option<String> {
    startup_repo_root().and_then(|root| repo_name(&root))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitStatusItem {
    pub path: String,
    pub index_status: char,
    pub worktree_status: char,
}

impl GitStatusItem {
    pub fn is_staged(&self) -> bool {
        self.index_status != ' ' && self.index_status != '?'
    }

    pub fn is_untracked(&self) -> bool {
        self.index_status == '?' && self.worktree_status == '?'
    }

    /// True for unmerged/conflicted entries (`UU`, `AA`, `DD`, `AU`, `UA`, `DU`, `UD`).
    pub fn is_conflicted(&self) -> bool {
        matches!(
            (self.index_status, self.worktree_status),
            ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D')
        )
    }

    pub fn badge(&self) -> String {
        format!("{}{}", self.index_status, self.worktree_status)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchKind {
    Local,
    Remote,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitBranchItem {
    pub name: String,
    pub is_current: bool,
    pub kind: BranchKind,
    /// Upstream of a local branch (`origin/main`), empty when unset.
    pub upstream: String,
    pub ahead: usize,
    pub behind: usize,
    /// True when the upstream is configured but no longer exists.
    pub gone: bool,
}

impl GitBranchItem {
    fn simple(name: String, is_current: bool, kind: BranchKind) -> Self {
        Self {
            name,
            is_current,
            kind,
            upstream: String::new(),
            ahead: 0,
            behind: 0,
            gone: false,
        }
    }
}

/// One configured git remote with its fetch and (optional) distinct push URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitRemoteItem {
    pub name: String,
    pub url: String,
    pub push_url: Option<String>,
}

/// Parse `git remote -v` output into fetch URLs plus differing push URLs.
pub fn parse_remotes(output: &str) -> Vec<GitRemoteItem> {
    let mut remotes: Vec<GitRemoteItem> = Vec::new();
    let mut pushes: Vec<(String, String)> = Vec::new();
    for line in output.lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        let Some(url) = parts.next() else { continue };
        let kind = parts.next().unwrap_or("");
        if kind == REMOTE_PUSH_TOKEN {
            pushes.push((name.to_string(), url.to_string()));
            continue;
        }
        if kind != REMOTE_FETCH_TOKEN {
            continue;
        }
        if let Some(existing) = remotes.iter_mut().find(|r| r.name == name) {
            existing.url = url.to_string();
        } else {
            remotes.push(GitRemoteItem {
                name: name.to_string(),
                url: url.to_string(),
                push_url: None,
            });
        }
    }
    for (name, push_url) in pushes {
        if let Some(remote) = remotes.iter_mut().find(|r| r.name == name) {
            if push_url != remote.url {
                remote.push_url = Some(push_url);
            }
        } else {
            remotes.push(GitRemoteItem {
                name,
                url: push_url,
                push_url: None,
            });
        }
    }
    remotes
}

/// Find the remote that owns a remote-tracking branch such as `origin/main`.
pub fn remote_for_branch<'a>(
    remotes: &'a [GitRemoteItem],
    branch: &str,
) -> Option<&'a GitRemoteItem> {
    remotes
        .iter()
        .filter(|remote| {
            branch
                .strip_prefix(&remote.name)
                .is_some_and(|rest| rest.starts_with(REMOTE_SCP_PATH_SEP))
        })
        .max_by_key(|remote| remote.name.len())
}

fn is_scp_style_remote(url: &str) -> bool {
    if url.contains(REMOTE_URL_SCHEME_SEP) {
        return false;
    }
    let Some(colon) = url.find(REMOTE_SCP_HOST_SEP) else {
        return false;
    };
    let Some(at) = url.find(REMOTE_SCP_USER_SEP) else {
        return false;
    };
    at < colon && !url[..colon].contains(REMOTE_SCP_PATH_SEP)
}

/// Human-readable transport protocol inferred from a remote URL.
pub fn remote_protocol_label(url: &str) -> &'static str {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with(REMOTE_URL_SSH)
        || lower.starts_with(REMOTE_URL_SSH_GIT)
        || lower.starts_with(REMOTE_URL_GIT_SSH)
        || is_scp_style_remote(url)
    {
        REMOTE_PROTOCOL_SSH
    } else if lower.starts_with(REMOTE_URL_HTTPS) {
        REMOTE_PROTOCOL_HTTPS
    } else if lower.starts_with(REMOTE_URL_HTTP) {
        REMOTE_PROTOCOL_HTTP
    } else if lower.starts_with(REMOTE_URL_GIT) {
        REMOTE_PROTOCOL_GIT
    } else if lower.starts_with(REMOTE_URL_FILE) {
        REMOTE_PROTOCOL_LOCAL
    } else {
        REMOTE_PROTOCOL_OTHER
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitItem {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

/// One changed file of a commit, with its standalone unified-diff patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFileItem {
    pub path: String,
    pub status: char,
    pub patch: String,
}

/// Commit header shown above the changed files / diff in the Log detail view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitMeta {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub message: String,
}

/// Parsed `git show` output for a single commit: header metadata plus the
/// changed files with their standalone patches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitDetail {
    pub meta: CommitMeta,
    pub files: Vec<CommitFileItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitStashItem {
    pub index: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct GitSnapshot {
    pub repo_name: String,
    pub branch: String,
    pub files: Vec<GitStatusItem>,
    pub branches: Vec<GitBranchItem>,
    pub remotes: Vec<GitRemoteItem>,
    pub commits: Vec<GitCommitItem>,
    pub graph: Vec<GraphRow>,
    pub worktrees: Vec<WorktreeItem>,
    pub stashes: Vec<GitStashItem>,
    pub merge_in_progress: bool,
    pub rebase_in_progress: bool,
    pub cherry_pick_in_progress: bool,
    pub revert_in_progress: bool,
    /// Ahead / behind of the current branch relative to its upstream.
    pub ahead: usize,
    pub behind: usize,
    /// Human-readable age of `.git/FETCH_HEAD`, when it exists.
    pub last_fetch: Option<String>,
}

/// Which refs the Log view lists when scoped to all branches: local
/// branches / tags / HEAD, or remote-tracking branches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogRefSide {
    #[default]
    Local,
    Remote,
}

impl LogRefSide {
    pub fn is_remote(self) -> bool {
        matches!(self, Self::Remote)
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Local => Self::Remote,
            Self::Remote => Self::Local,
        }
    }
}

/// Which commits the Log view loads (IDEA's branch / user / path scopes).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LogScope {
    #[default]
    All,
    CurrentBranch,
    CurrentUser,
    Reflog,
    FileHistory(String),
}

impl LogScope {
    pub fn uses_graph(&self) -> bool {
        !matches!(self, Self::Reflog | Self::FileHistory(_))
    }

    pub fn is_default(&self) -> bool {
        matches!(self, Self::All)
    }
}

/// Result of one scoped log query.
#[derive(Debug, Clone, Default)]
pub struct LogData {
    pub commits: Vec<GitCommitItem>,
    pub graph: Vec<GraphRow>,
}

/// Options controlling how a file diff is generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffOptions {
    pub ignore_ws: bool,
    pub context: usize,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            ignore_ws: false,
            context: DIFF_CONTEXT_DEFAULT,
        }
    }
}

/// Which `git reset` flavour to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

impl ResetMode {
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Self::Soft => CMD_RESET_SOFT,
            Self::Mixed => CMD_RESET_MIXED,
            Self::Hard => CMD_RESET_HARD,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Soft => LABEL_RESET_SOFT,
            Self::Mixed => LABEL_RESET_MIXED,
            Self::Hard => LABEL_RESET_HARD,
        }
    }
}

/// Status of one registered repository shown in the Worktrees view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoStatus {
    pub path: String,
    pub name: String,
    pub branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub dirty: bool,
    pub error: Option<String>,
}

async fn run_git(args: &[&str]) -> Result<String, String> {
    run_git_in(&repo_dir(), args).await
}

async fn run_git_args_quiet(args: &[String]) -> Result<String, String> {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_git_quiet(&refs).await
}

async fn run_git_in(dir: &Path, args: &[&str]) -> Result<String, String> {
    run_git_in_with(dir, args, true).await
}

/// Internal refresh / status queries run without the CLI preview popup so
/// they never overwrite the user-facing action command (e.g. `git pull`).
async fn run_git_quiet(args: &[&str]) -> Result<String, String> {
    run_git_in_with(&repo_dir(), args, false).await
}

async fn run_git_in_quiet(dir: &Path, args: &[&str]) -> Result<String, String> {
    run_git_in_with(dir, args, false).await
}

async fn run_git_in_with(dir: &Path, args: &[&str], report: bool) -> Result<String, String> {
    if report {
        cli_trace::report(GIT_BIN, args);
    }
    let out = Command::new(GIT_BIN)
        .current_dir(dir)
        .args(args)
        .envs(GIT_NON_INTERACTIVE_ENV)
        .output()
        .await
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    finish_output(out)
}

async fn run_git_stdin(args: &[&str], input: &str) -> Result<String, String> {
    use tokio::io::AsyncWriteExt;
    cli_trace::report(GIT_BIN, args);
    let mut child = Command::new(GIT_BIN)
        .current_dir(repo_dir())
        .args(args)
        .envs(GIT_NON_INTERACTIVE_ENV)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.as_bytes())
            .await
            .map_err(|e| format!("Failed to write stdin to git: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for git: {e}"))?;
    finish_output(out)
}

async fn run_git_env(args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    cli_trace::report(GIT_BIN, args);
    let mut cmd = Command::new(GIT_BIN);
    cmd.current_dir(repo_dir())
        .args(args)
        .envs(GIT_NON_INTERACTIVE_ENV);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd
        .output()
        .await
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    finish_output(out)
}

/// Turn a git authentication failure into a modal subject and a multilingual
/// hint plus the raw git error; returns `None` for unrelated failures.
pub fn auth_failure_details(err: &str) -> Option<(String, String)> {
    if !AUTH_ERROR_MARKERS.iter().any(|marker| err.contains(marker)) {
        return None;
    }
    let remote = auth_remote_from_error(err);
    let (subject, hint) = match remote {
        Some(url) => (
            url.to_string(),
            MSG_AUTH_HINT_WITH_REMOTE.replace(PH_REMOTE, url),
        ),
        None => (MSG_AUTH_SUBJECT.to_string(), MSG_AUTH_HINT.to_string()),
    };
    Some((subject, format!("{hint}\n{err}")))
}

fn auth_remote_from_error(err: &str) -> Option<&str> {
    let start = err.find(AUTH_REMOTE_FOR_MARKER)? + AUTH_REMOTE_FOR_MARKER.len();
    let rest = &err[start..];
    let end = rest.find(AUTH_REMOTE_END)?;
    let remote = &rest[..end];
    (!remote.is_empty()).then_some(remote)
}

fn finish_output(out: std::process::Output) -> Result<String, String> {
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn parse_porcelain_status(output: &str) -> Vec<GitStatusItem> {
    output
        .lines()
        .filter_map(|line| {
            let bytes = line.as_bytes();
            if bytes.len() < PORCELAIN_LINE_MIN_LEN {
                return None;
            }
            let index_status = bytes[0] as char;
            let worktree_status = bytes[1] as char;
            let raw_path = &line[PORCELAIN_PATH_OFFSET..];
            let path = if let Some((_, new_path)) = raw_path.split_once(MARKER_RENAME) {
                new_path.to_string()
            } else {
                raw_path.to_string()
            };
            Some(GitStatusItem {
                path,
                index_status,
                worktree_status,
            })
        })
        .collect()
}

pub fn parse_branches(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            if let Some(rest) = trimmed.strip_prefix(MARKER_BRANCH_CURRENT) {
                Some(GitBranchItem::simple(
                    rest.trim().to_string(),
                    true,
                    BranchKind::Local,
                ))
            } else {
                Some(GitBranchItem::simple(
                    trimmed.to_string(),
                    false,
                    BranchKind::Local,
                ))
            }
        })
        .collect()
}

/// Parse `%(upstream:track)` such as `[ahead 1, behind 2]` / `[gone]`.
fn parse_track(track: &str) -> (usize, usize, bool) {
    let trimmed = track.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed == TRACK_GONE_MARKER {
        return (0, 0, true);
    }
    let mut ahead = 0usize;
    let mut behind = 0usize;
    for part in trimmed.split(',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix(TRACK_AHEAD_PREFIX) {
            ahead = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = part.strip_prefix(TRACK_BEHIND_PREFIX) {
            behind = rest.trim().parse().unwrap_or(0);
        }
    }
    (ahead, behind, false)
}

fn parse_local_branch_refs(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(REF_FIELD_SEP).collect();
            if fields.len() < 4 {
                return None;
            }
            let name = fields[1].trim();
            if name.is_empty() {
                return None;
            }
            let (ahead, behind, gone) = parse_track(fields[3]);
            Some(GitBranchItem {
                name: name.to_string(),
                is_current: fields[0].trim() == BRANCH_HEAD_MARK,
                kind: BranchKind::Local,
                upstream: fields[2].trim().to_string(),
                ahead,
                behind,
                gone,
            })
        })
        .collect()
}

/// True for automated pull-request branches (e.g. `origin/dependabot/...`)
/// that should not clutter the Branches list.
fn is_ignored_remote_branch(short_ref: &str) -> bool {
    let branch = short_ref
        .split_once(TREE_PATH_SEPARATOR)
        .map_or(short_ref, |(_, branch)| branch);
    IGNORED_REMOTE_BRANCH_PREFIXES
        .iter()
        .any(|prefix| branch.starts_with(prefix))
}

fn parse_remote_branch_refs(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(REF_FIELD_SEP);
            let name = fields.next()?.trim();
            let symref = fields.next().unwrap_or("").trim();
            if name.is_empty()
                || !symref.is_empty()
                || name.ends_with(REMOTE_HEAD_SUFFIX)
                || is_ignored_remote_branch(name)
            {
                return None;
            }
            Some(GitBranchItem::simple(
                name.to_string(),
                false,
                BranchKind::Remote,
            ))
        })
        .collect()
}

fn parse_tag_refs(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| GitBranchItem::simple(line.to_string(), false, BranchKind::Tag))
        .collect()
}

/// Build the grouped Branches view from the three `for-each-ref` outputs.
pub fn parse_branch_refs(local: &str, remote: &str, tags: &str) -> Vec<GitBranchItem> {
    let mut branches = parse_local_branch_refs(local);
    branches.extend(parse_remote_branch_refs(remote));
    branches.extend(parse_tag_refs(tags));
    branches
}

/// Parse `git log -g --pretty=format:%h%x1f%an%x1f%ar%x1f%gd%x1f%gs`.
pub fn parse_reflog(output: &str) -> Vec<GitCommitItem> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(GRAPH_FIELD_SEPARATOR).collect();
            if fields.len() < 5 {
                return None;
            }
            Some(GitCommitItem {
                hash: fields[0].to_string(),
                author: fields[1].to_string(),
                date: format!("{} · {}", fields[2], fields[3]),
                subject: fields[4].to_string(),
            })
        })
        .collect()
}

fn graph_to_commits(graph: &[GraphRow]) -> Vec<GitCommitItem> {
    graph
        .iter()
        .map(|row| GitCommitItem {
            hash: row.hash.clone(),
            author: row.author.clone(),
            date: row.date.clone(),
            subject: row.subject.clone(),
        })
        .collect()
}

pub fn parse_commits(output: &str) -> Vec<GitCommitItem> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\t');
            let hash = parts.next()?.to_string();
            let author = parts.next()?.to_string();
            let date = parts.next()?.to_string();
            let subject = parts.next().unwrap_or("").to_string();
            Some(GitCommitItem {
                hash,
                author,
                date,
                subject,
            })
        })
        .collect()
}

/// Split `git show --stat --patch` output into commit metadata and per-file
/// patches for the commit file list. The indented header block before the
/// first `diff --git` provides hash / author / date / full message; each file
/// chunk keeps its full patch text for the diff view.
pub fn parse_commit_show(output: &str) -> CommitDetail {
    let mut meta = CommitMeta::default();
    let mut message_lines: Vec<String> = Vec::new();
    let mut message_started = false;
    let mut message_finished = false;
    let mut files: Vec<CommitFileItem> = Vec::new();
    let mut current: Option<CommitFileItem> = None;

    for line in output.lines() {
        if line.starts_with(CMP_MARKER_DIFF_GIT) {
            if let Some(file) = current.take() {
                files.push(file);
            }
            current = Some(CommitFileItem {
                path: diff_header_path(line).unwrap_or_default(),
                status: COMMIT_STATUS_MODIFIED,
                patch: String::new(),
            });
            push_patch_line(current.as_mut(), line);
            continue;
        }
        if let Some(file) = current.as_mut() {
            if line.starts_with(SHOW_NEW_FILE_MARKER) {
                file.status = COMMIT_STATUS_ADDED;
            } else if line.starts_with(SHOW_DELETED_FILE_MARKER) {
                file.status = COMMIT_STATUS_DELETED;
            } else if line.starts_with(SHOW_COPY_FROM_MARKER) {
                file.status = COMMIT_STATUS_COPIED;
            } else if line.starts_with(SHOW_RENAME_FROM_MARKER) {
                file.status = COMMIT_STATUS_RENAMED;
            } else if let Some(rest) = line.strip_prefix(SHOW_RENAME_TO_MARKER) {
                file.status = COMMIT_STATUS_RENAMED;
                let renamed = rest.trim();
                if !renamed.is_empty() {
                    file.path = renamed.to_string();
                }
            }
            push_patch_line(Some(file), line);
            continue;
        }
        parse_commit_header_line(
            line,
            &mut meta,
            &mut message_lines,
            &mut message_started,
            &mut message_finished,
        );
    }
    if let Some(file) = current.take() {
        files.push(file);
    }
    while message_lines.last().is_some_and(|l| l.is_empty()) {
        message_lines.pop();
    }
    meta.message = message_lines.join("\n");
    CommitDetail { meta, files }
}

/// Parse one header line of `git show` before the first `diff --git`.
fn parse_commit_header_line(
    line: &str,
    meta: &mut CommitMeta,
    message_lines: &mut Vec<String>,
    message_started: &mut bool,
    message_finished: &mut bool,
) {
    if let Some(rest) = line.strip_prefix(SHOW_COMMIT_PREFIX) {
        meta.hash = rest
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string();
    } else if let Some(rest) = line.strip_prefix(SHOW_AUTHOR_PREFIX) {
        meta.author = rest
            .split(SHOW_AUTHOR_EMAIL_PREFIX)
            .next()
            .unwrap_or(rest)
            .trim()
            .to_string();
    } else if let Some(rest) = line.strip_prefix(SHOW_DATE_PREFIX) {
        meta.date = rest.trim().to_string();
    } else if let Some(rest) = line.strip_prefix(SHOW_MESSAGE_INDENT) {
        if !*message_finished {
            *message_started = true;
            message_lines.push(rest.to_string());
        }
    } else if *message_started && !line.trim().is_empty() {
        // `---` / stat lines after the message end the indented block.
        *message_finished = true;
    }
}

fn push_patch_line(file: Option<&mut CommitFileItem>, line: &str) {
    if let Some(file) = file {
        file.patch.push_str(line);
        file.patch.push('\n');
    }
}

fn diff_header_path(line: &str) -> Option<String> {
    let rest = line.strip_prefix(CMP_MARKER_DIFF_GIT)?.trim_start();
    let raw_new = rest
        .rsplit_once(SHOW_B_PATH_PREFIX)
        .map(|(_, new)| new)
        .or_else(|| rest.split_whitespace().last())
        .unwrap_or(rest);
    let path = raw_new
        .trim()
        .trim_matches('"')
        .strip_prefix(SHOW_PATH_PREFIX_B)
        .or_else(|| {
            raw_new
                .trim()
                .trim_matches('"')
                .strip_prefix(SHOW_PATH_PREFIX_A)
        })
        .unwrap_or(raw_new.trim().trim_matches('"'));
    (!path.is_empty()).then(|| path.to_string())
}

pub fn parse_stashes(output: &str) -> Vec<GitStashItem> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (index_str, message) = trimmed.split_once(':')?;
            let index = index_str
                .trim()
                .strip_prefix(MARKER_STASH_PREFIX)?
                .trim_end_matches('}')
                .parse()
                .ok()?;
            Some(GitStashItem {
                index,
                message: message.trim().to_string(),
            })
        })
        .collect()
}

async fn state_marker_exists(dir: &Path, git_dir: &str, marker: &str) -> bool {
    let resolved = Path::new(git_dir);
    let full = if resolved.is_absolute() {
        resolved.join(marker)
    } else {
        dir.join(resolved).join(marker)
    };
    tokio::fs::metadata(full).await.is_ok() || tokio::fs::metadata(dir.join(marker)).await.is_ok()
}

pub async fn load_snapshot() -> Result<GitSnapshot, String> {
    let top = run_git_quiet(CMD_TOPLEVEL).await?;
    let top = top.trim();
    let top_path = PathBuf::from(top);
    let repo_name = top_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(DEFAULT_REPO_NAME)
        .to_string();

    let branch = run_git_quiet(CMD_HEAD_BRANCH)
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| DEFAULT_BRANCH.to_string());

    let status_out = run_git_quiet(CMD_STATUS).await?;
    let files = parse_porcelain_status(&status_out);

    let local_out = run_git_quiet(CMD_LOCAL_BRANCH_REFS)
        .await
        .unwrap_or_default();
    let remote_out = run_git_quiet(CMD_REMOTE_BRANCH_REFS)
        .await
        .unwrap_or_default();
    let tag_out = run_git_quiet(CMD_TAG_REFS).await.unwrap_or_default();
    let mut branches = parse_branch_refs(&local_out, &remote_out, &tag_out);
    if branches.is_empty() {
        let branch_out = run_git_quiet(CMD_BRANCH_LIST).await.unwrap_or_default();
        branches = parse_branches(&branch_out);
    }
    let (ahead, behind) = branches
        .iter()
        .find(|b| b.is_current && b.kind == BranchKind::Local)
        .map(|b| (b.ahead, b.behind))
        .unwrap_or((0, 0));

    let remote_info_out = run_git_quiet(CMD_REMOTE_VERBOSE).await.unwrap_or_default();
    let remotes = parse_remotes(&remote_info_out);

    let log_out = run_git_quiet(CMD_LOG).await.unwrap_or_default();
    let commits = parse_commits(&log_out);

    let graph_out = run_git_quiet(CMD_GRAPH_LOG).await.unwrap_or_default();
    let graph = parse_graph_log(&graph_out);

    let worktree_out = run_git_quiet(CMD_WORKTREE_LIST).await.unwrap_or_default();
    let mut worktrees = parse_worktree_list(&worktree_out, top);
    if let Ok(merged_out) = run_git_quiet(CMD_LOCAL_BRANCH_MERGED).await {
        apply_merged_branches(&mut worktrees, &merged_out);
    }

    let stash_out = run_git_quiet(CMD_STASH_LIST).await.unwrap_or_default();
    let stashes = parse_stashes(&stash_out);

    let git_dir = run_git_quiet(CMD_GIT_DIR)
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| DEFAULT_GIT_DIR.to_string());
    let git_dir_path = {
        let resolved = Path::new(&git_dir);
        if resolved.is_absolute() {
            resolved.to_path_buf()
        } else {
            top_path.join(resolved)
        }
    };
    let last_fetch = last_fetch_label(&git_dir_path).await;
    let merge_in_progress = state_marker_exists(&top_path, &git_dir, FILE_MERGE_HEAD).await;
    let cherry_pick_in_progress =
        state_marker_exists(&top_path, &git_dir, FILE_CHERRY_PICK_HEAD).await;
    let revert_in_progress = state_marker_exists(&top_path, &git_dir, FILE_REVERT_HEAD).await;
    let rebase_in_progress = state_marker_exists(&top_path, &git_dir, FILE_REBASE_MERGE).await
        || state_marker_exists(&top_path, &git_dir, FILE_REBASE_APPLY).await
        || state_marker_exists(&top_path, &git_dir, FILE_REBASE_HEAD).await;

    Ok(GitSnapshot {
        repo_name,
        branch,
        files,
        branches,
        remotes,
        commits,
        graph,
        worktrees,
        stashes,
        merge_in_progress,
        rebase_in_progress,
        cherry_pick_in_progress,
        revert_in_progress,
        ahead,
        behind,
        last_fetch,
    })
}

/// Age of `.git/FETCH_HEAD` rendered as `just now` / `5m ago` / `2h ago`.
async fn last_fetch_label(git_dir: &Path) -> Option<String> {
    let meta = tokio::fs::metadata(git_dir.join(FETCH_HEAD_FILE))
        .await
        .ok()?;
    let modified = meta.modified().ok()?;
    let secs = modified.elapsed().ok()?.as_secs();
    Some(format_elapsed(secs))
}

pub fn format_elapsed(secs: u64) -> String {
    if secs < FETCH_MINUTE_SECS {
        return FETCH_JUST_NOW.to_string();
    }
    let (value, unit) = if secs < FETCH_HOUR_SECS {
        (secs / FETCH_MINUTE_SECS, FETCH_UNIT_MINUTE)
    } else if secs < FETCH_DAY_SECS {
        (secs / FETCH_HOUR_SECS, FETCH_UNIT_HOUR)
    } else {
        (secs / FETCH_DAY_SECS, FETCH_UNIT_DAY)
    };
    format!("{value}{unit}{FETCH_AGO_SUFFIX}")
}

fn file_diff_args(staged: bool, opts: &DiffOptions, path: &str) -> Vec<String> {
    let mut args: Vec<String> = vec![CMD_DIFF[0].to_string()];
    if staged {
        args.push(DIFF_STAGED_FLAG.to_string());
    }
    if opts.ignore_ws {
        args.push(DIFF_IGNORE_WS_FLAG.to_string());
    }
    args.push(DIFF_NO_EXT_FLAG.to_string());
    args.push(format!("{DIFF_UNIFIED_FLAG}{}", opts.context));
    args.push(DIFF_PATH_SEP.to_string());
    args.push(path.to_string());
    args
}

pub async fn load_file_diff(
    path: &str,
    staged: bool,
    untracked: bool,
    opts: &DiffOptions,
) -> Result<String, String> {
    if untracked {
        let full = repo_dir().join(path);
        let content = tokio::fs::read_to_string(&full)
            .await
            .map_err(|e| format!("{ERR_READ_FILE}{path}': {e}"))?;
        let mut out = format!("{PATCH_NEW_FILE_DEV_NULL}\n{PATCH_TO_PREFIX}{path}\n");
        for line in content.lines().take(UNTRACKED_DIFF_LINE_LIMIT) {
            out.push(LINE_DIFF_ADD);
            out.push_str(line);
            out.push('\n');
        }
        return Ok(out);
    }

    let diff = run_git_args_quiet(&file_diff_args(staged, opts, path)).await?;
    if diff.trim().is_empty() {
        let cached_diff = run_git_args_quiet(&file_diff_args(true, opts, path)).await?;
        if !cached_diff.trim().is_empty() {
            return Ok(cached_diff);
        }
        Ok(NO_DIFF_TEXT.to_string())
    } else {
        Ok(diff)
    }
}

/// Load the full unified diff used by hunk/line staging (without `git diff`
/// abbreviation quirks) for either the unstaged or staged side.
pub async fn load_hunk_diff(path: &str, staged: bool) -> Result<Vec<DiffFile>, String> {
    let mut args = if staged {
        CMD_DIFF_STAGED.to_vec()
    } else {
        CMD_DIFF_UNSTAGED.to_vec()
    };
    args.push(path);
    let text = run_git_quiet(&args).await?;
    Ok(parse_diff_files(&text))
}

pub async fn apply_hunk_patch(
    patch: &str,
    unstage: bool,
    path: &str,
    line_mode: bool,
) -> Result<String, String> {
    if patch.is_empty() {
        return Err(ERR_PATCH_EMPTY.to_string());
    }
    let args = if unstage {
        CMD_APPLY_REVERSE_CACHED
    } else {
        CMD_APPLY_CACHED
    };
    run_git_stdin(args, patch).await?;
    Ok(match (unstage, line_mode) {
        (true, true) => format!("{MSG_UNSTAGED_LINE}{path}"),
        (true, false) => format!("{MSG_UNSTAGED_HUNK}{path}"),
        (false, true) => format!("{MSG_STAGED_LINE}{path}"),
        (false, false) => format!("{MSG_STAGED_HUNK}{path}"),
    })
}

/// Load the three sides of a conflicted file for the IDEA-style merge view:
/// stage 2 (ours), the working tree file with conflict markers (result) and
/// stage 3 (theirs).
pub async fn load_conflict_sides(path: &str) -> Result<ConflictSides, String> {
    let ours_spec = format!("{CONFLICT_STAGE_OURS}{path}");
    let theirs_spec = format!("{CONFLICT_STAGE_THEIRS}{path}");
    let ours = run_git_quiet(&[CMD_SHOW_STAGE[0], &ours_spec]).await?;
    let theirs = run_git_quiet(&[CMD_SHOW_STAGE[0], &theirs_spec]).await?;
    let result = tokio::fs::read_to_string(repo_dir().join(path))
        .await
        .map_err(|e| format!("{ERR_READ_FILE}{path}': {e}"))?;
    Ok(ConflictSides {
        path: path.to_string(),
        ours: text_lines(&ours),
        result: text_lines(&result),
        theirs: text_lines(&theirs),
    })
}

fn text_lines(text: &str) -> Vec<String> {
    text.lines().map(|line| line.to_string()).collect()
}

pub async fn load_commit_show(hash: &str) -> Result<CommitDetail, String> {
    let mut args = CMD_SHOW_COMMIT.to_vec();
    args.push(hash);
    let output = run_git_quiet(&args).await?;
    Ok(parse_commit_show(&output))
}

pub async fn load_blame(path: &str) -> Result<Vec<BlameLine>, String> {
    let mut args = CMD_BLAME.to_vec();
    args.push(path);
    let out = run_git_quiet(&args).await?;
    Ok(parse_blame_porcelain(&out))
}

pub async fn toggle_stage(path: &str, currently_staged: bool) -> Result<String, String> {
    if currently_staged {
        let mut args = CMD_RESET_PATH.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_UNSTAGED}{path}"))
    } else {
        let mut args = CMD_ADD.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_STAGED}{path}"))
    }
}

/// Stage or unstage every change under a directory row (`Space` on a folder in
/// the Changed Files list). Uses `git add -A -- <dir>` so deletions and
/// untracked files inside the folder are included too.
pub async fn toggle_stage_dir(path: &str, currently_staged: bool) -> Result<String, String> {
    if currently_staged {
        let mut args = CMD_RESET_PATH.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_UNSTAGED}{path}"))
    } else {
        let mut args = CMD_ADD_ALL_PATH.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_STAGED}{path}"))
    }
}

pub async fn stage_all() -> Result<String, String> {
    run_git(CMD_ADD_ALL).await?;
    Ok(MSG_STAGED_ALL.to_string())
}

pub async fn unstage_all() -> Result<String, String> {
    run_git(CMD_RESET_ALL).await?;
    Ok(MSG_UNSTAGED_ALL.to_string())
}

/// Add the selected file or directory pattern to the repository root's
/// `.gitignore` (lazygit's `i` action in the Files view). Returns an error
/// when the pattern is already listed so the caller can show a toast.
pub async fn add_to_gitignore(path: &str) -> Result<String, String> {
    let root = match run_git(CMD_TOPLEVEL).await {
        Ok(top) if !top.trim().is_empty() => PathBuf::from(top.trim()),
        _ => repo_dir(),
    };
    append_gitignore(&root, path).await
}

async fn append_gitignore(root: &Path, pattern: &str) -> Result<String, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err(ERR_NO_FILE_SELECTED.to_string());
    }
    let ignore_file = root.join(GITIGNORE_FILE);
    let existing = match tokio::fs::read_to_string(&ignore_file).await {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("{ERR_GITIGNORE_READ}{err}")),
    };
    if existing.lines().any(|line| line.trim() == pattern) {
        return Err(format!("{MSG_GITIGNORE_EXISTS}{pattern}"));
    }
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(pattern);
    updated.push('\n');
    tokio::fs::write(&ignore_file, updated)
        .await
        .map_err(|err| format!("{ERR_GITIGNORE_WRITE}{err}"))?;
    Ok(format!("{MSG_GITIGNORE_ADDED}{pattern}"))
}

pub async fn discard_file(path: &str, untracked: bool) -> Result<String, String> {
    let mut args = if untracked {
        CMD_CLEAN_PATH.to_vec()
    } else {
        CMD_CHECKOUT_PATH.to_vec()
    };
    args.push(path);
    run_git(&args).await?;
    Ok(format!("{MSG_DISCARDED}{path}"))
}

pub async fn commit(message: &str) -> Result<String, String> {
    commit_with(message, false).await
}

/// Commit staged changes, optionally amending the current HEAD commit.
pub async fn commit_with(message: &str, amend: bool) -> Result<String, String> {
    commit_impl(message, amend, true).await
}

async fn commit_impl(message: &str, amend: bool, report: bool) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err(ERR_EMPTY_COMMIT.to_string());
    }
    let mut args = CMD_COMMIT.to_vec();
    if amend {
        args.push(CMD_COMMIT_AMEND);
    }
    args.push(msg);
    if report {
        run_git(&args).await?;
    } else {
        run_git_quiet(&args).await?;
    }
    Ok(if amend {
        format!("{MSG_AMENDED}{msg}")
    } else {
        format!("{MSG_COMMITTED}{msg}")
    })
}

/// Commit and immediately push the current branch (no CLI preview popups).
pub async fn commit_and_push(message: &str, amend: bool) -> Result<String, String> {
    let committed = commit_impl(message, amend, false).await?;
    push().await?;
    Ok(format!("{committed} · {MSG_PUSHED}"))
}

pub async fn checkout_branch(name: &str) -> Result<String, String> {
    run_git(&[CMD_CHECKOUT_BRANCH[0], name]).await?;
    Ok(format!("{MSG_SWITCHED_BRANCH}{name}"))
}

pub async fn create_branch(name: &str) -> Result<String, String> {
    let branch = name.trim();
    if branch.is_empty() {
        return Err(ERR_EMPTY_BRANCH.to_string());
    }
    run_git(&[
        CMD_CHECKOUT_NEW_BRANCH[0],
        CMD_CHECKOUT_NEW_BRANCH[1],
        branch,
    ])
    .await?;
    Ok(format!("{MSG_CREATED_BRANCH}{branch}"))
}

/// Diff fed to AI prompts: staged changes first, then working tree changes.
pub async fn ai_context_diff() -> Result<String, String> {
    let staged = run_git(CMD_DIFF_STAGED).await.unwrap_or_default();
    if !staged.trim().is_empty() {
        return Ok(staged);
    }
    let unstaged = run_git(CMD_DIFF_UNSTAGED).await.unwrap_or_default();
    if !unstaged.trim().is_empty() {
        return Ok(unstaged);
    }
    Err(ERR_NO_AI_CHANGES.to_string())
}

/// Recent commit subjects used as a style reference for generated messages.
pub async fn recent_commit_subjects(limit: usize) -> Vec<String> {
    let limit_arg = format!("{CMD_LOG_LIMIT_PREFIX}{limit}");
    let out = run_git(&[CMD_LOG_SUBJECTS, limit_arg.as_str(), CMD_LOG_FORMAT_SUBJECT])
        .await
        .unwrap_or_default();
    out.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when `name` is a valid branch ref according to git itself.
pub async fn is_valid_branch_name(name: &str) -> bool {
    run_git(&[CMD_CHECK_REF_FORMAT[0], CMD_CHECK_REF_FORMAT[1], name])
        .await
        .is_ok()
}

pub async fn pull() -> Result<String, String> {
    let out = run_git(CMD_PULL).await?;
    Ok(if out.trim().is_empty() {
        MSG_PULLED.to_string()
    } else {
        out.lines().next().unwrap_or(MSG_PULL_COMPLETE).to_string()
    })
}

pub async fn push() -> Result<String, String> {
    let _ = run_git(CMD_PUSH).await?;
    Ok(MSG_PUSHED.to_string())
}

pub async fn push_stash(message: &str, include_untracked: bool) -> Result<String, String> {
    let msg = message.trim();
    let mut args = CMD_STASH_PUSH.to_vec();
    if include_untracked {
        args.push(ARG_STASH_INCLUDE_UNTRACKED);
    }
    if !msg.is_empty() {
        args.push(ARG_STASH_MESSAGE);
        args.push(msg);
    }
    run_git(&args).await?;
    Ok(if msg.is_empty() {
        MSG_STASHED.to_string()
    } else {
        format!("{MSG_STASHED_WITH_MSG}{msg}")
    })
}

pub async fn apply_stash(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[CMD_STASH_APPLY[0], CMD_STASH_APPLY[1], &spec]).await?;
    Ok(format!("{MSG_APPLIED_STASH}{index}}}"))
}

pub async fn pop_stash(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[CMD_STASH_POP[0], CMD_STASH_POP[1], &spec]).await?;
    Ok(format!("{MSG_POPPED_STASH}{index}}}"))
}

pub async fn drop_stash(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[CMD_STASH_DROP[0], CMD_STASH_DROP[1], &spec]).await?;
    Ok(format!("{MSG_DROPPED_STASH}{index}}}"))
}

pub async fn stash_show(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[
        CMD_STASH_SHOW[0],
        CMD_STASH_SHOW[1],
        CMD_STASH_SHOW[2],
        &spec,
    ])
    .await
}

pub async fn checkout_ours(path: &str) -> Result<String, String> {
    run_git(&[
        CMD_CHECKOUT_OURS[0],
        CMD_CHECKOUT_OURS[1],
        CMD_CHECKOUT_OURS[2],
        path,
    ])
    .await?;
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(format!("{MSG_RESOLVED_OURS}{path}")).await
}

pub async fn checkout_theirs(path: &str) -> Result<String, String> {
    run_git(&[
        CMD_CHECKOUT_THEIRS[0],
        CMD_CHECKOUT_THEIRS[1],
        CMD_CHECKOUT_THEIRS[2],
        path,
    ])
    .await?;
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(format!("{MSG_RESOLVED_THEIRS}{path}")).await
}

pub async fn mark_resolved(path: &str) -> Result<String, String> {
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(format!("{MSG_MARKED_RESOLVED}{path}")).await
}

/// Commit the resolved merge (no editor) once every conflict is staged.
pub async fn continue_merge() -> Result<String, String> {
    if has_unmerged_files().await? {
        return Err(MSG_MERGE_CONFLICTS_REMAIN.to_string());
    }
    commit_merge().await?;
    Ok(MSG_MERGE_CONCLUDED.to_string())
}

async fn commit_merge() -> Result<(), String> {
    run_git_env(CMD_COMMIT_NO_EDIT, &[(ENV_GIT_EDITOR, EDITOR_NOOP)])
        .await
        .map(|_| ())
}

/// Whether the index still contains unmerged entries.
async fn has_unmerged_files() -> Result<bool, String> {
    let out = run_git_quiet(CMD_LS_FILES_UNMERGED).await?;
    Ok(!out.trim().is_empty())
}

/// Which paused git operation the repository currently has, if any.
fn pending_operation_kind(
    merge: bool,
    cherry_pick: bool,
    revert: bool,
    rebase: bool,
) -> Option<&'static str> {
    if merge {
        Some(FILE_MERGE_HEAD)
    } else if cherry_pick {
        Some(FILE_CHERRY_PICK_HEAD)
    } else if revert {
        Some(FILE_REVERT_HEAD)
    } else if rebase {
        Some(FILE_REBASE_MERGE)
    } else {
        None
    }
}

async fn pending_operation_marker() -> Option<&'static str> {
    let git_dir = run_git_quiet(CMD_GIT_DIR).await.ok()?;
    let git_dir = git_dir.trim();
    let top = repo_dir();
    let merge = state_marker_exists(&top, git_dir, FILE_MERGE_HEAD).await;
    let cherry_pick = state_marker_exists(&top, git_dir, FILE_CHERRY_PICK_HEAD).await;
    let revert = state_marker_exists(&top, git_dir, FILE_REVERT_HEAD).await;
    let rebase = state_marker_exists(&top, git_dir, FILE_REBASE_MERGE).await
        || state_marker_exists(&top, git_dir, FILE_REBASE_APPLY).await
        || state_marker_exists(&top, git_dir, FILE_REBASE_HEAD).await;
    pending_operation_kind(merge, cherry_pick, revert, rebase)
}

/// Conclude whatever operation is paused (merge / cherry-pick / revert /
/// rebase) after the last conflicted file has been staged. Returns `None`
/// when no operation is pending or other conflicts remain.
async fn conclude_operation_if_ready() -> Result<Option<String>, String> {
    if has_unmerged_files().await? {
        return Ok(None);
    }
    let Some(marker) = pending_operation_marker().await else {
        return Ok(None);
    };
    let message = match marker {
        FILE_MERGE_HEAD => {
            commit_merge().await?;
            MSG_MERGE_CONCLUDED
        }
        FILE_CHERRY_PICK_HEAD => {
            run_git_env(CMD_CHERRY_PICK_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
            MSG_CHERRY_PICK_CONTINUED
        }
        FILE_REVERT_HEAD => {
            run_git_env(CMD_REVERT_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
            MSG_REVERT_CONTINUED
        }
        _ => {
            run_git_env(CMD_REBASE_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
            MSG_REBASE_CONTINUED
        }
    };
    Ok(Some(message.to_string()))
}

async fn finish_resolution(message: String) -> Result<String, String> {
    match conclude_operation_if_ready().await? {
        Some(concluded) => Ok(format!("{message}{MSG_PART_SEPARATOR}{concluded}")),
        None => Ok(message),
    }
}

pub async fn abort_merge() -> Result<String, String> {
    run_git(CMD_MERGE_ABORT).await?;
    Ok(MSG_MERGE_ABORTED.to_string())
}

pub async fn abort_rebase() -> Result<String, String> {
    run_git(CMD_REBASE_ABORT).await?;
    Ok(MSG_REBASE_ABORTED.to_string())
}

pub async fn continue_rebase() -> Result<String, String> {
    run_git_env(CMD_REBASE_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
    Ok(MSG_REBASE_CONTINUED.to_string())
}

pub async fn cherry_pick(hash: &str) -> Result<String, String> {
    run_git_env(
        &[CMD_CHERRY_PICK[0], hash],
        &[(ENV_GIT_EDITOR, EDITOR_NOOP)],
    )
    .await?;
    Ok(format!("{MSG_CHERRY_PICKED}{hash}"))
}

pub async fn abort_cherry_pick() -> Result<String, String> {
    run_git(CMD_CHERRY_PICK_ABORT).await?;
    Ok(MSG_CHERRY_PICK_ABORTED.to_string())
}

pub async fn continue_cherry_pick() -> Result<String, String> {
    run_git_env(CMD_CHERRY_PICK_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
    Ok(MSG_CHERRY_PICK_CONTINUED.to_string())
}

pub async fn revert(hash: &str) -> Result<String, String> {
    run_git_env(
        &[CMD_REVERT[0], CMD_REVERT[1], hash],
        &[(ENV_GIT_EDITOR, EDITOR_NOOP)],
    )
    .await?;
    Ok(format!("{MSG_REVERTED}{hash}"))
}

pub async fn abort_revert() -> Result<String, String> {
    run_git(CMD_REVERT_ABORT).await?;
    Ok(MSG_REVERT_ABORTED.to_string())
}

pub async fn continue_revert() -> Result<String, String> {
    run_git_env(CMD_REVERT_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
    Ok(MSG_REVERT_CONTINUED.to_string())
}

/// Ensure the selected commit is on the current branch, then build the rebase
/// todo list (`<parent>..HEAD`, or `--root..HEAD` equivalent).
pub async fn load_rebase_todo(hash: &str) -> Result<(Option<String>, Vec<RebaseTodoItem>), String> {
    let mut ancestor_args = CMD_IS_ANCESTOR.to_vec();
    ancestor_args.push(hash);
    ancestor_args.push(HEAD_SPEC);
    cli_trace::report(GIT_BIN, &ancestor_args);
    let ancestor = Command::new(GIT_BIN)
        .current_dir(repo_dir())
        .args(&ancestor_args)
        .envs(GIT_NON_INTERACTIVE_ENV)
        .status()
        .await
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    if !ancestor.success() {
        return Err(ERR_COMMIT_NOT_ANCESTOR.to_string());
    }
    let parent = run_git(&[
        CMD_REV_PARSE_SPEC[0],
        &format!("{hash}{COMMIT_SPEC_PARENT_SUFFIX}"),
    ])
    .await
    .ok()
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty());
    let range = match parent.as_deref() {
        Some(p) => format!("{p}{RANGE_SEPARATOR}{HEAD_SPEC}"),
        None => HEAD_SPEC.to_string(),
    };
    let mut args = CMD_TODO_LOG.to_vec();
    args.push(&range);
    let out = run_git(&args).await?;
    Ok((parent, parse_todo_log(&out)))
}

/// Execute `git rebase -i` using our own todo script via the hidden editor CLI.
pub async fn run_interactive_rebase(
    base: Option<&str>,
    items: &[RebaseTodoItem],
) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("{}{}", REBASE_TMP_DIR_PREFIX, std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{ERR_REBASE_EDITOR}: {e}"))?;
    let todo_path = dir.join(REBASE_TODO_FILE);
    let map_path = dir.join(REBASE_EDITOR_QUEUE_FILE);
    std::fs::write(&todo_path, render_todo_script(items))
        .map_err(|e| format!("{ERR_TODO_WRITE}: {e}"))?;
    std::fs::write(&map_path, encode_editor_queue(items))
        .map_err(|e| format!("{ERR_TODO_WRITE}: {e}"))?;

    let seq_editor = sequence_editor_command(&todo_path)?;
    let msg_editor = message_editor_command(&map_path)?;
    let mut args = CMD_REBASE_INTERACTIVE.to_vec();
    match base {
        Some(b) => args.push(b),
        None => args.push(CMD_REBASE_ROOT),
    }
    let result = run_git_env(
        &args,
        &[
            (ENV_GIT_SEQUENCE_EDITOR, seq_editor.as_str()),
            (ENV_GIT_EDITOR, msg_editor.as_str()),
        ],
    )
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    result?;
    Ok(MSG_REBASE_DONE.to_string())
}

pub async fn add_worktree(path: &str, branch: Option<&str>) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err(ERR_EMPTY_PATH.to_string());
    }
    let mut args = CMD_WORKTREE_ADD.to_vec();
    args.push(path);
    if let Some(b) = branch.filter(|s| !s.trim().is_empty()) {
        args.push(b);
    }
    run_git(&args).await?;
    Ok(format!("{MSG_WORKTREE_ADDED}{path}"))
}

/// Arguments for `git worktree remove`. Two `--force` flags let the removal
/// succeed for worktrees with uncommitted / untracked files as well as locked
/// worktrees (git requires `-f -f` to override a lock).
fn worktree_remove_args(path: &str) -> Vec<&str> {
    let mut args = CMD_WORKTREE_REMOVE.to_vec();
    args.push(ARG_FORCE);
    args.push(ARG_FORCE);
    args.push(path);
    args
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

pub async fn remove_worktree(path: &str) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err(ERR_EMPTY_PATH.to_string());
    }
    if same_path(Path::new(path), &repo_dir()) {
        return Err(MSG_WORKTREE_REMOVE_CURRENT_REASON.to_string());
    }
    let args = worktree_remove_args(path);
    run_git(&args).await?;
    Ok(format!("{MSG_WORKTREE_REMOVED}{path}"))
}

// ── Scoped Log queries ─────────────────────────────────────────────────────

/// Revision arguments selecting local or remote refs for the `All` scope.
/// Local excludes remote-tracking refs from the walk while keeping HEAD and
/// local branches / tags (also valid on an unborn repository).
fn log_ref_args(scope: &LogScope, side: LogRefSide) -> Vec<String> {
    match scope {
        LogScope::All if side.is_remote() => vec![ARG_REMOTES.to_string()],
        LogScope::All => vec![ARG_EXCLUDE_REMOTES.to_string(), ARG_ALL.to_string()],
        _ => Vec::new(),
    }
}

pub async fn load_log(
    limit: usize,
    scope: &LogScope,
    side: LogRefSide,
    grep: &str,
) -> Result<LogData, String> {
    let mut args: Vec<String> = vec![GIT_LOG_CMD.to_string()];
    match scope {
        LogScope::Reflog => args.push(ARG_REFLOG_WALK.to_string()),
        LogScope::FileHistory(_) => {}
        _ if scope.uses_graph() => {
            args.push(ARG_GRAPH.to_string());
            args.push(ARG_DECORATE.to_string());
        }
        _ => {}
    }
    args.push(CMD_LOG_LIMIT_FLAG.to_string());
    args.push(limit.to_string());
    args.extend(log_ref_args(scope, side));
    match scope {
        LogScope::All | LogScope::CurrentBranch => {}
        LogScope::CurrentUser => {
            let user = run_git_quiet(CMD_CONFIG_USER_NAME)
                .await
                .unwrap_or_default()
                .trim()
                .to_string();
            let author = if user.is_empty() {
                LOG_SCOPE_USER_FALLBACK.to_string()
            } else {
                user
            };
            args.push(format!("{ARG_AUTHOR_PREFIX}{author}"));
        }
        LogScope::Reflog | LogScope::FileHistory(_) => {}
    }
    let grep = grep.trim();
    if !grep.is_empty() {
        args.push(format!("{ARG_GREP_PREFIX}{grep}"));
    }
    match scope {
        LogScope::Reflog => args.push(CMD_REFLOG_PRETTY_FORMAT.to_string()),
        LogScope::FileHistory(path) => {
            args.push(CMD_LOG_FOLLOW.to_string());
            args.push(CMD_LOG_PRETTY_FORMAT.to_string());
            args.push(CMD_LOG_PATH_SEP.to_string());
            args.push(path.clone());
        }
        _ if scope.uses_graph() => args.push(CMD_GRAPH_PRETTY_FORMAT.to_string()),
        _ => args.push(CMD_LOG_PRETTY_FORMAT.to_string()),
    }
    let out = run_git_args_quiet(&args).await?;
    let graph = if scope.uses_graph() {
        parse_graph_log(&out)
    } else {
        Vec::new()
    };
    let commits = match scope {
        LogScope::Reflog => parse_reflog(&out),
        _ if scope.uses_graph() => graph_to_commits(&graph),
        _ => parse_commits(&out),
    };
    Ok(LogData { commits, graph })
}

// ── Branches, tags and sync ────────────────────────────────────────────────

pub async fn fetch() -> Result<String, String> {
    run_git(CMD_FETCH).await?;
    Ok(MSG_FETCHED.to_string())
}

pub async fn merge_ref(name: &str) -> Result<String, String> {
    let mut prefix = String::new();
    if pending_operation_marker().await == Some(FILE_MERGE_HEAD) {
        let concluded = continue_merge().await?;
        prefix = format!("{concluded}{MSG_PART_SEPARATOR}");
    }
    run_git_env(
        &[CMD_MERGE[0], ARG_NO_EDIT, name],
        &[(ENV_GIT_EDITOR, EDITOR_NOOP)],
    )
    .await?;
    Ok(format!("{prefix}{MSG_MERGED}{name}"))
}

pub async fn rebase_onto(name: &str) -> Result<String, String> {
    run_git(&[CMD_REBASE_ONTO[0], name]).await?;
    Ok(format!("{MSG_REBASED_ONTO}{name}"))
}

/// User-facing explanation for a local branch that is checked out elsewhere.
pub fn branch_used_by_worktree_reason(path: &str) -> String {
    MSG_BRANCH_USED_BY_WORKTREE.replace(PH_PATH, path)
}

/// Translate raw `git branch -d` stderr into an actionable explanation.
/// Unknown failures fall back to the trimmed git message.
pub fn explain_branch_delete_error(err: &str) -> String {
    if let Some((_, tail)) = err.split_once(GIT_ERROR_USED_BY_WORKTREE) {
        let path = tail.trim().trim_matches(GIT_ERROR_QUOTE);
        return branch_used_by_worktree_reason(path);
    }
    if err.contains(GIT_ERROR_NOT_FULLY_MERGED) {
        return MSG_BRANCH_NOT_FULLY_MERGED.to_string();
    }
    err.trim().to_string()
}

async fn delete_branch_with_flag(flag: &str, name: &str) -> Result<String, String> {
    run_git(&[CMD_BRANCH_DELETE[0], flag, name])
        .await
        .map_err(|err| explain_branch_delete_error(&err))?;
    Ok(format!("{MSG_DELETED_BRANCH}{name}"))
}

pub async fn delete_branch(name: &str) -> Result<String, String> {
    delete_branch_with_flag(CMD_BRANCH_DELETE[1], name).await
}

/// Force-delete a branch (`git branch -D`), discarding unmerged commits.
/// Used after removing the worktree that held the branch.
pub async fn delete_branch_force(name: &str) -> Result<String, String> {
    delete_branch_with_flag(CMD_BRANCH_FORCE_DELETE[1], name).await
}

pub async fn delete_remote_branch(full: &str) -> Result<String, String> {
    let Some((remote, branch)) = full.split_once('/') else {
        return Err(ERR_REMOTE_BRANCH_FORMAT.to_string());
    };
    run_git(&[CMD_PUSH[0], remote, CMD_PUSH_DELETE_FLAG, branch]).await?;
    Ok(format!("{MSG_DELETED_REMOTE_BRANCH}{full}"))
}

pub async fn rename_branch(old: &str, new: &str) -> Result<String, String> {
    let new = new.trim();
    if new.is_empty() {
        return Err(ERR_EMPTY_BRANCH.to_string());
    }
    run_git(&[CMD_BRANCH_RENAME[0], CMD_BRANCH_RENAME[1], old, new]).await?;
    Ok(format!(
        "{MSG_RENAMED_BRANCH}{old}{BRANCH_RENAME_ARROW}{new}"
    ))
}

pub async fn create_tag(name: &str, rev: Option<&str>) -> Result<String, String> {
    let tag = name.trim();
    if tag.is_empty() {
        return Err(ERR_EMPTY_TAG.to_string());
    }
    let full = format!("{REF_TAGS_PREFIX}{tag}");
    run_git(&[CMD_CHECK_REF_FORMAT_TAG[0], &full])
        .await
        .map_err(|_| ERR_INVALID_TAG.to_string())?;
    let mut args = CMD_TAG.to_vec();
    args.push(tag);
    if let Some(rev) = rev {
        args.push(rev);
    }
    run_git(&args).await?;
    Ok(format!("{MSG_CREATED_TAG}{tag}"))
}

pub async fn delete_tag(name: &str) -> Result<String, String> {
    run_git(&[CMD_TAG_DELETE[0], CMD_TAG_DELETE[1], name]).await?;
    Ok(format!("{MSG_DELETED_TAG}{name}"))
}

/// Checkout a remote branch, creating a local tracking branch of the same name.
pub async fn checkout_remote_tracking(full: &str) -> Result<String, String> {
    let Some((_, local)) = full.split_once('/') else {
        return Err(ERR_REMOTE_BRANCH_FORMAT.to_string());
    };
    run_git(&[CMD_CHECKOUT_BRANCH[0], ARG_TRACK, full]).await?;
    Ok(format!("{MSG_CREATED_TRACKING_BRANCH}{local}"))
}

pub async fn checkout_tag(name: &str) -> Result<String, String> {
    let spec = format!("{TAG_CHECKOUT_PREFIX}{name}");
    run_git(&[CMD_CHECKOUT_BRANCH[0], &spec]).await?;
    Ok(format!("{MSG_CHECKED_OUT_TAG}{name}{MSG_DETACHED_HEAD}"))
}

pub async fn checkout_revision(rev: &str) -> Result<String, String> {
    run_git(&[CMD_CHECKOUT_BRANCH[0], rev]).await?;
    Ok(format!(
        "{MSG_CHECKED_OUT_REVISION}{rev}{MSG_DETACHED_HEAD}"
    ))
}

/// Create a branch starting at `base` and check it out.
pub async fn create_branch_at(name: &str, base: &str) -> Result<String, String> {
    let branch = name.trim();
    if branch.is_empty() {
        return Err(ERR_EMPTY_BRANCH.to_string());
    }
    run_git(&[
        CMD_CHECKOUT_NEW_BRANCH[0],
        CMD_CHECKOUT_NEW_BRANCH[1],
        branch,
        base,
    ])
    .await?;
    Ok(format!("{MSG_CREATED_BRANCH}{branch}"))
}

// ── Reset / undo / push variants ───────────────────────────────────────────

pub async fn reset_to(rev: &str, mode: ResetMode) -> Result<String, String> {
    let mut args = mode.args().to_vec();
    args.push(rev);
    run_git(&args).await?;
    Ok(format!(
        "{MSG_RESET_DONE}{rev}{RESET_MODE_OPEN}{}{RESET_MODE_CLOSE}",
        mode.label()
    ))
}

pub async fn undo_last_commit() -> Result<String, String> {
    let verify_ok = run_git(&[
        CMD_REV_VERIFY_REF[0],
        CMD_REV_VERIFY_REF[1],
        CMD_REV_VERIFY_REF[2],
        RESET_HEAD_PARENT,
    ])
    .await
    .is_ok();
    if !verify_ok {
        return Err(ERR_NO_PARENT_COMMIT.to_string());
    }
    let mut args = CMD_RESET_SOFT.to_vec();
    args.push(RESET_HEAD_PARENT);
    run_git(&args).await?;
    Ok(MSG_UNDID_COMMIT.to_string())
}

pub async fn push_force_lease() -> Result<String, String> {
    run_git(CMD_PUSH_FORCE_LEASE).await?;
    Ok(MSG_FORCE_PUSH_DONE.to_string())
}

pub async fn push_set_upstream(branch: &str) -> Result<String, String> {
    run_git(&[
        CMD_PUSH_SET_UPSTREAM[0],
        CMD_PUSH_SET_UPSTREAM[1],
        REMOTE_DEFAULT,
        branch,
    ])
    .await?;
    Ok(format!(
        "{MSG_PUSHED_SET_UPSTREAM}{REMOTE_DEFAULT}/{branch}"
    ))
}

// ── Commit helpers: template, history, amend ───────────────────────────────

pub async fn load_commit_template() -> Option<String> {
    let configured = run_git_quiet(CMD_CONFIG_GET_TEMPLATE)
        .await
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let path = match configured {
        Some(path) => {
            let candidate = PathBuf::from(&path);
            if candidate.is_absolute() {
                candidate
            } else {
                repo_dir().join(candidate)
            }
        }
        None => repo_dir().join(GITMESSAGE_FILE),
    };
    tokio::fs::read_to_string(path)
        .await
        .ok()
        .map(|text| text.trim_end().to_string())
        .filter(|text| !text.is_empty())
}

/// Full messages of the most recent commits, newest first (for `↑` recall).
pub async fn load_commit_history(limit: usize) -> Vec<String> {
    let limit_arg = format!("{CMD_LOG_LIMIT_FLAG}{limit}");
    let out = run_git_quiet(&[CMD_LOG_MESSAGES, limit_arg.as_str(), LOG_MESSAGES_FORMAT])
        .await
        .unwrap_or_default();
    out.split(COMMIT_MESSAGE_SEP)
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect()
}

// ── Diff-range viewers ─────────────────────────────────────────────────────

fn non_empty_diff(out: String) -> String {
    if out.trim().is_empty() {
        MSG_NO_DIFF_TO_SHOW.to_string()
    } else {
        out
    }
}

pub async fn diff_with_working_tree(hash: &str) -> Result<String, String> {
    let out = run_git(&[CMD_DIFF[0], hash]).await?;
    Ok(non_empty_diff(out))
}

pub async fn compare_with_current(hash: &str) -> Result<String, String> {
    let out = run_git(&[CMD_DIFF[0], hash, HEAD_SPEC]).await?;
    Ok(non_empty_diff(out))
}

pub async fn show_commit_diff(hash: &str) -> Result<String, String> {
    let mut args = CMD_SHOW_STAT_PATCH.to_vec();
    args.push(hash);
    let out = run_git(&args).await?;
    Ok(non_empty_diff(out))
}

/// Revert a hunk (or the selected line window) in the working tree.
pub async fn revert_hunk_patch(patch: &str, path: &str, line_mode: bool) -> Result<String, String> {
    if patch.is_empty() {
        return Err(ERR_PATCH_EMPTY.to_string());
    }
    run_git_stdin(CMD_APPLY_REVERSE_WORKTREE, patch).await?;
    Ok(if line_mode {
        format!("{MSG_REVERTED_LINE}{path}")
    } else {
        format!("{MSG_REVERTED_HUNK}{path}")
    })
}

// ── Stash files & partial apply ────────────────────────────────────────────

fn stash_spec(index: usize) -> String {
    format!("{MARKER_STASH_PREFIX}{index}}}")
}

pub async fn load_stash_files(index: usize) -> Result<Vec<CommitFileItem>, String> {
    let spec = stash_spec(index);
    let mut args = CMD_STASH_SHOW_STAT_PATCH.to_vec();
    args.push(&spec);
    let out = run_git_quiet(&args).await?;
    Ok(parse_commit_show(&out).files)
}

pub async fn stash_file_patch(index: usize, path: &str) -> Result<String, String> {
    let spec = stash_spec(index);
    let mut args = CMD_STASH_SHOW.to_vec();
    args.push(&spec);
    args.push(DIFF_PATH_SEP);
    args.push(path);
    run_git(&args).await
}

pub async fn apply_stash_file(index: usize, path: &str) -> Result<String, String> {
    let patch = stash_file_patch(index, path).await?;
    if patch.trim().is_empty() {
        return Err(ERR_PATCH_EMPTY.to_string());
    }
    run_git_stdin(CMD_APPLY_WORKTREE, &patch).await?;
    Ok(format!("{MSG_APPLIED_STASH_FILE}{path}"))
}

// ── Conflict result persistence ────────────────────────────────────────────

/// Write the resolved Result text back to the working tree and stage it.
/// When this was the last conflicted file, the pending merge / cherry-pick /
/// revert / rebase is concluded as well.
pub async fn write_conflict_result(path: &str, lines: &[String]) -> Result<String, String> {
    let mut content = lines.join("\n");
    content.push('\n');
    tokio::fs::write(repo_dir().join(path), content)
        .await
        .map_err(|e| format!("{ERR_CONFLICT_WRITE}{e}"))?;
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(MSG_CONFLICT_RESOLVED_HUNK.to_string()).await
}

/// Resolve every conflict block in `path` by keeping both sides and stage it.
pub async fn accept_conflict_both(path: &str) -> Result<String, String> {
    let content = tokio::fs::read_to_string(repo_dir().join(path))
        .await
        .map_err(|e| format!("{ERR_READ_FILE}{path}': {e}"))?;
    let lines = text_lines(&content);
    let resolved = resolve_all_conflict_hunks(&lines, ConflictChoice::Both);
    write_conflict_result(path, &resolved).await
}

/// Whether a failed git operation stopped because it produced merge conflicts.
pub fn is_conflict_error(err: &str) -> bool {
    GIT_CONFLICT_ERROR_MARKERS
        .iter()
        .any(|marker| err.contains(marker))
}

// ── Multi-repo status, fetch-all & pull-all ─────────────────────────────────

fn repo_display_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(path)
        .to_string()
}

fn parse_ahead_behind(output: &str) -> (usize, usize) {
    let mut parts = output.split_whitespace();
    let ahead = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let behind = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (ahead, behind)
}

async fn load_repo_status(path: &str) -> RepoStatus {
    let dir = Path::new(path);
    let name = repo_display_name(path);
    let status = run_git_in_quiet(dir, CMD_STATUS).await;
    match status {
        Err(err) => RepoStatus {
            path: path.to_string(),
            name,
            branch: String::new(),
            ahead: 0,
            behind: 0,
            dirty: false,
            error: Some(err),
        },
        Ok(status_out) => {
            let branch = run_git_in_quiet(dir, CMD_HEAD_BRANCH)
                .await
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let dirty = !status_out.trim().is_empty();
            let range = format!("{HEAD_SPEC}{RANGE_THREE_DOTS}{UPSTREAM_SPEC}");
            let mut args = CMD_REV_LIST_AHEAD.to_vec();
            args.push(&range);
            let (ahead, behind) = run_git_in_quiet(dir, &args)
                .await
                .map(|out| parse_ahead_behind(&out))
                .unwrap_or((0, 0));
            RepoStatus {
                path: path.to_string(),
                name,
                branch,
                ahead,
                behind,
                dirty,
                error: None,
            }
        }
    }
}

pub async fn load_repo_statuses(repos: &[String]) -> Vec<RepoStatus> {
    let mut out = Vec::with_capacity(repos.len());
    for path in repos {
        out.push(load_repo_status(path).await);
    }
    out
}

fn repo_batch_result(ok: Vec<String>, failed: Vec<String>, prefix: &str) -> String {
    if ok.is_empty() && failed.is_empty() {
        return format!("{prefix}{}", MSG_REPO_STATUS_ERROR);
    }
    let mut message = format!("{prefix}{}", ok.join(REPO_LIST_SEP));
    if !failed.is_empty() {
        message.push_str(&format!(
            "{MSG_FETCHED_REPOS_FAILURES}{}{REPO_RESULT_CLOSE}",
            failed.join(REPO_LIST_SEP)
        ));
    }
    message
}

pub async fn fetch_repos(repos: &[String]) -> Result<String, String> {
    let mut ok = Vec::new();
    let mut failed = Vec::new();
    for path in repos {
        let name = repo_display_name(path);
        match run_git_in(Path::new(path), CMD_FETCH).await {
            Ok(_) => ok.push(name),
            Err(_) => failed.push(name),
        }
    }
    Ok(repo_batch_result(ok, failed, MSG_FETCHED_REPOS_PREFIX))
}

pub async fn pull_repos(repos: &[String]) -> Result<String, String> {
    let mut ok = Vec::new();
    let mut failed = Vec::new();
    for path in repos {
        let name = repo_display_name(path);
        match run_git_in_with(Path::new(path), CMD_PULL, false).await {
            Ok(_) => ok.push(name),
            Err(_) => failed.push(name),
        }
    }
    Ok(repo_batch_result(ok, failed, MSG_PULLED_REPOS_PREFIX))
}

// ── AI context builders ────────────────────────────────────────────────────

pub async fn ai_explain_context(hash: Option<&str>) -> Result<String, String> {
    match hash {
        Some(hash) => show_commit_diff(hash).await,
        None => ai_context_diff().await,
    }
}

pub async fn ai_pr_context() -> Result<String, String> {
    let mut base: Option<&str> = None;
    for candidate in AI_BRANCH_BASES {
        let verify = run_git(&[
            CMD_REV_VERIFY_REF[0],
            CMD_REV_VERIFY_REF[1],
            CMD_REV_VERIFY_REF[2],
            candidate,
        ])
        .await;
        if verify.is_ok() {
            base = Some(candidate);
            break;
        }
    }
    let Some(base) = base else {
        return Err(ERR_NO_AI_CHANGES.to_string());
    };
    let range = format!("{base}{RANGE_THREE_DOTS}{HEAD_SPEC}");
    let log = run_git(&[CMD_LOG_ONELINE[0], CMD_LOG_ONELINE[1], &range])
        .await
        .unwrap_or_default();
    let stat = run_git(&[CMD_DIFF_STAT[0], CMD_DIFF_STAT[1], &range])
        .await
        .unwrap_or_default();
    if log.trim().is_empty() && stat.trim().is_empty() {
        return Err(ERR_NO_AI_CHANGES.to_string());
    }
    Ok(format!("{log}\n{stat}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    static REPO_DIR_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock_repo_dir_test() -> std::sync::MutexGuard<'static, ()> {
        REPO_DIR_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    const TEST_REPO_EMAIL: &str = "test@example.com";
    const TEST_REPO_USER: &str = "Tester";
    const TEST_CONFLICT_FILE: &str = "conflict.txt";
    const TEST_BASE_CONTENT: &str = "base\n";
    const TEST_MAIN_CONTENT: &str = "main side\n";
    const TEST_FEAT_CONTENT: &str = "feat side\n";
    const TEST_RESOLVED_CONTENT: &str = "resolved";
    const TEST_MAIN_BRANCH: &str = "main";
    const TEST_FEAT_BRANCH: &str = "feat";
    const TEST_BASE_MSG: &str = "base";
    const TEST_MAIN_MSG: &str = "main change";
    const TEST_FEAT_MSG: &str = "feat change";

    fn run_test_git(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new(GIT_BIN)
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init_conflicted_repo(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xdeck_git_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        run_test_git(&dir, &["init", "-q"]);
        run_test_git(&dir, &["config", "user.email", TEST_REPO_EMAIL]);
        run_test_git(&dir, &["config", "user.name", TEST_REPO_USER]);
        run_test_git(&dir, &["config", "commit.gpgsign", "false"]);
        std::fs::write(dir.join(TEST_CONFLICT_FILE), TEST_BASE_CONTENT).unwrap();
        run_test_git(&dir, &["add", TEST_CONFLICT_FILE]);
        run_test_git(&dir, &["commit", "-q", "-m", TEST_BASE_MSG]);
        run_test_git(&dir, &["branch", "-M", TEST_MAIN_BRANCH]);
        run_test_git(&dir, &["checkout", "-q", "-b", TEST_FEAT_BRANCH]);
        std::fs::write(dir.join(TEST_CONFLICT_FILE), TEST_FEAT_CONTENT).unwrap();
        run_test_git(&dir, &["commit", "-q", "-am", TEST_FEAT_MSG]);
        run_test_git(&dir, &["checkout", "-q", TEST_MAIN_BRANCH]);
        std::fs::write(dir.join(TEST_CONFLICT_FILE), TEST_MAIN_CONTENT).unwrap();
        run_test_git(&dir, &["commit", "-q", "-am", TEST_MAIN_MSG]);
        dir
    }

    #[test]
    fn test_pending_operation_kind_priority() {
        assert_eq!(
            pending_operation_kind(true, true, true, true),
            Some(FILE_MERGE_HEAD)
        );
        assert_eq!(
            pending_operation_kind(false, true, true, true),
            Some(FILE_CHERRY_PICK_HEAD)
        );
        assert_eq!(
            pending_operation_kind(false, false, true, true),
            Some(FILE_REVERT_HEAD)
        );
        assert_eq!(
            pending_operation_kind(false, false, false, true),
            Some(FILE_REBASE_MERGE)
        );
        assert_eq!(pending_operation_kind(false, false, false, false), None);
    }

    #[test]
    fn test_write_conflict_result_concludes_merge() {
        let _guard = lock_repo_dir_test();
        let dir = init_conflicted_repo("merge_conclude");
        let original = repo_dir();
        set_repo_dir(dir.clone());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let err = merge_ref(TEST_FEAT_BRANCH)
                .await
                .expect_err("merge must conflict");
            assert!(is_conflict_error(&err), "unexpected error: {err}");
            let merge_head = dir.join(".git").join(FILE_MERGE_HEAD);
            assert!(merge_head.exists(), "merge must be left in progress");
            let message =
                write_conflict_result(TEST_CONFLICT_FILE, &[TEST_RESOLVED_CONTENT.to_string()])
                    .await
                    .expect("resolving last conflict concludes the merge");
            assert!(message.contains(MSG_MERGE_CONCLUDED), "got: {message}");
            assert!(!merge_head.exists(), "MERGE_HEAD must be cleared");
        });
        set_repo_dir(original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_merge_ref_concludes_pending_merge_before_merging() {
        let _guard = lock_repo_dir_test();
        let dir = init_conflicted_repo("merge_recover");
        let original = repo_dir();
        set_repo_dir(dir.clone());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let err = merge_ref(TEST_FEAT_BRANCH)
                .await
                .expect_err("merge must conflict");
            assert!(is_conflict_error(&err));
            // Resolve and stage manually, leaving the merge unfinished.
            std::fs::write(
                dir.join(TEST_CONFLICT_FILE),
                format!("{TEST_RESOLVED_CONTENT}\n"),
            )
            .unwrap();
            run_test_git(&dir, &["add", TEST_CONFLICT_FILE]);
            let merge_head = dir.join(".git").join(FILE_MERGE_HEAD);
            assert!(merge_head.exists());
            let message = merge_ref(TEST_FEAT_BRANCH)
                .await
                .expect("pending merge is concluded first");
            assert!(
                message.starts_with(MSG_MERGE_CONCLUDED) && message.contains(MSG_MERGED),
                "got: {message}"
            );
            assert!(!merge_head.exists(), "MERGE_HEAD must be cleared");
        });
        set_repo_dir(original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_parse_porcelain_status() {
        let raw = " M src/main.rs\nA  src/new.rs\n?? untracked.txt\nR  old.rs -> new.rs\n";
        let items = parse_porcelain_status(raw);
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].path, "src/main.rs");
        assert!(!items[0].is_staged());
        assert!(items[1].is_staged());
        assert!(items[2].is_untracked());
        assert_eq!(items[3].path, "new.rs");
    }

    #[test]
    fn test_parse_branches() {
        let raw = "  dev\n* main\n  feat/git\n";
        let branches = parse_branches(raw);
        assert_eq!(branches.len(), 3);
        assert!(branches[1].is_current);
        assert_eq!(branches[1].name, "main");
    }

    #[test]
    fn test_parse_commits() {
        let raw = "abc1234\tJasper\t2 hours ago\tfeat: add git module\n";
        let commits = parse_commits(raw);
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].hash, "abc1234");
        assert_eq!(commits[0].subject, "feat: add git module");
    }

    #[test]
    fn test_parse_commit_show_splits_files_and_status() {
        let raw = "\
commit abc1234
Author: Jasper <a@b.c>
Date:   today

    feat: demo

 src/main.rs | 3 ++-
 src/new.rs  | 2 ++
 src/old.rs  | 1 -
 3 files changed

diff --git a/src/main.rs b/src/main.rs
index 111..222 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1 +1 @@
-old
+new
diff --git a/src/new.rs b/src/new.rs
new file mode 100644
index 000..333
--- /dev/null
+++ b/src/new.rs
@@ -0,0 +1 @@
+hello
diff --git a/src/old.rs b/src/old.rs
deleted file mode 100644
index 444..000
--- a/src/old.rs
+++ /dev/null
@@ -1 +0,0 @@
-bye
diff --git a/src/from.rs b/src/to.rs
similarity index 90%
rename from src/from.rs
rename to src/to.rs
--- a/src/from.rs
+++ b/src/to.rs
@@ -1 +1 @@
-a
+b
";
        let detail = parse_commit_show(raw);
        assert_eq!(detail.meta.hash, "abc1234");
        assert_eq!(detail.meta.author, "Jasper");
        assert_eq!(detail.meta.date, "today");
        assert_eq!(detail.meta.message, "feat: demo");
        assert_eq!(detail.files.len(), 4);
        assert_eq!(detail.files[0].path, "src/main.rs");
        assert_eq!(detail.files[0].status, COMMIT_STATUS_MODIFIED);
        assert!(detail.files[0].patch.starts_with(CMP_MARKER_DIFF_GIT));
        assert!(detail.files[0].patch.contains("+new"));
        assert_eq!(detail.files[1].path, "src/new.rs");
        assert_eq!(detail.files[1].status, COMMIT_STATUS_ADDED);
        assert_eq!(detail.files[2].path, "src/old.rs");
        assert_eq!(detail.files[2].status, COMMIT_STATUS_DELETED);
        assert_eq!(detail.files[3].path, "src/to.rs");
        assert_eq!(detail.files[3].status, COMMIT_STATUS_RENAMED);
        assert!(!detail.files[3].patch.contains("--- a/src/main.rs"));
    }

    #[test]
    fn test_parse_stashes() {
        let raw = "stash@{0}: WIP on main: abc1234 fix bug\nstash@{1}: On feature: wip\n";
        let stashes = parse_stashes(raw);
        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[0].index, 0);
        assert_eq!(stashes[0].message, "WIP on main: abc1234 fix bug");
        assert_eq!(stashes[1].index, 1);
    }

    #[test]
    fn test_is_conflicted() {
        let raw = "UU both.rs\nAA added.rs\nDD deleted.rs\n M normal.rs\n?? new.rs\n";
        let items = parse_porcelain_status(raw);
        assert!(items[0].is_conflicted());
        assert!(items[1].is_conflicted());
        assert!(items[2].is_conflicted());
        assert!(!items[3].is_conflicted());
        assert!(!items[4].is_conflicted());
    }

    #[test]
    fn test_repo_dir_switch() {
        let _guard = lock_repo_dir_test();
        let original = repo_dir();
        set_repo_dir(PathBuf::from("/tmp/example-repo"));
        assert_eq!(repo_dir(), PathBuf::from("/tmp/example-repo"));
        set_repo_dir(original);
    }

    #[test]
    fn test_parse_branch_refs_groups_and_tracking() {
        let local = "*\0main\0origin/main\0[ahead 2, behind 1]\0refs/heads/main\n \
                     \0feat/x\0\0\0refs/heads/feat/x\n \0old\0origin/old\0[gone]\0refs/heads/old\n";
        let remote = "origin/main\0\norigin/HEAD\0refs/remotes/origin/main\norigin/feat\0\n\
                      origin/dependabot/npm_and_yarn/foo-1\0\n\
                      github/dependabot/github_actions/actions/checkout-5\0\n";
        let tags = "v1.0.0\nv0.9\n";
        let refs = parse_branch_refs(local, remote, tags);
        assert_eq!(refs.len(), 7);
        assert!(refs[0].is_current);
        assert_eq!(refs[0].upstream, "origin/main");
        assert_eq!((refs[0].ahead, refs[0].behind), (2, 1));
        assert_eq!(refs[1].kind, BranchKind::Local);
        assert_eq!(refs[1].name, "feat/x");
        assert!(refs[2].gone);
        assert_eq!(refs[3].kind, BranchKind::Remote);
        assert_eq!(refs[3].name, "origin/main");
        assert_eq!(refs[4].kind, BranchKind::Remote);
        assert_eq!(refs[4].name, "origin/feat");
        assert!(!refs.iter().any(|b| b.name == "origin/HEAD"));
        assert!(
            !refs.iter().any(|b| b.name.contains("dependabot")),
            "dependabot remote branches should be hidden"
        );
        assert_eq!(refs[5].kind, BranchKind::Tag);
        assert_eq!(refs[5].name, "v1.0.0");
        assert_eq!(refs[6].name, "v0.9");
    }

    #[test]
    fn test_parse_reflog_entries() {
        let raw = "abc1234\x1fjasper\x1f2 hours ago\x1fHEAD@{0}\x1fcommit: demo\n";
        let entries = parse_reflog(raw);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].hash, "abc1234");
        assert_eq!(entries[0].subject, "commit: demo");
        assert!(entries[0].date.contains("HEAD@{0}"));
    }

    #[test]
    fn test_format_elapsed_buckets() {
        assert_eq!(format_elapsed(10), FETCH_JUST_NOW);
        assert_eq!(format_elapsed(5 * FETCH_MINUTE_SECS), "5m ago");
        assert_eq!(format_elapsed(3 * FETCH_HOUR_SECS), "3h ago");
        assert_eq!(format_elapsed(2 * FETCH_DAY_SECS), "2d ago");
    }

    #[test]
    fn test_parse_ahead_behind() {
        assert_eq!(parse_ahead_behind("3\t1\n"), (3, 1));
        assert_eq!(parse_ahead_behind("bad"), (0, 0));
    }

    #[test]
    fn test_pull_and_push_preview_commands() {
        assert_eq!(cli_trace::format_command(GIT_BIN, CMD_PULL), "git pull");
        assert_eq!(cli_trace::format_command(GIT_BIN, CMD_PUSH), "git push");
    }

    const TEST_REMOTE_SSH_URL: &str = "git@gitlab.com:group/repo.git";
    const TEST_REMOTE_HTTPS_URL: &str = "https://github.com/group/repo.git";
    const TEST_REMOTE_HTTP_URL: &str = "http://git.internal/group/repo.git";
    const TEST_REMOTE_SSH_SCHEME_URL: &str = "ssh://git@example.com/group/repo.git";
    const TEST_REMOTE_GIT_URL: &str = "git://example.com/group/repo.git";
    const TEST_REMOTE_FILE_URL: &str = "file:///srv/git/repo.git";
    const TEST_REMOTE_OTHER_URL: &str = "/srv/git/repo.git";
    const TEST_REMOTE_PUSH_URL: &str = "ssh://git@example.com/group/repo.git";
    const TEST_REMOTES_OUTPUT: &str = "origin\tgit@gitlab.com:group/repo.git (fetch)\norigin\tgit@gitlab.com:group/repo.git (push)\nmirror\thttps://github.com/group/repo.git (fetch)\nmirror\tssh://git@example.com/group/repo.git (push)\n";

    #[test]
    fn test_parse_remotes_keeps_distinct_push_url() {
        let remotes = parse_remotes(TEST_REMOTES_OUTPUT);
        assert_eq!(remotes.len(), 2);
        assert_eq!(remotes[0].name, "origin");
        assert_eq!(remotes[0].url, TEST_REMOTE_SSH_URL);
        assert_eq!(remotes[0].push_url, None);
        assert_eq!(remotes[1].name, "mirror");
        assert_eq!(remotes[1].url, TEST_REMOTE_HTTPS_URL);
        assert_eq!(remotes[1].push_url.as_deref(), Some(TEST_REMOTE_PUSH_URL));
    }

    #[test]
    fn test_remote_for_branch_matches_longest_remote_name() {
        let remotes = vec![
            GitRemoteItem {
                name: "origin".to_string(),
                url: TEST_REMOTE_SSH_URL.to_string(),
                push_url: None,
            },
            GitRemoteItem {
                name: "upstream".to_string(),
                url: TEST_REMOTE_HTTPS_URL.to_string(),
                push_url: None,
            },
        ];
        assert_eq!(
            remote_for_branch(&remotes, "origin/main").map(|r| r.name.as_str()),
            Some("origin")
        );
        assert_eq!(
            remote_for_branch(&remotes, "upstream/release").map(|r| r.name.as_str()),
            Some("upstream")
        );
        assert_eq!(remote_for_branch(&remotes, "local-only"), None);
    }

    #[test]
    fn test_remote_protocol_labels() {
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_SSH_URL),
            REMOTE_PROTOCOL_SSH
        );
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_SSH_SCHEME_URL),
            REMOTE_PROTOCOL_SSH
        );
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_HTTPS_URL),
            REMOTE_PROTOCOL_HTTPS
        );
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_HTTP_URL),
            REMOTE_PROTOCOL_HTTP
        );
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_GIT_URL),
            REMOTE_PROTOCOL_GIT
        );
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_FILE_URL),
            REMOTE_PROTOCOL_LOCAL
        );
        assert_eq!(
            remote_protocol_label(TEST_REMOTE_OTHER_URL),
            REMOTE_PROTOCOL_OTHER
        );
    }

    const TEST_GIT_INIT_ARGS: &[&str] = &["init", "-q"];
    const TEST_STARTUP_REPO: &str = "/repo/startup";
    const TEST_OTHER_REPO: &str = "/repo/other";
    const TEST_MISSING_SAVED_REPO: &str = "/nonexistent/xdeck-saved-repo";

    #[test]
    fn test_initial_repo_dir_prefers_startup_repo() {
        let startup = PathBuf::from(TEST_STARTUP_REPO);
        assert_eq!(
            initial_repo_dir(Some(startup.clone()), Some(TEST_OTHER_REPO)),
            Some(startup)
        );
    }

    #[test]
    fn test_initial_repo_dir_falls_back_to_valid_saved_repo() {
        assert_eq!(initial_repo_dir(None, Some(TEST_MISSING_SAVED_REPO)), None);
        let dir =
            std::env::temp_dir().join(format!("xdeck_git_initial_repo_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let status = std::process::Command::new(GIT_BIN)
            .current_dir(&dir)
            .args(TEST_GIT_INIT_ARGS)
            .status()
            .unwrap();
        assert!(status.success());
        let saved = dir.to_string_lossy().to_string();
        assert_eq!(initial_repo_dir(None, Some(&saved)), Some(dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_append_gitignore_creates_appends_and_rejects_duplicates() {
        let dir = std::env::temp_dir().join(format!("xdeck_git_gitignore_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let msg = append_gitignore(&dir, "foo.txt").await.unwrap();
        assert_eq!(msg, format!("{MSG_GITIGNORE_ADDED}foo.txt"));
        assert_eq!(
            std::fs::read_to_string(dir.join(GITIGNORE_FILE)).unwrap(),
            "foo.txt\n"
        );

        std::fs::write(dir.join(GITIGNORE_FILE), "foo.txt").unwrap();
        append_gitignore(&dir, "dir/").await.unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(GITIGNORE_FILE)).unwrap(),
            "foo.txt\ndir/\n"
        );

        let err = append_gitignore(&dir, "dir/").await.unwrap_err();
        assert_eq!(err, format!("{MSG_GITIGNORE_EXISTS}dir/"));
        let err = append_gitignore(&dir, "  ").await.unwrap_err();
        assert_eq!(err, ERR_NO_FILE_SELECTED);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_explain_branch_delete_error_translates_common_failures() {
        let used = "error: cannot delete branch 'git-lab-hotfix-branch' used by worktree at '/Users/jasper/code/git-lab-hotfix'\n";
        assert_eq!(
            explain_branch_delete_error(used),
            branch_used_by_worktree_reason("/Users/jasper/code/git-lab-hotfix")
        );
        let unmerged = "error: The branch 'feat' is not fully merged.\nIf you are sure you want to delete it, run 'git branch -D feat'.";
        assert_eq!(
            explain_branch_delete_error(unmerged),
            MSG_BRANCH_NOT_FULLY_MERGED
        );
        assert_eq!(explain_branch_delete_error("fatal: boom\n"), "fatal: boom");
    }

    #[test]
    fn test_is_conflict_error_recognizes_merge_and_rebase_output() {
        let merge = "Auto-merging a.txt\nCONFLICT (content): Merge conflict in a.txt\nAutomatic merge failed; fix conflicts and then commit the result.";
        assert!(is_conflict_error(merge));
        assert!(is_conflict_error("error: could not apply 7c34fa9... feat"));
        assert!(is_conflict_error(
            "hint: Resolve all conflicts manually, mark them as resolved with"
        ));
        assert!(!is_conflict_error("fatal: not something we can merge"));
    }

    #[test]
    fn test_auth_failure_details_extracts_remote_and_hint() {
        let raw =
            "fatal: could not read Username for 'https://gitlab.com': terminal prompts disabled";
        let (subject, reason) = auth_failure_details(raw).expect("auth failure");
        assert_eq!(subject, "https://gitlab.com");
        assert!(reason.contains("https://gitlab.com"));
        assert!(reason.contains(raw));
        assert!(auth_failure_details("fatal: not a git repository").is_none());
        let (subject, reason) = auth_failure_details("Permission denied (publickey).").unwrap();
        assert_eq!(subject, MSG_AUTH_SUBJECT);
        assert!(reason.contains(MSG_AUTH_HINT));
    }

    #[test]
    fn test_worktree_remove_args_force_twice() {
        let args = worktree_remove_args("/tmp/wt");
        assert_eq!(&args[..2], CMD_WORKTREE_REMOVE);
        assert_eq!(args.iter().filter(|a| **a == ARG_FORCE).count(), 2);
        assert_eq!(args.last().copied(), Some("/tmp/wt"));
    }

    #[test]
    fn test_log_ref_args_pick_local_or_remote_refs() {
        let local = log_ref_args(&LogScope::All, LogRefSide::Local);
        assert_eq!(
            local,
            vec![ARG_EXCLUDE_REMOTES.to_string(), ARG_ALL.to_string()]
        );

        let remote = log_ref_args(&LogScope::All, LogRefSide::Remote);
        assert_eq!(remote, vec![ARG_REMOTES.to_string()]);

        assert!(log_ref_args(&LogScope::CurrentBranch, LogRefSide::Remote).is_empty());
        assert!(log_ref_args(&LogScope::Reflog, LogRefSide::Local).is_empty());
    }
}
