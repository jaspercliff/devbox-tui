use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tokio::process::Command;

use super::{
    blame::{BlameLine, parse_blame_porcelain},
    constants::*,
    editor::{message_editor_command, sequence_editor_command},
    graph::{GraphRow, parse_graph_log},
    hunk::{DiffFile, parse_diff_files},
    rebase::{RebaseTodoItem, encode_editor_queue, parse_todo_log, render_todo_script},
    worktree::{WorktreeItem, parse_worktree_list},
};

static REPO_DIR: OnceLock<Mutex<PathBuf>> = OnceLock::new();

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
        .output();
    output.is_ok_and(|o| o.status.success())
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitBranchItem {
    pub name: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCommitItem {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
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
    pub commits: Vec<GitCommitItem>,
    pub graph: Vec<GraphRow>,
    pub worktrees: Vec<WorktreeItem>,
    pub stashes: Vec<GitStashItem>,
    pub merge_in_progress: bool,
    pub rebase_in_progress: bool,
    pub cherry_pick_in_progress: bool,
    pub revert_in_progress: bool,
}

async fn run_git(args: &[&str]) -> Result<String, String> {
    run_git_in(&repo_dir(), args).await
}

async fn run_git_in(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(GIT_BIN)
        .current_dir(dir)
        .args(args)
        .output()
        .await
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    finish_output(out)
}

async fn run_git_stdin(args: &[&str], input: &str) -> Result<String, String> {
    use tokio::io::AsyncWriteExt;
    let mut child = Command::new(GIT_BIN)
        .current_dir(repo_dir())
        .args(args)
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
    let mut cmd = Command::new(GIT_BIN);
    cmd.current_dir(repo_dir()).args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd
        .output()
        .await
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    finish_output(out)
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
                Some(GitBranchItem {
                    name: rest.trim().to_string(),
                    is_current: true,
                })
            } else {
                Some(GitBranchItem {
                    name: trimmed.to_string(),
                    is_current: false,
                })
            }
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
    let top = run_git(CMD_TOPLEVEL).await?;
    let top = top.trim();
    let top_path = PathBuf::from(top);
    let repo_name = top_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(DEFAULT_REPO_NAME)
        .to_string();

    let branch = run_git(CMD_HEAD_BRANCH)
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| DEFAULT_BRANCH.to_string());

    let status_out = run_git(CMD_STATUS).await?;
    let files = parse_porcelain_status(&status_out);

    let branch_out = run_git(CMD_BRANCH_LIST).await.unwrap_or_default();
    let branches = parse_branches(&branch_out);

    let log_out = run_git(CMD_LOG).await.unwrap_or_default();
    let commits = parse_commits(&log_out);

    let graph_out = run_git(CMD_GRAPH_LOG).await.unwrap_or_default();
    let graph = parse_graph_log(&graph_out);

    let worktree_out = run_git(CMD_WORKTREE_LIST).await.unwrap_or_default();
    let worktrees = parse_worktree_list(&worktree_out, top);

    let stash_out = run_git(CMD_STASH_LIST).await.unwrap_or_default();
    let stashes = parse_stashes(&stash_out);

    let git_dir = run_git(CMD_GIT_DIR)
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| DEFAULT_GIT_DIR.to_string());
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
        commits,
        graph,
        worktrees,
        stashes,
        merge_in_progress,
        rebase_in_progress,
        cherry_pick_in_progress,
        revert_in_progress,
    })
}

pub async fn load_file_diff(path: &str, staged: bool, untracked: bool) -> Result<String, String> {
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

    let mut args = if staged {
        CMD_FILE_DIFF_CACHED.to_vec()
    } else {
        CMD_FILE_DIFF.to_vec()
    };
    args.push(path);
    let diff = run_git(&args).await?;
    if diff.trim().is_empty() {
        let mut cached = CMD_FILE_DIFF_CACHED.to_vec();
        cached.push(path);
        let cached_diff = run_git(&cached).await?;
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
    let text = run_git(&args).await?;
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

pub async fn load_commit_show(hash: &str) -> Result<String, String> {
    let mut args = CMD_SHOW_COMMIT.to_vec();
    args.push(hash);
    run_git(&args).await
}

pub async fn load_blame(path: &str) -> Result<Vec<BlameLine>, String> {
    let mut args = CMD_BLAME.to_vec();
    args.push(path);
    let out = run_git(&args).await?;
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

pub async fn stage_all() -> Result<String, String> {
    run_git(CMD_ADD_ALL).await?;
    Ok(MSG_STAGED_ALL.to_string())
}

pub async fn unstage_all() -> Result<String, String> {
    run_git(CMD_RESET_ALL).await?;
    Ok(MSG_UNSTAGED_ALL.to_string())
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
    let msg = message.trim();
    if msg.is_empty() {
        return Err(ERR_EMPTY_COMMIT.to_string());
    }
    run_git(&[CMD_COMMIT[0], CMD_COMMIT[1], msg]).await?;
    Ok(format!("{MSG_COMMITTED}{msg}"))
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

pub async fn push_stash(message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        run_git(CMD_STASH_PUSH).await?;
        Ok(MSG_STASHED.to_string())
    } else {
        run_git(&[CMD_STASH_PUSH[0], CMD_STASH_PUSH[1], ARG_STASH_MESSAGE, msg]).await?;
        Ok(format!("{MSG_STASHED_WITH_MSG}{msg}"))
    }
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
    Ok(format!("{MSG_RESOLVED_OURS}{path}"))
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
    Ok(format!("{MSG_RESOLVED_THEIRS}{path}"))
}

pub async fn mark_resolved(path: &str) -> Result<String, String> {
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    Ok(format!("{MSG_MARKED_RESOLVED}{path}"))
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
    let ancestor = Command::new(GIT_BIN)
        .current_dir(repo_dir())
        .args(CMD_IS_ANCESTOR)
        .args([hash, HEAD_SPEC])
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

pub async fn remove_worktree(path: &str) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err(ERR_EMPTY_PATH.to_string());
    }
    let mut args = CMD_WORKTREE_REMOVE.to_vec();
    args.push(path);
    run_git(&args).await?;
    Ok(format!("{MSG_WORKTREE_REMOVED}{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let original = repo_dir();
        set_repo_dir(PathBuf::from("/tmp/example-repo"));
        assert_eq!(repo_dir(), PathBuf::from("/tmp/example-repo"));
        set_repo_dir(original);
    }
}
