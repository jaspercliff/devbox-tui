use tokio::process::Command;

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
    pub stashes: Vec<GitStashItem>,
    pub merge_in_progress: bool,
    pub rebase_in_progress: bool,
}

async fn run_git(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .output()
        .await
        .map_err(|e| format!("Failed to run git: {e}"))?;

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
            if bytes.len() < 4 {
                return None;
            }
            let index_status = bytes[0] as char;
            let worktree_status = bytes[1] as char;
            let raw_path = &line[3..];
            let path = if let Some((_, new_path)) = raw_path.split_once(" -> ") {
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
            if let Some(rest) = trimmed.strip_prefix("* ") {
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
                .strip_prefix("stash@{")?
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

pub async fn load_snapshot() -> Result<GitSnapshot, String> {
    let top = run_git(&["rev-parse", "--show-toplevel"]).await?;
    let repo_name = std::path::Path::new(top.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("repo")
        .to_string();

    let branch = run_git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "HEAD".to_string());

    let status_out = run_git(&["status", "--porcelain=v1", "-uall"]).await?;
    let files = parse_porcelain_status(&status_out);

    let branch_out = run_git(&["branch"]).await.unwrap_or_default();
    let branches = parse_branches(&branch_out);

    let log_out = run_git(&["log", "-n", "50", "--pretty=format:%h\t%an\t%ar\t%s"])
        .await
        .unwrap_or_default();
    let commits = parse_commits(&log_out);

    let stash_out = run_git(&["stash", "list", "--pretty=format:stash@{%gd}: %gs"])
        .await
        .unwrap_or_default();
    let stashes = parse_stashes(&stash_out);

    let git_dir = run_git(&["rev-parse", "--git-dir"])
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| ".git".to_string());
    let merge_in_progress = tokio::fs::metadata(format!("{git_dir}/MERGE_HEAD"))
        .await
        .is_ok();
    let rebase_in_progress = tokio::fs::metadata(format!("{git_dir}/rebase-merge"))
        .await
        .is_ok()
        || tokio::fs::metadata(format!("{git_dir}/rebase-apply"))
            .await
            .is_ok();

    Ok(GitSnapshot {
        repo_name,
        branch,
        files,
        branches,
        commits,
        stashes,
        merge_in_progress,
        rebase_in_progress,
    })
}

pub async fn load_file_diff(path: &str, staged: bool, untracked: bool) -> Result<String, String> {
    if untracked {
        let content = tokio::fs::read_to_string(path)
            .await
            .map_err(|e| format!("Cannot read '{path}': {e}"))?;
        let mut out = format!("--- /dev/null\n+++ b/{path}\n");
        for line in content.lines().take(500) {
            out.push('+');
            out.push_str(line);
            out.push('\n');
        }
        return Ok(out);
    }

    let args: Vec<&str> = if staged {
        vec!["diff", "--cached", "--", path]
    } else {
        vec!["diff", "--", path]
    };
    let diff = run_git(&args).await?;
    if diff.trim().is_empty() {
        // Fallback to cached if worktree diff is empty
        let cached = run_git(&["diff", "--cached", "--", path]).await?;
        if !cached.trim().is_empty() {
            return Ok(cached);
        }
        Ok("(no diff)".to_string())
    } else {
        Ok(diff)
    }
}

pub async fn load_commit_show(hash: &str) -> Result<String, String> {
    run_git(&["show", "--stat", "--patch", hash]).await
}

pub async fn toggle_stage(path: &str, currently_staged: bool) -> Result<String, String> {
    if currently_staged {
        run_git(&["reset", "HEAD", "--", path]).await?;
        Ok(format!("Unstaged {path}"))
    } else {
        run_git(&["add", "--", path]).await?;
        Ok(format!("Staged {path}"))
    }
}

pub async fn stage_all() -> Result<String, String> {
    run_git(&["add", "-A"]).await?;
    Ok("Staged all changes".to_string())
}

pub async fn unstage_all() -> Result<String, String> {
    run_git(&["reset"]).await?;
    Ok("Unstaged all changes".to_string())
}

pub async fn discard_file(path: &str, untracked: bool) -> Result<String, String> {
    if untracked {
        run_git(&["clean", "-f", "--", path]).await?;
    } else {
        run_git(&["checkout", "--", path]).await?;
    }
    Ok(format!("Discarded {path}"))
}

pub async fn commit(message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err("Commit message cannot be empty".to_string());
    }
    run_git(&["commit", "-m", msg]).await?;
    Ok(format!("Committed: {msg}"))
}

pub async fn checkout_branch(name: &str) -> Result<String, String> {
    run_git(&["checkout", name]).await?;
    Ok(format!("Switched to branch {name}"))
}

pub async fn create_branch(name: &str) -> Result<String, String> {
    let branch = name.trim();
    if branch.is_empty() {
        return Err("Branch name cannot be empty".to_string());
    }
    run_git(&["checkout", "-b", branch]).await?;
    Ok(format!("Created and switched to branch {branch}"))
}

pub async fn pull() -> Result<String, String> {
    let out = run_git(&["pull"]).await?;
    Ok(if out.trim().is_empty() {
        "Pulled latest changes".to_string()
    } else {
        out.lines().next().unwrap_or("Pull complete").to_string()
    })
}

pub async fn push() -> Result<String, String> {
    let _ = run_git(&["push"]).await?;
    Ok("Pushed to remote".to_string())
}

pub async fn push_stash(message: &str) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        run_git(&["stash", "push"]).await?;
        Ok("Stashed changes".to_string())
    } else {
        run_git(&["stash", "push", "-m", msg]).await?;
        Ok(format!("Stashed: {msg}"))
    }
}

pub async fn apply_stash(index: usize) -> Result<String, String> {
    run_git(&["stash", "apply", &format!("stash@{{{index}}}")]).await?;
    Ok(format!("Applied stash@{{{index}}}"))
}

pub async fn pop_stash(index: usize) -> Result<String, String> {
    run_git(&["stash", "pop", &format!("stash@{{{index}}}")]).await?;
    Ok(format!("Popped stash@{{{index}}}"))
}

pub async fn drop_stash(index: usize) -> Result<String, String> {
    run_git(&["stash", "drop", &format!("stash@{{{index}}}")]).await?;
    Ok(format!("Dropped stash@{{{index}}}"))
}

pub async fn stash_show(index: usize) -> Result<String, String> {
    run_git(&["stash", "show", "-p", &format!("stash@{{{index}}}")]).await
}

pub async fn checkout_ours(path: &str) -> Result<String, String> {
    run_git(&["checkout", "--ours", "--", path]).await?;
    run_git(&["add", "--", path]).await?;
    Ok(format!("Resolved (ours): {path}"))
}

pub async fn checkout_theirs(path: &str) -> Result<String, String> {
    run_git(&["checkout", "--theirs", "--", path]).await?;
    run_git(&["add", "--", path]).await?;
    Ok(format!("Resolved (theirs): {path}"))
}

pub async fn mark_resolved(path: &str) -> Result<String, String> {
    run_git(&["add", "--", path]).await?;
    Ok(format!("Marked resolved: {path}"))
}

pub async fn abort_merge() -> Result<String, String> {
    run_git(&["merge", "--abort"]).await?;
    Ok("Merge aborted".to_string())
}

pub async fn abort_rebase() -> Result<String, String> {
    run_git(&["rebase", "--abort"]).await?;
    Ok("Rebase aborted".to_string())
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
}
