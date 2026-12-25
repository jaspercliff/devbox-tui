use ratatui::widgets::ListState;
use tokio::sync::mpsc;

use crate::{
    action::{Action, GitAction},
    modules::git::client::{
        GitBranchItem, GitCommitItem, GitSnapshot, GitStashItem, GitStatusItem, load_commit_show,
        load_file_diff, load_snapshot, stash_show,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitSubTab {
    Files,
    Branches,
    Log,
    Stashes,
}

impl GitSubTab {
    pub fn key(self) -> &'static str {
        match self {
            GitSubTab::Files => "files",
            GitSubTab::Branches => "branches",
            GitSubTab::Log => "log",
            GitSubTab::Stashes => "stashes",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "files" => Some(Self::Files),
            "branches" => Some(Self::Branches),
            "log" => Some(Self::Log),
            "stashes" => Some(Self::Stashes),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFocus {
    List,
    Detail,
}

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(crate) mod click_kind {
    pub const SUB_TAB: u16 = 1; // a = 0..3 (Files/Branches/Log/Stashes)
    pub const ROW: u16 = 2; // a = row index in the current list
    pub const PANE: u16 = 3; // a = 0 list, 1 detail
    pub const CONFIRM: u16 = 4; // a = 1 confirm, 0 cancel
    pub const INPUT: u16 = 5; // a = 1 submit (Enter), 0 cancel (Esc)
    pub const CONFLICT: u16 = 6; // a = 0 ours, 1 theirs, 2 mark, 3 abort, 4 cancel
}

impl GitFocus {
    pub fn key(self) -> &'static str {
        match self {
            GitFocus::List => "list",
            GitFocus::Detail => "detail",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitInputMode {
    Normal,
    CommitPrompt { buffer: String },
    StashPrompt { buffer: String },
    NewBranchPrompt { buffer: String },
    ConfirmDiscard { path: String, untracked: bool },
    ConfirmDropStash { index: usize },
    ConflictMenu { path: String },
}

pub struct GitModule {
    pub is_repo: bool,
    pub repo_error: Option<String>,
    pub repo_name: String,
    pub branch: String,

    pub sub_tab: GitSubTab,
    pub focus: GitFocus,
    pub input_mode: GitInputMode,

    pub files: Vec<GitStatusItem>,
    pub file_state: ListState,

    pub branches: Vec<GitBranchItem>,
    pub branch_state: ListState,

    pub commits: Vec<GitCommitItem>,
    pub commit_state: ListState,

    pub stashes: Vec<GitStashItem>,
    pub stash_state: ListState,

    pub merge_in_progress: bool,
    pub rebase_in_progress: bool,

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
            sub_tab: GitSubTab::Files,
            focus: GitFocus::List,
            input_mode: GitInputMode::Normal,
            files: Vec::new(),
            file_state: ListState::default(),
            branches: Vec::new(),
            branch_state: ListState::default(),
            commits: Vec::new(),
            commit_state: ListState::default(),
            stashes: Vec::new(),
            stash_state: ListState::default(),
            merge_in_progress: false,
            rebase_in_progress: false,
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
                    self.recalc_detail_pages();
                    return;
                };
                let Some(item) = self.files.get(idx).cloned() else {
                    return;
                };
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
        }
    }

    pub(crate) fn current_list_len(&self) -> usize {
        match self.sub_tab {
            GitSubTab::Files => self.files.len(),
            GitSubTab::Branches => self.branches.len(),
            GitSubTab::Log => self.commits.len(),
            GitSubTab::Stashes => self.stashes.len(),
        }
    }

    pub(crate) fn current_list_state_mut(&mut self) -> &mut ListState {
        match self.sub_tab {
            GitSubTab::Files => &mut self.file_state,
            GitSubTab::Branches => &mut self.branch_state,
            GitSubTab::Log => &mut self.commit_state,
            GitSubTab::Stashes => &mut self.stash_state,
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
        } else if let Some(pf) = prev_file {
            let pos = self.files.iter().position(|f| f.path == pf).unwrap_or(0);
            self.file_state.select(Some(pos));
        } else {
            self.file_state.select(Some(0));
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

        self.stashes = snap.stashes;
        if self.stashes.is_empty() {
            self.stash_state.select(None);
        } else if self.stash_state.selected().unwrap_or(0) >= self.stashes.len() {
            self.stash_state.select(Some(self.stashes.len() - 1));
        } else if self.stash_state.selected().is_none() {
            self.stash_state.select(Some(0));
        }

        self.merge_in_progress = snap.merge_in_progress;
        self.rebase_in_progress = snap.rebase_in_progress;

        self.load_selected_detail(tx);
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
