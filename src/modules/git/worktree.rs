//! Parse `git worktree list --porcelain`.

use super::constants::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeItem {
    pub path: String,
    pub head: String,
    pub branch: String,
    pub is_current: bool,
    pub is_main: bool,
    pub is_bare: bool,
    /// Branch has commits not reachable from the current HEAD.
    pub unmerged: bool,
}

impl WorktreeItem {
    /// Local branch checked out in this worktree, or `None` for bare /
    /// detached worktrees.
    pub fn attached_branch(&self) -> Option<&str> {
        if self.is_bare || self.branch == WORKTREE_DETACHED_LABEL {
            None
        } else {
            Some(self.branch.as_str())
        }
    }
}

/// Mark worktree branches that are not in `for-each-ref --merged=HEAD`.
pub fn apply_merged_branches(worktrees: &mut [WorktreeItem], merged_output: &str) {
    let merged: std::collections::BTreeSet<&str> = merged_output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    for w in worktrees {
        w.unmerged = w
            .attached_branch()
            .is_some_and(|branch| !merged.contains(branch));
    }
}

pub fn parse_worktree_list(output: &str, current_path: &str) -> Vec<WorktreeItem> {
    let current = std::path::Path::new(current_path);
    let mut items: Vec<WorktreeItem> = Vec::new();
    let mut path = String::new();
    let mut head = String::new();
    let mut branch = String::new();
    let mut bare = false;

    let flush = |items: &mut Vec<WorktreeItem>,
                 path: &mut String,
                 head: &mut String,
                 branch: &mut String,
                 bare: &mut bool| {
        if path.is_empty() {
            return;
        }
        let is_current = std::path::Path::new(path.as_str()) == current;
        let is_main = items.is_empty();
        items.push(WorktreeItem {
            path: std::mem::take(path),
            head: std::mem::take(head),
            branch: if branch.is_empty() {
                if *bare {
                    WORKTREE_BARE_LABEL.to_string()
                } else {
                    WORKTREE_DETACHED_LABEL.to_string()
                }
            } else {
                std::mem::take(branch)
            },
            is_current,
            is_main,
            is_bare: std::mem::take(bare),
            unmerged: false,
        });
    };

    for line in output.lines() {
        if let Some(p) = line.strip_prefix(MARKER_WORKTREE) {
            flush(&mut items, &mut path, &mut head, &mut branch, &mut bare);
            path = p.trim().to_string();
        } else if let Some(h) = line.strip_prefix(MARKER_HEAD) {
            head = h.trim().to_string();
        } else if let Some(b) = line.strip_prefix(MARKER_BRANCH) {
            branch = b
                .trim()
                .strip_prefix(WORKTREE_BRANCH_REFS_PREFIX)
                .unwrap_or(b.trim())
                .to_string();
        } else if line == MARKER_BARE {
            bare = true;
        }
    }
    flush(&mut items, &mut path, &mut head, &mut branch, &mut bare);
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_worktree_list() {
        let raw = "\
worktree /Users/jasper/code/app
HEAD 1111111111111111111111111111111111111111
branch refs/heads/main

worktree /Users/jasper/code/app-feature
HEAD 2222222222222222222222222222222222222222
branch refs/heads/feat/graph

worktree /Users/jasper/code/app-detached
HEAD 3333333333333333333333333333333333333333
detached
";
        let items = parse_worktree_list(raw, "/Users/jasper/code/app-feature");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].branch, "main");
        assert!(items[0].is_main);
        assert!(!items[0].is_current);
        assert_eq!(items[1].branch, "feat/graph");
        assert!(!items[1].is_main);
        assert!(items[1].is_current);
        assert_eq!(items[2].branch, WORKTREE_DETACHED_LABEL);
        assert_eq!(items[2].head, "3333333333333333333333333333333333333333");
    }

    #[test]
    fn test_apply_merged_branches_marks_unmerged_worktree_branches() {
        let raw = "\
worktree /repo
HEAD 1111111111111111111111111111111111111111
branch refs/heads/main

worktree /repo-wt
HEAD 2222222222222222222222222222222222222222
branch refs/heads/feature

worktree /repo-detached
HEAD 3333333333333333333333333333333333333333
detached
";
        let mut items = parse_worktree_list(raw, "/repo");
        apply_merged_branches(&mut items, "main\n");
        assert!(!items[0].unmerged);
        assert!(items[1].unmerged);
        assert!(!items[2].unmerged);
    }

    #[test]
    fn test_attached_branch_skips_detached_and_bare() {
        let raw = "\
worktree /srv/repo.git
bare

worktree /tmp/feature
HEAD 1111111111111111111111111111111111111111
branch refs/heads/feature

worktree /tmp/detached
HEAD 2222222222222222222222222222222222222222
detached
";
        let items = parse_worktree_list(raw, "/srv/repo.git");
        assert_eq!(items[0].attached_branch(), None);
        assert_eq!(items[1].attached_branch(), Some("feature"));
        assert_eq!(items[2].attached_branch(), None);
    }

    #[test]
    fn test_parse_bare_worktree() {
        let raw = "worktree /srv/repo.git\nbare\n\n";
        let items = parse_worktree_list(raw, "/srv/repo.git");
        assert_eq!(items.len(), 1);
        assert!(items[0].is_bare);
        assert!(items[0].is_main);
        assert_eq!(items[0].branch, WORKTREE_BARE_LABEL);
    }
}
