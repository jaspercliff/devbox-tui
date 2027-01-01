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

mod commands;
mod parse;

pub(crate) use commands::*;
pub(crate) use parse::*;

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
