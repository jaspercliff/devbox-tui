use ratatui::widgets::ListState;
use tokio::sync::mpsc;

use crate::{
    action::{Action, GitAction},
    modules::git::{
        blame::BlameLine,
        client::{
            GitBranchItem, GitCommitItem, GitSnapshot, GitStashItem, GitStatusItem,
            load_commit_show, load_file_diff, load_snapshot, stash_show,
        },
        constants::*,
        graph::GraphRow,
        hunk::{DiffFile, HUNK_CONTEXT_LINES},
        rebase::RebaseTodoItem,
        worktree::WorktreeItem,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitSubTab {
    Files,
    Branches,
    Log,
    Graph,
    Stashes,
    Worktrees,
}

impl GitSubTab {
    pub fn key(self) -> &'static str {
        match self {
            GitSubTab::Files => "files",
            GitSubTab::Branches => "branches",
            GitSubTab::Log => "log",
            GitSubTab::Graph => "graph",
            GitSubTab::Stashes => "stashes",
            GitSubTab::Worktrees => "worktrees",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "files" => Some(Self::Files),
            "branches" => Some(Self::Branches),
            "log" => Some(Self::Log),
            "graph" => Some(Self::Graph),
            "stashes" => Some(Self::Stashes),
            "worktrees" => Some(Self::Worktrees),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Files => Self::Branches,
            Self::Branches => Self::Log,
            Self::Log => Self::Graph,
            Self::Graph => Self::Stashes,
            Self::Stashes => Self::Worktrees,
            Self::Worktrees => Self::Files,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Files => Self::Worktrees,
            Self::Branches => Self::Files,
            Self::Log => Self::Branches,
            Self::Graph => Self::Log,
            Self::Stashes => Self::Graph,
            Self::Worktrees => Self::Stashes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFocus {
    List,
    Detail,
}

impl GitFocus {
    pub fn key(self) -> &'static str {
        match self {
            GitFocus::List => "list",
            GitFocus::Detail => "detail",
        }
    }
}

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(crate) mod click_kind {
    pub const SUB_TAB: u16 = 1; // a = 0..5 sub-tab index
    pub const ROW: u16 = 2; // a = row index in the current list
    pub const PANE: u16 = 3; // a = 0 list, 1 detail
    pub const CONFIRM: u16 = 4; // a = 1 confirm, 0 cancel
    pub const INPUT: u16 = 5; // a = 1 submit (Enter), 0 cancel (Esc)
    pub const CONFLICT: u16 = 6; // a = 0 ours, 1 theirs, 2 mark, 3 abort, 4 cancel, 5 continue
    pub const REBASE_ACTION: u16 = 7; // a = index into REBASE_ACTION_ORDER
    pub const REBASE_MOVE: u16 = 8; // a = 0 up, 1 down
    pub const REBASE_SUBMIT: u16 = 9; // a = 1 submit, 0 cancel
    pub const FILE_VIEW: u16 = 10; // a = 0 diff, 1 hunk stage, 2 blame
    pub const HUNK_LINE: u16 = 11; // a = global line index in current hunk
    pub const REBASE_SELECT: u16 = 12; // a = row index
    pub const WORKTREE_SWITCH: u16 = 13; // a = row index
}

/// What the Files detail pane currently displays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitFileView {
    Diff,
    HunkStage {
        staged: bool,
        files: Vec<DiffFile>,
        hunk_idx: usize,
        line_idx: usize,
        line_mode: bool,
    },
    Blame {
        path: String,
        lines: Vec<BlameLine>,
        scroll: usize,
        selected: usize,
    },
}

impl GitFileView {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Diff => "Diff",
            Self::HunkStage { .. } => LABEL_HUNK_STAGE,
            Self::Blame { .. } => LABEL_BLAME,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitInputMode {
    Normal,
    CommitPrompt {
        buffer: String,
    },
    StashPrompt {
        buffer: String,
    },
    NewBranchPrompt {
        buffer: String,
    },
    ConfirmDiscard {
        path: String,
        untracked: bool,
    },
    ConfirmDropStash {
        index: usize,
    },
    ConflictMenu {
        path: String,
    },
    InteractiveRebase {
        base: Option<String>,
        items: Vec<RebaseTodoItem>,
        selected: usize,
    },
    RewordPrompt {
        base: Option<String>,
        items: Vec<RebaseTodoItem>,
        selected: usize,
        buffer: String,
        index: usize,
    },
    NewWorktreePrompt {
        buffer: String,
    },
    ConfirmRemoveWorktree {
        path: String,
    },
}

pub struct GitModule {
    pub is_repo: bool,
    pub repo_error: Option<String>,
    pub repo_name: String,
    pub branch: String,
    pub registered_repos: Vec<String>,

    pub sub_tab: GitSubTab,
    pub focus: GitFocus,
    pub input_mode: GitInputMode,
    pub file_view: GitFileView,

    pub files: Vec<GitStatusItem>,
    pub file_state: ListState,

    pub branches: Vec<GitBranchItem>,
    pub branch_state: ListState,

    pub commits: Vec<GitCommitItem>,
    pub commit_state: ListState,

    pub graph: Vec<GraphRow>,
    pub graph_state: ListState,

    pub stashes: Vec<GitStashItem>,
    pub stash_state: ListState,

    pub worktrees: Vec<WorktreeItem>,
    pub worktree_state: ListState,

    pub merge_in_progress: bool,
    pub rebase_in_progress: bool,
    pub cherry_pick_in_progress: bool,
    pub revert_in_progress: bool,

    pub detail_text: String,
    pub detail_scroll: u16,
    /// Lines per diff page (0 = pagination disabled, scroll freely).
    pub detail_page_size: u16,
    pub detail_page: usize,
    pub detail_pages: usize,

    pub(crate) pending_g: bool,
    pub(crate) pending_ctrl_w: bool,
}

impl GitModule {
    pub fn new(tx: &mpsc::UnboundedSender<Action>) -> Self {
        let module = Self {
            is_repo: false,
            repo_error: None,
            repo_name: String::new(),
            branch: String::new(),
            registered_repos: Vec::new(),
            sub_tab: GitSubTab::Files,
            focus: GitFocus::List,
            input_mode: GitInputMode::Normal,
            file_view: GitFileView::Diff,
            files: Vec::new(),
            file_state: ListState::default(),
            branches: Vec::new(),
            branch_state: ListState::default(),
            commits: Vec::new(),
            commit_state: ListState::default(),
            graph: Vec::new(),
            graph_state: ListState::default(),
            stashes: Vec::new(),
            stash_state: ListState::default(),
            worktrees: Vec::new(),
            worktree_state: ListState::default(),
            merge_in_progress: false,
            rebase_in_progress: false,
            cherry_pick_in_progress: false,
            revert_in_progress: false,
            detail_text: String::new(),
            detail_scroll: 0,
            detail_page_size: 40,
            detail_page: 0,
            detail_pages: 1,
            pending_g: false,
            pending_ctrl_w: false,
        };
        module.refresh(tx);
        module
    }

    pub fn conflicted_count(&self) -> usize {
        self.files.iter().filter(|f| f.is_conflicted()).count()
    }

    pub fn detail_line_count(&self) -> usize {
        self.detail_text.lines().count()
    }

    pub fn recalc_detail_pages(&mut self) {
        let lines = self.detail_line_count();
        if self.detail_page_size == 0 || lines <= self.detail_page_size as usize {
            self.detail_pages = 1;
            self.detail_page = 0;
        } else {
            self.detail_pages = lines.div_ceil(self.detail_page_size as usize).max(1);
            self.detail_page = self.detail_page.min(self.detail_pages - 1);
        }
    }

    pub fn next_detail_page(&mut self) {
        if self.detail_page + 1 < self.detail_pages {
            self.detail_page += 1;
            self.detail_scroll = 0;
        }
    }

    pub fn prev_detail_page(&mut self) {
        if self.detail_page > 0 {
            self.detail_page -= 1;
            self.detail_scroll = 0;
        }
    }

    pub fn restore_session(&mut self, sub_tab: Option<&str>, focus: Option<&str>) {
        if let Some(tab) = sub_tab.and_then(GitSubTab::from_key) {
            self.sub_tab = tab;
        }
        self.focus = match focus {
            Some("detail") => GitFocus::Detail,
            _ => GitFocus::List,
        };
    }

    pub fn session_snapshot(&self) -> (String, String) {
        (self.sub_tab.key().to_string(), self.focus.key().to_string())
    }

    pub fn restore_repos(&mut self, repos: Vec<String>) {
        self.registered_repos = repos;
    }

    pub fn register_repo(&mut self, path: String) {
        if !path.is_empty() && !self.registered_repos.contains(&path) {
            self.registered_repos.push(path);
        }
    }

    pub(crate) fn refresh(&self, tx: &mpsc::UnboundedSender<Action>) {
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = load_snapshot().await;
            let _ = tx.send(Action::Git(GitAction::SnapshotLoaded(res)));
        });
    }

    pub(crate) fn load_selected_detail(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.detail_scroll = 0;
        self.detail_page = 0;
        match self.sub_tab {
            GitSubTab::Files => {
                let Some(idx) = self.file_state.selected() else {
                    self.detail_text = "Working tree clean.".to_string();
                    self.file_view = GitFileView::Diff;
                    self.recalc_detail_pages();
                    return;
                };
                let Some(item) = self.files.get(idx).cloned() else {
                    return;
                };
                self.file_view = GitFileView::Diff;
                self.recalc_detail_pages();
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res =
                        load_file_diff(&item.path, item.is_staged(), item.is_untracked()).await;
                    let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
                });
            }
            GitSubTab::Branches => {
                if let Some(idx) = self.branch_state.selected()
                    && let Some(b) = self.branches.get(idx)
                {
                    self.detail_text = format!(
                        "Branch: {}\nCurrent: {}\n\nPress [Enter] to checkout this branch.",
                        b.name, b.is_current
                    );
                }
                self.recalc_detail_pages();
            }
            GitSubTab::Log => {
                let Some(idx) = self.commit_state.selected() else {
                    return;
                };
                let Some(c) = self.commits.get(idx).cloned() else {
                    return;
                };
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = load_commit_show(&c.hash).await;
                    let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
                });
            }
            GitSubTab::Graph => {
                let Some(idx) = self.graph_state.selected() else {
                    return;
                };
                let Some(row) = self.graph.get(idx).cloned() else {
                    return;
                };
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = load_commit_show(&row.hash).await;
                    let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
                });
            }
            GitSubTab::Stashes => {
                let Some(idx) = self.stash_state.selected() else {
                    self.detail_text =
                        "No stashes. Press 's' to stash current changes.".to_string();
                    self.recalc_detail_pages();
                    return;
                };
                let Some(s) = self.stashes.get(idx).cloned() else {
                    return;
                };
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = stash_show(s.index).await;
                    let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
                });
            }
            GitSubTab::Worktrees => {
                if let Some(idx) = self.worktree_state.selected()
                    && let Some(w) = self.worktrees.get(idx)
                {
                    self.detail_text = format!(
                        "Worktree: {}\nBranch: {}\nHEAD: {}\n\nPress [Enter] to switch.",
                        w.path, w.branch, w.head
                    );
                } else {
                    self.detail_text = "No worktrees found.".to_string();
                }
                self.recalc_detail_pages();
            }
        }
    }

    pub(crate) fn selected_commit_hash(&self) -> Option<String> {
        match self.sub_tab {
            GitSubTab::Log => self
                .commit_state
                .selected()
                .and_then(|i| self.commits.get(i))
                .map(|c| c.hash.clone()),
            GitSubTab::Graph => self
                .graph_state
                .selected()
                .and_then(|i| self.graph.get(i))
                .map(|r| r.hash.clone()),
            _ => None,
        }
    }

    pub(crate) fn current_list_len(&self) -> usize {
        match self.sub_tab {
            GitSubTab::Files => self.files.len(),
            GitSubTab::Branches => self.branches.len(),
            GitSubTab::Log => self.commits.len(),
            GitSubTab::Graph => self.graph.len(),
            GitSubTab::Stashes => self.stashes.len(),
            GitSubTab::Worktrees => self.worktrees.len(),
        }
    }

    pub(crate) fn current_list_state_mut(&mut self) -> &mut ListState {
        match self.sub_tab {
            GitSubTab::Files => &mut self.file_state,
            GitSubTab::Branches => &mut self.branch_state,
            GitSubTab::Log => &mut self.commit_state,
            GitSubTab::Graph => &mut self.graph_state,
            GitSubTab::Stashes => &mut self.stash_state,
            GitSubTab::Worktrees => &mut self.worktree_state,
        }
    }

    pub(crate) fn move_selection(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        let len = self.current_list_len();
        if len == 0 {
            self.current_list_state_mut().select(None);
            return;
        }
        let state = self.current_list_state_mut();
        let cur = state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        state.select(Some(next));
        self.load_selected_detail(tx);
    }

    pub(crate) fn apply_snapshot(&mut self, snap: GitSnapshot, tx: &mpsc::UnboundedSender<Action>) {
        self.is_repo = true;
        self.repo_error = None;
        self.repo_name = snap.repo_name;
        self.branch = snap.branch;

        let prev_file = self
            .file_state
            .selected()
            .and_then(|i| self.files.get(i))
            .map(|f| f.path.clone());
        self.files = snap.files;
        if self.files.is_empty() {
            self.file_state.select(None);
            self.file_view = GitFileView::Diff;
        } else if let Some(pf) = prev_file {
            let pos = self.files.iter().position(|f| f.path == pf).unwrap_or(0);
            self.file_state.select(Some(pos));
        } else {
            self.file_state.select(Some(0));
        }
        if matches!(
            self.file_view,
            GitFileView::HunkStage { .. } | GitFileView::Blame { .. }
        ) {
            self.file_view = GitFileView::Diff;
        }

        self.branches = snap.branches;
        if self.branches.is_empty() {
            self.branch_state.select(None);
        } else if self.branch_state.selected().is_none() {
            let cur_pos = self.branches.iter().position(|b| b.is_current).unwrap_or(0);
            self.branch_state.select(Some(cur_pos));
        }

        self.commits = snap.commits;
        if self.commits.is_empty() {
            self.commit_state.select(None);
        } else if self.commit_state.selected().is_none() {
            self.commit_state.select(Some(0));
        }

        self.graph = snap.graph;
        if self.graph.is_empty() {
            self.graph_state.select(None);
        } else if self.graph_state.selected().is_none() {
            self.graph_state.select(Some(0));
        } else if self.graph_state.selected().unwrap_or(0) >= self.graph.len() {
            self.graph_state.select(Some(self.graph.len() - 1));
        }

        self.stashes = snap.stashes;
        if self.stashes.is_empty() {
            self.stash_state.select(None);
        } else if self.stash_state.selected().unwrap_or(0) >= self.stashes.len() {
            self.stash_state.select(Some(self.stashes.len() - 1));
        } else if self.stash_state.selected().is_none() {
            self.stash_state.select(Some(0));
        }

        self.worktrees = snap.worktrees;
        if self.worktrees.is_empty() {
            self.worktree_state.select(None);
        } else if self.worktree_state.selected().is_none() {
            let cur = self
                .worktrees
                .iter()
                .position(|w| w.is_current)
                .unwrap_or(0);
            self.worktree_state.select(Some(cur));
        } else if self.worktree_state.selected().unwrap_or(0) >= self.worktrees.len() {
            self.worktree_state.select(Some(self.worktrees.len() - 1));
        }

        self.merge_in_progress = snap.merge_in_progress;
        self.rebase_in_progress = snap.rebase_in_progress;
        self.cherry_pick_in_progress = snap.cherry_pick_in_progress;
        self.revert_in_progress = snap.revert_in_progress;

        self.load_selected_detail(tx);
    }

    /// Open the hunk/line staging view for the selected file.
    pub(crate) fn open_hunk_stage(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(idx) = self.file_state.selected() else {
            return;
        };
        let Some(item) = self.files.get(idx).cloned() else {
            return;
        };
        let staged = item.is_staged();
        self.file_view = GitFileView::HunkStage {
            staged,
            files: Vec::new(),
            hunk_idx: 0,
            line_idx: 0,
            line_mode: true,
        };
        self.focus = GitFocus::Detail;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = crate::modules::git::client::load_hunk_diff(&item.path, staged).await;
            let _ = tx.send(Action::Git(GitAction::HunkDiffLoaded {
                path: item.path,
                staged,
                result: res,
            }));
        });
    }

    /// Toggle between line-level and hunk-level staging in the hunk view.
    pub(crate) fn toggle_hunk_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let GitFileView::HunkStage {
            staged,
            files,
            hunk_idx,
            line_idx,
            line_mode,
        } = &mut self.file_view
        {
            *line_mode = !*line_mode;
            if !*line_mode {
                // Hunk mode: pick the first change in the hunk for highlight.
                if let Some(first_change) = files
                    .first()
                    .and_then(|f| f.hunks.get(*hunk_idx))
                    .and_then(|h| h.lines.iter().position(|l| l.is_change()))
                {
                    *line_idx = first_change;
                }
            }
            let _ = (staged, tx);
        }
    }

    /// Return the `(patch, unstage, path)` for the current hunk/line selection.
    pub(crate) fn current_hunk_patch(&self) -> Option<(String, bool, String)> {
        let GitFileView::HunkStage {
            staged,
            files,
            hunk_idx,
            line_idx,
            line_mode,
        } = &self.file_view
        else {
            return None;
        };
        let file = files.first()?;
        let hunk = file.hunks.get(*hunk_idx)?;
        let (start, end) = if *line_mode {
            let (s, e) = hunk.window_for_line(*line_idx, HUNK_CONTEXT_LINES)?;
            (s, e)
        } else {
            (0, hunk.lines.len())
        };
        let patch = hunk.build_patch(&file.path, start, end)?;
        Some((patch, *staged, file.path.clone()))
    }

    pub(crate) fn select_hunk_line(&mut self, delta: isize) {
        if let GitFileView::HunkStage {
            files,
            hunk_idx,
            line_idx,
            ..
        } = &mut self.file_view
        {
            let Some(len) = files
                .first()
                .and_then(|f| f.hunks.get(*hunk_idx))
                .map(|h| h.lines.len())
            else {
                return;
            };
            if len == 0 {
                return;
            }
            *line_idx = ((*line_idx as isize + delta).clamp(0, len as isize - 1)) as usize;
        }
    }

    pub(crate) fn change_hunk(&mut self, delta: isize) {
        if let GitFileView::HunkStage {
            files, hunk_idx, ..
        } = &mut self.file_view
        {
            let len = files.first().map(|f| f.hunks.len()).unwrap_or(0);
            if len == 0 {
                return;
            }
            *hunk_idx = ((*hunk_idx as isize + delta).clamp(0, len as isize - 1)) as usize;
        }
    }

    pub(crate) fn open_blame(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(idx) = self.file_state.selected() else {
            return;
        };
        let Some(item) = self.files.get(idx).cloned() else {
            return;
        };
        let path = item.path;
        self.file_view = GitFileView::Blame {
            path: path.clone(),
            lines: Vec::new(),
            scroll: 0,
            selected: 0,
        };
        self.focus = GitFocus::Detail;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = crate::modules::git::client::load_blame(&path).await;
            let _ = tx.send(Action::Git(GitAction::BlameLoaded { path, result: res }));
        });
    }

    pub(crate) fn blame_scroll(&mut self, delta: isize) {
        if let GitFileView::Blame { scroll, .. } = &mut self.file_view {
            let next = (*scroll as isize).saturating_add(delta).max(0) as usize;
            *scroll = next;
        }
    }

    pub(crate) fn selected_worktree(&self) -> Option<WorktreeItem> {
        self.worktree_state
            .selected()
            .and_then(|i| self.worktrees.get(i))
            .cloned()
    }

    pub(crate) fn spawn_op<F>(&self, tx: &mpsc::UnboundedSender<Action>, fut: F)
    where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = fut.await;
            let _ = tx.send(Action::Git(GitAction::OperationFinished(res)));
        });
    }
}

/// Convenience helper to build a fresh hunk view from loaded diff files.
pub(crate) fn hunk_view_from(staged: bool, files: Vec<DiffFile>, line_mode: bool) -> GitFileView {
    GitFileView::HunkStage {
        staged,
        files,
        hunk_idx: 0,
        line_idx: 0,
        line_mode,
    }
}
