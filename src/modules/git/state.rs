use ratatui::{layout::Rect, text::Line, widgets::ListState};
use tokio::sync::mpsc;

use crate::external_edit::ExternalEdit;

use crate::{
    action::{Action, GitAction},
    modules::git::{
        blame::BlameLine,
        client::{
            BranchKind, CommitDetail, CommitFileItem, CommitMeta, DiffOptions, GitBranchItem,
            GitCommitItem, GitRemoteItem, GitSnapshot, GitStashItem, GitStatusItem, LogRefSide,
            LogScope, RepoStatus, load_commit_history, load_commit_show, load_commit_template,
            load_conflict_sides, load_file_diff, load_log, load_repo_statuses, load_snapshot,
            load_stash_files, remote_for_branch, remote_protocol_label, stash_show,
        },
        compare::{
            AppliedSides, BranchRow, CompareRow, CompareRowKind, ConflictSides, FileRow,
            build_branch_rows, build_status_file_rows, parse_compare_rows, row_for_file,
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
    Stashes,
    Worktrees,
}

impl GitSubTab {
    pub fn index(self) -> u16 {
        match self {
            GitSubTab::Files => TAB_INDEX_FILES,
            GitSubTab::Branches => TAB_INDEX_BRANCHES,
            GitSubTab::Log => TAB_INDEX_LOG,
            GitSubTab::Stashes => TAB_INDEX_STASHES,
            GitSubTab::Worktrees => TAB_INDEX_WORKTREES,
        }
    }

    pub fn from_index(index: u16) -> Option<Self> {
        match index {
            TAB_INDEX_FILES => Some(Self::Files),
            TAB_INDEX_BRANCHES => Some(Self::Branches),
            TAB_INDEX_LOG => Some(Self::Log),
            TAB_INDEX_STASHES => Some(Self::Stashes),
            TAB_INDEX_WORKTREES => Some(Self::Worktrees),
            _ => None,
        }
    }

    /// Secondary tabs share the bottom slot of the stacked left sidebar.
    pub fn is_secondary(self) -> bool {
        matches!(self, Self::Log | Self::Stashes | Self::Worktrees)
    }

    pub fn key(self) -> &'static str {
        match self {
            GitSubTab::Files => TAB_KEY_FILES,
            GitSubTab::Branches => TAB_KEY_BRANCHES,
            GitSubTab::Log => TAB_KEY_LOG,
            GitSubTab::Stashes => TAB_KEY_STASHES,
            GitSubTab::Worktrees => TAB_KEY_WORKTREES,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            TAB_KEY_FILES => Some(Self::Files),
            TAB_KEY_BRANCHES => Some(Self::Branches),
            TAB_KEY_LOG => Some(Self::Log),
            TAB_KEY_STASHES => Some(Self::Stashes),
            TAB_KEY_WORKTREES => Some(Self::Worktrees),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Files => Self::Branches,
            Self::Branches => Self::Log,
            Self::Log => Self::Stashes,
            Self::Stashes => Self::Worktrees,
            Self::Worktrees => Self::Files,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Files => Self::Worktrees,
            Self::Branches => Self::Files,
            Self::Log => Self::Branches,
            Self::Stashes => Self::Log,
            Self::Worktrees => Self::Stashes,
        }
    }
}

/// Focused column of the three-pane merge conflict view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConflictPane {
    #[default]
    Ours,
    Result,
    Theirs,
}

impl ConflictPane {
    pub fn next(self) -> Self {
        match self {
            Self::Ours => Self::Result,
            Self::Result => Self::Theirs,
            Self::Theirs => Self::Ours,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Ours => Self::Theirs,
            Self::Result => Self::Ours,
            Self::Theirs => Self::Result,
        }
    }

    /// Column index in the rendered three-pane layout (Ours / Result / Theirs).
    pub fn index(self) -> usize {
        match self {
            Self::Ours => 0,
            Self::Result => 1,
            Self::Theirs => 2,
        }
    }

    /// Inverse of [`Self::index`] for click payloads.
    pub fn from_index(index: u16) -> Option<Self> {
        match index {
            0 => Some(Self::Ours),
            1 => Some(Self::Result),
            2 => Some(Self::Theirs),
            _ => None,
        }
    }

    /// Display label used in titles and notifications.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ours => CMP_TITLE_OURS,
            Self::Result => CMP_TITLE_RESULT,
            Self::Theirs => CMP_TITLE_THEIRS,
        }
    }

    /// Modal title when editing this pane's full text (`e`).
    pub fn edit_title(self) -> &'static str {
        match self {
            Self::Ours => TITLE_CONFLICT_EDIT_OURS,
            Self::Result => TITLE_CONFLICT_EDIT_RESULT,
            Self::Theirs => TITLE_CONFLICT_EDIT_THEIRS,
        }
    }
}

/// Snapshot restored by `u` in the conflict view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictUndoState {
    pub ours: Vec<String>,
    pub result: Vec<String>,
    pub theirs: Vec<String>,
    pub hunk: usize,
    pub ours_dirty: bool,
    pub theirs_dirty: bool,
    pub resolved: Vec<ResolvedConflictHunk>,
}

/// A conflict hunk already resolved in the Final Result. Kept so its `→` / `←`
/// arrows stay visible and the user can toggle either side (including merging
/// both sides) without undoing first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedConflictHunk {
    /// Line index where the resolved replacement starts in `result`.
    pub start: usize,
    /// Number of lines the resolved replacement occupies.
    pub line_count: usize,
    /// Sides currently merged into the result, in apply order.
    pub applied: AppliedSides,
    /// Original conflict block (`<<<<<<<` .. `>>>>>>>`) before resolution.
    pub original: Vec<String>,
}

/// Display mode of the merged Log view. Graph is the default mirroring
/// IDEA's commit history view; `v` still toggles to the compact flat list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitLogMode {
    List,
    #[default]
    Graph,
}

impl GitLogMode {
    pub fn is_graph(self) -> bool {
        self == Self::Graph
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::List => Self::Graph,
            Self::Graph => Self::List,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitFocus {
    List,
    Detail,
    /// Inline IDEA-style commit message editor at the bottom of the Files view.
    Message,
}

impl GitFocus {
    pub fn key(self) -> &'static str {
        match self {
            GitFocus::List => FOCUS_KEY_LIST,
            GitFocus::Detail => FOCUS_KEY_DETAIL,
            GitFocus::Message => FOCUS_KEY_MESSAGE,
        }
    }
}

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(crate) mod click_kind {
    pub const SUB_TAB: u16 = 1; // a = 0..5 sub-tab index
    pub const ROW: u16 = 2; // a = row index, b = target sub-tab index
    pub const PANE: u16 = 3; // a = PANE_FILES / PANE_DETAIL / PANE_BRANCHES / PANE_EXTRA
    pub const PANE_FILES: u16 = 0;
    pub const PANE_DETAIL: u16 = 1;
    pub const PANE_BRANCHES: u16 = 2;
    pub const PANE_EXTRA: u16 = 3;
    pub const CONFIRM: u16 = 4; // a = 1 confirm, 0 cancel
    pub const INPUT: u16 = 5; // a = 1 submit (Enter), 0 cancel (Esc)
    pub const CONFLICT: u16 = 6; // a = 0 ours, 1 theirs, 2 mark, 3 abort, 4 cancel, 5 continue, 6 both
    pub const REBASE_ACTION: u16 = 7; // a = index into REBASE_ACTION_ORDER
    pub const REBASE_MOVE: u16 = 8; // a = 0 up, 1 down
    pub const REBASE_SUBMIT: u16 = 9; // a = 1 submit, 0 cancel
    pub const FILE_VIEW: u16 = 10; // a = 0 diff, 1 hunk stage, 2 blame
    pub const HUNK_LINE: u16 = 11; // a = global line index in current hunk
    pub const REBASE_SELECT: u16 = 12; // a = row index
    pub const WORKTREE_SWITCH: u16 = 13; // a = row index
    pub const COMMIT_FILE: u16 = 14; // a = changed-file row index in Log detail
    pub const COMMIT_BOX: u16 = 15; // inline commit message box (Files view)
    pub const STASH_FILE: u16 = 16; // changed-file row in the Stash detail pane
    pub const CONFLICT_LINE: u16 = 17; // a = pane index (0 ours, 1 result, 2 theirs), b = line row
    pub const CONFLICT_APPLY: u16 = 18; // a = hunk index, b = side (0 ours arrow, 1 theirs arrow)
    pub const CONFLICT_APPLY_RESOLVED: u16 = 19; // a = resolved hunk index, b = side (0 ours, 1 theirs)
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
            Self::Diff => LABEL_DIFF,
            Self::HunkStage { .. } => LABEL_HUNK_STAGE,
            Self::Blame { .. } => LABEL_BLAME,
        }
    }
}

/// Which list the `/` filter prompt edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTarget {
    Branch,
    Log,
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
    /// Chooser opened by `n` in the Branches view: new branch or new worktree.
    NewChoiceMenu,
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
        /// Local branch checked out in that worktree, when attached.
        branch: Option<String>,
        /// That branch has commits not merged into the current HEAD.
        unmerged: bool,
    },
    /// Branches view: the branch is checked out in another worktree, so
    /// deleting it requires removing that worktree first.
    ConfirmRemoveWorktreeAndDeleteBranch {
        path: String,
        branch: String,
        /// That branch has commits not merged into the current HEAD.
        unmerged: bool,
    },
    /// Centered reason popup when a worktree cannot be removed.
    WorktreeError {
        path: String,
        reason: String,
    },
    /// Centered reason popup when a local branch cannot be deleted.
    BranchError {
        branch: String,
        reason: String,
    },
    /// Centered popup when git needs credentials and cannot prompt in the TUI.
    AuthError {
        subject: String,
        reason: String,
    },
    /// `/` live filter for the Branches or Log list.
    FilterPrompt {
        target: FilterTarget,
        buffer: String,
    },
    RenameBranchPrompt {
        old: String,
        buffer: String,
    },
    NewTagPrompt {
        base: Option<String>,
        buffer: String,
    },
    NewBranchFromPrompt {
        base: String,
        buffer: String,
    },
    /// IDEA "Reset Current Branch to Here" menu (s / m / h).
    ResetMenu {
        hash: String,
    },
    ConfirmUndoCommit,
    ConfirmForcePush,
    ConfirmSetUpstream {
        branch: String,
    },
    /// Read-only scrollable text viewer (diff ranges, AI results).
    Viewer {
        title: String,
        text: String,
        scroll: usize,
    },
    /// Full-text editor for one pane of the three-pane conflict view
    /// (Ctrl+S saves the edited pane).
    ConflictEdit {
        path: String,
        pane: ConflictPane,
        buffer: String,
    },
}

/// Pre-rendered gutter/code lines for one side-by-side diff pane (current page).
#[derive(Debug, Clone, Default)]
pub struct RenderedComparePane {
    pub gutter: Vec<Line<'static>>,
    pub code: Vec<Line<'static>>,
    pub max_code_width: u16,
}

/// Cache of highlighted diff/conflict lines for the current page so mouse and
/// keyboard scrolling never re-run syntax or word-level highlighting per frame.
#[derive(Debug, Clone, Default)]
pub struct CompareRenderCache {
    pub panes: Vec<RenderedComparePane>,
    pub page: Option<usize>,
    pub page_size: u16,
    /// Whether the cached conflict panes were rendered with detail-focus
    /// highlight (cursor / visual selection baked into the cached lines).
    pub conflict_highlight: bool,
}

/// Session-relevant Git state beyond the active tab and focus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitSessionSnapshot {
    pub sub_tab: String,
    pub focus: String,
    pub extra_sub_tab: String,
    /// Whether the merged Log view shows the graph layout (false = list).
    pub log_graph: bool,
    /// Selected row per sub-tab, ordered by `GitSubTab::index`.
    pub selections: Vec<usize>,
    pub detail_scroll: u16,
    pub detail_horizontal_scroll: u16,
    pub detail_page: usize,
}

/// Multi-line draft in Git that can be handed off to the external editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitEditTarget {
    /// Inline `Commit Message` box in the Files view.
    CommitMessage,
    /// Centered commit prompt (`c`).
    CommitPrompt,
    /// Full-text editor of one conflict pane (`e` in the conflict view).
    ConflictEdit,
}

impl GitEditTarget {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::ConflictEdit => EDIT_FILE_CONFLICT_PANE,
            Self::CommitMessage | Self::CommitPrompt => EDIT_FILE_COMMIT_MESSAGE,
        }
    }

    pub fn updated_message(self) -> &'static str {
        match self {
            Self::ConflictEdit => MSG_CONFLICT_EDITOR_UPDATED,
            Self::CommitMessage | Self::CommitPrompt => MSG_COMMIT_EDITOR_UPDATED,
        }
    }
}

pub struct GitExternalEdit {
    pub target: GitEditTarget,
    pub edit: ExternalEdit,
}

impl GitExternalEdit {
    pub fn new(target: GitEditTarget, edit: ExternalEdit) -> Self {
        Self { target, edit }
    }
}

pub struct GitModule {
    pub is_repo: bool,
    pub repo_error: Option<String>,
    pub repo_name: String,
    pub branch: String,
    pub registered_repos: Vec<String>,

    pub sub_tab: GitSubTab,
    /// Last active secondary tab (Log / Stashes / Worktrees) shown in
    /// the bottom slot of the stacked sidebar.
    pub extra_sub_tab: GitSubTab,
    /// Display mode of the merged Log tab (list vs graph).
    pub log_mode: GitLogMode,
    pub focus: GitFocus,
    pub input_mode: GitInputMode,
    /// Draft currently open in the external editor, if any.
    pub external_edit: Option<GitExternalEdit>,
    pub file_view: GitFileView,

    pub files: Vec<GitStatusItem>,
    pub file_state: ListState,

    pub branches: Vec<GitBranchItem>,
    pub remotes: Vec<GitRemoteItem>,
    pub branch_state: ListState,

    pub commits: Vec<GitCommitItem>,
    pub commit_state: ListState,

    pub graph: Vec<GraphRow>,
    pub graph_state: ListState,

    /// Changed files of the selected commit in the Log view.
    pub commit_files: Vec<CommitFileItem>,
    pub commit_file_state: ListState,
    /// Hash for which `commit_files` were loaded (guards stale async replies).
    pub commit_detail_hash: Option<String>,
    /// Commit header metadata (hash / author / date / full message) for the
    /// selected Log commit, rendered above the changed files and diff.
    pub commit_meta: Option<CommitMeta>,
    /// True while a `git show` request for the selected commit is in flight.
    pub commit_loading: bool,
    /// Rendered geometry of the Log detail changed-files list (wheel routing).
    pub commit_files_area: Rect,
    /// Horizontal column offset of the Log detail changed-files list.
    pub commit_files_hscroll: u16,
    /// Widest changed-file row, refreshed on render to clamp horizontal scroll.
    pub commit_files_max_width: u16,

    /// Inline commit message draft edited in the Files view commit box.
    pub commit_message: String,
    /// Rendered geometry of the inline commit message box (wheel/click routing).
    pub commit_box_area: Rect,
    /// Set when an inline commit box submission is in flight so the draft is
    /// cleared only after Git reports success.
    pub pending_commit_clear: bool,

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
    /// Horizontal column offset for side-by-side diff / conflict code panes.
    pub detail_horizontal_scroll: u16,
    /// Last rendered detail pane geometry (used for pointer wheel routing).
    pub detail_area: Rect,
    /// Visible rows and code columns in the detail pane, plus the widest code
    /// line in the current page, refreshed on render to clamp scrolling.
    pub detail_viewport_rows: u16,
    pub detail_code_width: u16,
    pub detail_max_line_width: u16,
    /// Lines per diff page (0 = pagination disabled, scroll freely).
    pub detail_page_size: u16,
    pub detail_page: usize,
    pub detail_pages: usize,
    /// Unified diff parsed into aligned old/new rows for the side-by-side view.
    pub compare_rows: Vec<CompareRow>,
    /// Three sides of the selected conflicted file (ours / result / theirs).
    pub conflict_sides: Option<ConflictSides>,
    /// Cached rendered diff/conflict panes for the current page.
    pub compare_render_cache: CompareRenderCache,
    /// Whether the Files list groups entries by directory.
    pub file_group_dirs: bool,
    /// Collapsed directory paths (full path with trailing slash).
    pub collapsed_dirs: Vec<String>,
    /// Visible Files list rows (flat or directory-grouped).
    pub file_rows: Vec<FileRow>,

    pub(crate) pending_g: bool,
    pub(crate) pending_d: bool,
    pub(crate) pending_ctrl_w: bool,
    /// True while an AI request for the active modal is in flight.
    pub ai_pending: bool,
    /// Monotonic AI request id; replies with an older id are discarded.
    pub ai_request_seq: u64,

    /// Ahead / behind of the current branch vs its upstream (header status).
    pub ahead: usize,
    pub behind: usize,
    /// Age label of `.git/FETCH_HEAD`, when the repo was fetched before.
    pub last_fetch: Option<String>,

    /// Grouped Local / Remote / Tags rows of the Branches list.
    pub branch_rows: Vec<BranchRow>,
    /// Case-insensitive branch name filter.
    pub branch_filter: String,

    /// Active Log scope (all / current branch / user / ref / reflog / file).
    pub log_scope: LogScope,
    /// Refs listed when `log_scope` is `All`: local branches or remote ones.
    pub log_ref_side: LogRefSide,
    /// Commit message search (`git log --grep`).
    pub log_filter: String,
    /// Current commit page size; grows when scrolling to the bottom.
    pub log_limit: usize,
    pub log_loading: bool,
    /// Latest Log request id; older replies are discarded.
    pub log_request_seq: u64,

    /// When true the Commit box runs `git commit --amend`.
    pub amend: bool,
    /// Recent full commit messages recalled with ↑ / ↓ in the commit box.
    pub commit_history: Vec<String>,
    pub commit_history_idx: Option<usize>,
    /// `.gitmessage` or `commit.template` content preloaded as a draft.
    pub commit_template: Option<String>,

    /// Diff options toggled in the Files view.
    pub ignore_ws: bool,
    pub expanded_context: bool,
    /// Inline blame line under the diff for the current scroll row.
    pub inline_blame: bool,
    pub inline_blame_lines: Vec<BlameLine>,
    pub inline_blame_path: String,

    /// Changed files of the selected stash (left sub-pane of the Stashes view).
    pub stash_files: Vec<CommitFileItem>,
    pub stash_file_state: ListState,
    /// Stash index for which `stash_files` were loaded.
    pub stash_files_index: Option<usize>,
    pub stash_include_untracked: bool,

    /// Selected conflict hunk inside `conflict_sides.result`.
    pub conflict_hunk: usize,
    /// Focused pane of the three-pane merge conflict view.
    pub conflict_pane: ConflictPane,
    /// Cursor row inside the focused conflict pane (0-based).
    pub conflict_cursor: usize,
    /// Whether Ours / Theirs was edited in the conflict editor; a background
    /// refresh must not overwrite user edits on that side.
    pub conflict_ours_dirty: bool,
    pub conflict_theirs_dirty: bool,
    /// Undo stack for conflict resolutions (`u`).
    pub conflict_undo: Vec<ConflictUndoState>,
    /// Conflict hunks already resolved, kept so their side arrows stay
    /// clickable for switching sides in place.
    pub conflict_resolved: Vec<ResolvedConflictHunk>,
    /// Set when an operation stopped on conflicts; the next snapshot opens the
    /// first conflicted file in the three-pane merge view.
    pub(crate) pending_conflict_merge: bool,

    /// Status (branch / ahead-behind / dirty) of every registered repository.
    pub repo_statuses: Vec<RepoStatus>,

    /// Remote sync operation running in the background (header spinner).
    pub remote_busy: Option<GitRemoteOp>,
    /// Current frame of the header spinner, advanced on every UI tick.
    pub spinner_frame: usize,
}

/// Background remote operation that shows a spinner beside the branch badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitRemoteOp {
    Pull,
    Push,
}

impl GitModule {
    pub fn new(tx: &mpsc::UnboundedSender<Action>) -> Self {
        let mut module = Self {
            is_repo: false,
            repo_error: None,
            repo_name: String::new(),
            branch: String::new(),
            registered_repos: Vec::new(),
            sub_tab: GitSubTab::Files,
            extra_sub_tab: GitSubTab::Log,
            log_mode: GitLogMode::Graph,
            focus: GitFocus::List,
            input_mode: GitInputMode::Normal,
            external_edit: None,
            file_view: GitFileView::Diff,
            files: Vec::new(),
            file_state: ListState::default(),
            branches: Vec::new(),
            remotes: Vec::new(),
            branch_state: ListState::default(),
            commits: Vec::new(),
            commit_state: ListState::default(),
            graph: Vec::new(),
            graph_state: ListState::default(),
            commit_files: Vec::new(),
            commit_file_state: ListState::default(),
            commit_detail_hash: None,
            commit_meta: None,
            commit_loading: false,
            commit_files_area: Rect::ZERO,
            commit_files_hscroll: 0,
            commit_files_max_width: 0,
            commit_message: String::new(),
            commit_box_area: Rect::ZERO,
            pending_commit_clear: false,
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
            detail_horizontal_scroll: 0,
            detail_area: Rect::ZERO,
            detail_viewport_rows: 0,
            detail_code_width: 0,
            detail_max_line_width: 0,
            detail_page_size: CMP_DETAIL_DEFAULT_PAGE_SIZE,
            detail_page: 0,
            detail_pages: 1,
            compare_rows: Vec::new(),
            conflict_sides: None,
            compare_render_cache: CompareRenderCache::default(),
            file_group_dirs: false,
            collapsed_dirs: Vec::new(),
            file_rows: Vec::new(),
            pending_g: false,
            pending_d: false,
            pending_ctrl_w: false,
            ai_pending: false,
            ai_request_seq: 0,
            ahead: 0,
            behind: 0,
            last_fetch: None,
            branch_rows: Vec::new(),
            branch_filter: String::new(),
            log_scope: LogScope::All,
            log_ref_side: LogRefSide::Local,
            log_filter: String::new(),
            log_limit: LOG_LIMIT_DEFAULT,
            log_loading: false,
            log_request_seq: 0,
            amend: false,
            commit_history: Vec::new(),
            commit_history_idx: None,
            commit_template: None,
            ignore_ws: false,
            expanded_context: false,
            inline_blame: false,
            inline_blame_lines: Vec::new(),
            inline_blame_path: String::new(),
            stash_files: Vec::new(),
            stash_file_state: ListState::default(),
            stash_files_index: None,
            stash_include_untracked: false,
            conflict_hunk: 0,
            conflict_pane: ConflictPane::Ours,
            conflict_cursor: 0,
            conflict_ours_dirty: false,
            conflict_theirs_dirty: false,
            conflict_undo: Vec::new(),
            conflict_resolved: Vec::new(),
            pending_conflict_merge: false,
            repo_statuses: Vec::new(),
            remote_busy: None,
            spinner_frame: 0,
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

    /// Number of aligned rows currently rendered in the detail pane.
    pub fn visible_line_count(&self) -> usize {
        if self.sub_tab == GitSubTab::Files
            && let Some(sides) = &self.conflict_sides
        {
            return sides.line_count();
        }
        if !self.compare_rows.is_empty() {
            return self.compare_rows.len();
        }
        self.detail_line_count()
    }

    /// Number of rows in the current detail page (before vertical scrolling).
    pub fn page_line_count(&self) -> usize {
        let total = self.visible_line_count();
        if self.detail_pages > 1 && self.detail_page_size > 0 {
            let start = (self.detail_page * self.detail_page_size as usize).min(total);
            (start + self.detail_page_size as usize).min(total) - start
        } else {
            total
        }
    }

    pub fn max_detail_horizontal_scroll(&self) -> u16 {
        if self.detail_code_width == 0 {
            return 0;
        }
        self.detail_max_line_width
            .saturating_sub(self.detail_code_width)
    }

    pub fn max_commit_files_hscroll(&self) -> u16 {
        if self.commit_files_area.width == 0 {
            return 0;
        }
        self.commit_files_max_width
            .saturating_sub(self.commit_files_area.width)
    }

    pub fn scroll_commit_files_horizontal(&mut self, delta: isize) {
        let max = self.max_commit_files_hscroll() as isize;
        let next = (self.commit_files_hscroll as isize + delta).clamp(0, max);
        self.commit_files_hscroll = next as u16;
    }

    pub fn set_commit_files_geometry(&mut self, area: Rect, max_width: u16) {
        self.commit_files_area = area;
        self.commit_files_max_width = max_width;
        self.commit_files_hscroll = self
            .commit_files_hscroll
            .min(self.max_commit_files_hscroll());
    }

    pub fn max_detail_vertical_scroll(&self) -> u16 {
        if self.detail_viewport_rows == 0 {
            return 0;
        }
        self.page_line_count()
            .saturating_sub(self.detail_viewport_rows as usize)
            .min(u16::MAX as usize) as u16
    }

    pub fn clamp_detail_scrolls(&mut self) {
        self.detail_scroll = self.detail_scroll.min(self.max_detail_vertical_scroll());
        self.detail_horizontal_scroll = self
            .detail_horizontal_scroll
            .min(self.max_detail_horizontal_scroll());
    }

    /// Update rendered detail geometry, adapt pagination to viewport height
    /// and clamp any out-of-range scroll offsets.
    pub fn set_detail_viewport(&mut self, area: Rect, viewport_rows: u16, code_width: u16) {
        self.detail_area = area;
        self.detail_viewport_rows = viewport_rows;
        self.detail_code_width = code_width;
        if viewport_rows > 0 {
            let page_size = viewport_rows.saturating_mul(CMP_DETAIL_PAGE_FACTOR);
            if self.detail_page_size != page_size {
                self.detail_page_size = page_size;
                self.invalidate_compare_cache();
                self.recalc_detail_pages();
            }
        }
        self.clamp_detail_scrolls();
    }

    /// Record the widest rendered code line in the current page.
    pub fn set_detail_max_line_width(&mut self, width: u16) {
        self.detail_max_line_width = width;
        self.clamp_detail_scrolls();
    }

    pub fn recalc_detail_pages(&mut self) {
        let lines = self.visible_line_count();
        if self.detail_page_size == 0 || lines <= self.detail_page_size as usize {
            self.detail_pages = 1;
            self.detail_page = 0;
        } else {
            self.detail_pages = lines.div_ceil(self.detail_page_size as usize).max(1);
            self.detail_page = self.detail_page.min(self.detail_pages - 1);
        }
        self.clamp_detail_scrolls();
    }

    pub fn invalidate_compare_cache(&mut self) {
        self.compare_render_cache = CompareRenderCache::default();
    }

    /// Replace the detail text and refresh its side-by-side representation.
    pub fn set_detail_text(&mut self, text: String) {
        self.compare_rows = parse_compare_rows(&text);
        self.detail_text = text;
        self.detail_horizontal_scroll = 0;
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
    }

    pub(crate) fn apply_conflict_sides(&mut self, sides: ConflictSides) {
        self.conflict_sides = Some(sides);
        self.reset_conflict_state();
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
    }

    /// Refresh the Ours / Theirs sides of the conflict view while keeping the
    /// Final Result edits (and undo history) the user already made. Used when
    /// a reload arrives for the conflict view that is currently on screen.
    pub(crate) fn refresh_conflict_sides(&mut self, sides: ConflictSides) {
        if let Some(current) = &mut self.conflict_sides {
            if !self.conflict_ours_dirty {
                current.ours = sides.ours;
            }
            if !self.conflict_theirs_dirty {
                current.theirs = sides.theirs;
            }
        } else {
            self.apply_conflict_sides(sides);
            return;
        }
        self.clamp_conflict_cursor();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
        self.scroll_conflict_cursor_into_view();
    }

    /// Whether the conflict view currently on screen belongs to `path`.
    pub fn conflict_view_for(&self, path: &str) -> bool {
        self.conflict_sides
            .as_ref()
            .is_some_and(|sides| sides.path == path)
    }

    pub(crate) fn clear_conflict_sides(&mut self) {
        self.conflict_sides = None;
        self.reset_conflict_state();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
    }

    pub(crate) fn reset_conflict_state(&mut self) {
        self.conflict_hunk = 0;
        self.conflict_pane = ConflictPane::Ours;
        self.conflict_cursor = 0;
        self.conflict_ours_dirty = false;
        self.conflict_theirs_dirty = false;
        self.conflict_undo.clear();
        self.conflict_resolved.clear();
    }

    /// Number of rows in the currently focused conflict pane.
    pub fn conflict_pane_len(&self) -> usize {
        let Some(sides) = &self.conflict_sides else {
            return 0;
        };
        match self.conflict_pane {
            ConflictPane::Ours => sides.ours.len(),
            ConflictPane::Result => sides.result.len(),
            ConflictPane::Theirs => sides.theirs.len(),
        }
    }

    pub fn clamp_conflict_cursor(&mut self) {
        let len = self.conflict_pane_len();
        self.conflict_cursor = if len == 0 {
            0
        } else {
            self.conflict_cursor.min(len - 1)
        };
    }

    /// Keep the conflict cursor inside the visible viewport, switching pages
    /// when pagination is active.
    pub fn scroll_conflict_cursor_into_view(&mut self) {
        let viewport = self.detail_viewport_rows as usize;
        if viewport == 0 {
            return;
        }
        if self.detail_pages > 1 && self.detail_page_size > 0 {
            let page_size = self.detail_page_size as usize;
            let page = (self.conflict_cursor / page_size).min(self.detail_pages.saturating_sub(1));
            if page != self.detail_page {
                self.detail_page = page;
                self.detail_scroll = 0;
                self.invalidate_compare_cache();
            }
            let local = self
                .conflict_cursor
                .saturating_sub(self.detail_page * page_size);
            let scroll = self.detail_scroll as usize;
            if local < scroll {
                self.detail_scroll = local as u16;
            } else if local >= scroll + viewport {
                self.detail_scroll = (local + 1 - viewport) as u16;
            }
        } else {
            let scroll = self.detail_scroll as usize;
            if self.conflict_cursor < scroll {
                self.detail_scroll = self.conflict_cursor as u16;
            } else if self.conflict_cursor >= scroll + viewport {
                self.detail_scroll = (self.conflict_cursor + 1 - viewport) as u16;
            }
        }
        self.clamp_detail_scrolls();
    }

    pub fn move_conflict_cursor(&mut self, delta: isize) {
        let len = self.conflict_pane_len();
        if len == 0 {
            self.conflict_cursor = 0;
            return;
        }
        let next = (self.conflict_cursor as isize)
            .saturating_add(delta)
            .clamp(0, len as isize - 1) as usize;
        if next == self.conflict_cursor {
            return;
        }
        self.conflict_cursor = next;
        self.scroll_conflict_cursor_into_view();
        self.invalidate_compare_cache();
    }

    /// Select a pane and line row from a mouse click in the conflict view.
    /// Focusing the Result pane also selects the conflict hunk under the
    /// cursor so `h` / `l` / `b` act on the hunk the user clicked.
    pub fn select_conflict_row(&mut self, pane: ConflictPane, row: usize) {
        if self.conflict_sides.is_none() {
            return;
        }
        self.focus = GitFocus::Detail;
        self.conflict_pane = pane;
        self.conflict_cursor = row;
        self.clamp_conflict_cursor();
        if pane == ConflictPane::Result {
            let target = self.conflict_sides.as_ref().and_then(|sides| {
                let hunks = super::compare::parse_conflict_hunks(&sides.result);
                hunks.iter().position(|hunk| {
                    self.conflict_cursor >= hunk.start && self.conflict_cursor <= hunk.end
                })
            });
            if let Some(index) = target {
                self.conflict_hunk = index;
            }
        }
        self.invalidate_compare_cache();
    }

    pub fn cycle_conflict_pane(&mut self, forward: bool) {
        self.conflict_pane = if forward {
            self.conflict_pane.next()
        } else {
            self.conflict_pane.prev()
        };
        self.clamp_conflict_cursor();
        if self.conflict_pane == ConflictPane::Result
            && let Some(sides) = &self.conflict_sides
        {
            let hunks = super::compare::parse_conflict_hunks(&sides.result);
            if let Some(hunk) = hunks.get(self.conflict_hunk) {
                self.conflict_cursor = hunk.start;
            }
        }
        self.scroll_conflict_cursor_into_view();
        self.invalidate_compare_cache();
    }

    pub fn push_conflict_undo(&mut self) {
        let Some(sides) = &self.conflict_sides else {
            return;
        };
        self.conflict_undo.push(ConflictUndoState {
            ours: sides.ours.clone(),
            result: sides.result.clone(),
            theirs: sides.theirs.clone(),
            hunk: self.conflict_hunk,
            ours_dirty: self.conflict_ours_dirty,
            theirs_dirty: self.conflict_theirs_dirty,
            resolved: self.conflict_resolved.clone(),
        });
        if self.conflict_undo.len() > CONFLICT_UNDO_LIMIT {
            self.conflict_undo.remove(0);
        }
    }

    /// Restore the latest undo snapshot. Returns `false` when nothing is
    /// recorded.
    pub fn undo_conflict(&mut self) -> bool {
        let Some(state) = self.conflict_undo.pop() else {
            return false;
        };
        let Some(sides) = &mut self.conflict_sides else {
            return false;
        };
        sides.ours = state.ours;
        sides.result = state.result;
        sides.theirs = state.theirs;
        self.conflict_hunk = state.hunk;
        self.conflict_ours_dirty = state.ours_dirty;
        self.conflict_theirs_dirty = state.theirs_dirty;
        self.conflict_resolved = state.resolved;
        self.clamp_conflict_cursor();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
        self.scroll_conflict_cursor_into_view();
        true
    }

    /// Rebuild the visible Files rows after a snapshot/grouping/collapse change.
    pub(crate) fn rebuild_file_rows(&mut self) {
        self.file_rows =
            build_status_file_rows(&self.files, self.file_group_dirs, &self.collapsed_dirs);
    }

    /// Rebuild the grouped Branches rows after a snapshot/filter change,
    /// keeping the previously selected branch when it is still visible.
    pub(crate) fn rebuild_branch_rows(&mut self) {
        let selected_name = self.selected_branch().map(|b| b.name);
        self.branch_rows = build_branch_rows(&self.branches, &self.branch_filter);
        let target = selected_name.and_then(|name| self.branch_row_for(&name));
        match target.or_else(|| self.first_branch_row()) {
            Some(row) => self.branch_state.select(Some(row)),
            None => self.branch_state.select(None),
        }
    }

    fn branch_row_for(&self, name: &str) -> Option<usize> {
        self.branch_rows.iter().position(|row| match row {
            BranchRow::Item(idx) => self.branches.get(*idx).is_some_and(|b| b.name == name),
            BranchRow::Section(..) => false,
        })
    }

    fn first_branch_row(&self) -> Option<usize> {
        self.branch_rows
            .iter()
            .position(|row| matches!(row, BranchRow::Item(_)))
    }

    /// Select a branch row by name, falling back to the first selectable row.
    pub(crate) fn choose_branch(&mut self, name: &str) {
        let row = self
            .branch_row_for(name)
            .or_else(|| self.first_branch_row());
        self.branch_state.select(row);
    }

    /// Branch item under the Branches selection (section rows yield None).
    pub(crate) fn selected_branch(&self) -> Option<GitBranchItem> {
        let row = self.branch_state.selected()?;
        if self.branch_rows.is_empty() {
            return self.branches.get(row).cloned();
        }
        match self.branch_rows.get(row) {
            Some(BranchRow::Item(idx)) => self.branches.get(*idx).cloned(),
            _ => None,
        }
    }

    /// Bottom pane of the stacked sidebar: Log is always shown there except
    /// while Stashes / Worktrees temporarily replace it.
    pub(crate) fn sidebar_extra_tab(&self) -> GitSubTab {
        match self.sub_tab {
            GitSubTab::Stashes | GitSubTab::Worktrees => self.sub_tab,
            GitSubTab::Files | GitSubTab::Branches | GitSubTab::Log => GitSubTab::Log,
        }
    }

    /// Switch the active sub-tab and remember the secondary slot when relevant.
    pub(crate) fn set_sub_tab(&mut self, tab: GitSubTab) {
        self.sub_tab = tab;
        if tab.is_secondary() {
            self.extra_sub_tab = tab;
        }
    }

    /// Restore the directory view state from the persisted session.
    pub fn restore_tree(&mut self, grouped: bool, collapsed: Vec<String>) {
        self.file_group_dirs = grouped;
        self.collapsed_dirs = collapsed;
        self.rebuild_file_rows();
    }

    pub fn session_tree_snapshot(&self) -> (bool, Vec<String>) {
        (self.file_group_dirs, self.collapsed_dirs.clone())
    }

    /// Toggle between the flat list and the directory-grouped list.
    pub fn toggle_file_grouping(&mut self) -> bool {
        self.file_group_dirs = !self.file_group_dirs;
        let selected_file = self.selected_file_index();
        self.rebuild_file_rows();
        let row = selected_file
            .and_then(|idx| row_for_file(&self.file_rows, idx))
            .or_else(|| self.file_rows.iter().position(|r| r.file_index().is_some()));
        self.file_state.select(row);
        self.file_group_dirs
    }

    /// Toggle a directory row's collapsed state, keeping selection stable.
    pub fn toggle_dir(&mut self, path: &str) {
        if let Some(pos) = self.collapsed_dirs.iter().position(|p| p == path) {
            self.collapsed_dirs.remove(pos);
        } else {
            self.collapsed_dirs.push(path.to_string());
        }
        let previous = self.selected_file_index();
        self.rebuild_file_rows();
        let row = previous
            .and_then(|idx| row_for_file(&self.file_rows, idx))
            .or_else(|| {
                self.file_rows.iter().position(|r| match r {
                    FileRow::Dir { path: p, .. } => p == path,
                    FileRow::File { .. } | FileRow::Section { .. } => false,
                })
            });
        self.file_state.select(row);
    }

    /// Index into `files` for the currently selected list row.
    pub(crate) fn selected_file_index(&self) -> Option<usize> {
        if self.file_rows.is_empty() {
            return self.file_state.selected();
        }
        self.file_state
            .selected()
            .and_then(|row| self.file_rows.get(row))
            .and_then(FileRow::file_index)
    }

    pub(crate) fn selected_file(&self) -> Option<GitStatusItem> {
        self.selected_file_index()
            .and_then(|idx| self.files.get(idx))
            .cloned()
    }

    /// Path of the selected directory row, if any.
    pub(crate) fn selected_dir(&self) -> Option<String> {
        match self
            .file_state
            .selected()
            .and_then(|r| self.file_rows.get(r))
        {
            Some(FileRow::Dir { path, .. }) => Some(path.clone()),
            _ => None,
        }
    }

    /// Whether the currently selected row lives under the Staged changes
    /// section (directory rows appear once per section).
    pub(crate) fn selected_row_in_staged_section(&self) -> bool {
        let Some(row) = self.file_state.selected() else {
            return false;
        };
        let end = row.min(self.file_rows.len().saturating_sub(1));
        self.file_rows[..=end].iter().rev().find_map(|r| match r {
            FileRow::Section { label } => Some(*label == LABEL_STAGED_CHANGES),
            _ => None,
        }) == Some(true)
    }

    /// Pattern for `i` (add to .gitignore): directory rows keep their trailing
    /// slash, file rows use the repository-relative path.
    pub(crate) fn selected_gitignore_path(&self) -> Option<String> {
        self.selected_dir()
            .or_else(|| self.selected_file().map(|f| f.path))
    }

    /// List row index for a given file index (used when restoring selection).
    fn row_for(&self, file_index: usize) -> Option<usize> {
        if self.file_rows.is_empty() {
            return Some(file_index);
        }
        row_for_file(&self.file_rows, file_index)
    }

    pub fn next_detail_page(&mut self) {
        if self.detail_page + 1 < self.detail_pages {
            self.detail_page += 1;
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.invalidate_compare_cache();
        }
    }

    pub fn prev_detail_page(&mut self) {
        if self.detail_page > 0 {
            self.detail_page -= 1;
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.invalidate_compare_cache();
        }
    }

    pub fn scroll_detail_horizontal(&mut self, delta: isize) {
        let next = (self.detail_horizontal_scroll as isize)
            .saturating_add(delta)
            .max(0);
        self.detail_horizontal_scroll = next.min(u16::MAX as isize) as u16;
        self.clamp_detail_scrolls();
    }

    pub fn scroll_detail_vertical(&mut self, delta: isize) {
        let next = (self.detail_scroll as isize).saturating_add(delta).max(0);
        self.detail_scroll = next.min(u16::MAX as isize) as u16;
        self.clamp_detail_scrolls();
    }

    /// Focus the Files view and select the given changed file path (if present).
    pub fn select_file(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(pos) = self.files.iter().position(|f| f.path == path) else {
            return;
        };
        self.set_sub_tab(GitSubTab::Files);
        self.focus = GitFocus::List;
        let row = self.row_for(pos);
        self.file_state.select(row);
        self.load_selected_detail(tx);
    }

    /// Focus the Branches view and select the given branch (if present).
    pub fn select_branch(&mut self, name: &str) {
        if !self.branches.iter().any(|b| b.name == name) {
            return;
        }
        self.set_sub_tab(GitSubTab::Branches);
        self.focus = GitFocus::List;
        self.branch_rows = build_branch_rows(&self.branches, &self.branch_filter);
        self.choose_branch(name);
    }

    pub fn restore_session(&mut self, sub_tab: Option<&str>, focus: Option<&str>) {
        if sub_tab == Some(LEGACY_TAB_KEY_GRAPH) {
            self.sub_tab = GitSubTab::Log;
            self.log_mode = GitLogMode::Graph;
            self.extra_sub_tab = GitSubTab::Log;
        } else if let Some(tab) = sub_tab.and_then(GitSubTab::from_key) {
            self.sub_tab = tab;
            if tab.is_secondary() {
                self.extra_sub_tab = tab;
            }
        }
        // The inline commit box is intentionally not restored as the active
        // focus: an empty editor capturing keys on startup would trap input.
        self.focus = match focus {
            Some(FOCUS_KEY_DETAIL) => GitFocus::Detail,
            _ => GitFocus::List,
        };
    }

    pub fn restore_session_snapshot(&mut self, snapshot: &GitSessionSnapshot) {
        let legacy_graph = snapshot.sub_tab == LEGACY_TAB_KEY_GRAPH
            || snapshot.extra_sub_tab == LEGACY_TAB_KEY_GRAPH;
        self.restore_session(
            (!snapshot.sub_tab.is_empty()).then_some(snapshot.sub_tab.as_str()),
            (!snapshot.focus.is_empty()).then_some(snapshot.focus.as_str()),
        );
        self.restore_session_extras(snapshot);
        self.log_mode = if legacy_graph || snapshot.log_graph {
            GitLogMode::Graph
        } else {
            GitLogMode::List
        };
    }

    /// Restore sidebar selections and detail scroll offsets from the session.
    pub fn restore_session_extras(&mut self, snapshot: &GitSessionSnapshot) {
        if snapshot.extra_sub_tab == LEGACY_TAB_KEY_GRAPH {
            self.extra_sub_tab = GitSubTab::Log;
        } else if let Some(tab) = GitSubTab::from_key(&snapshot.extra_sub_tab)
            && tab.is_secondary()
        {
            self.extra_sub_tab = tab;
        }
        // Sessions saved before Log/Graph merged stored six selections; drop
        // the standalone Graph slot so Stashes/Worktrees realign.
        let mut selections: Vec<usize> = snapshot.selections.clone();
        if selections.len() == LEGACY_GIT_SELECTIONS_LEN {
            selections.remove(LEGACY_GIT_SELECTIONS_LOG_GRAPH_INDEX);
        }
        let states: [&mut ListState; 5] = [
            &mut self.file_state,
            &mut self.branch_state,
            &mut self.commit_state,
            &mut self.stash_state,
            &mut self.worktree_state,
        ];
        for (state, &selected) in states.into_iter().zip(selections.iter()) {
            state.select(Some(selected));
        }
        self.detail_scroll = snapshot.detail_scroll;
        self.detail_horizontal_scroll = snapshot.detail_horizontal_scroll;
        self.detail_page = snapshot.detail_page;
    }

    pub fn session_snapshot(&self) -> GitSessionSnapshot {
        let states: [&ListState; 5] = [
            &self.file_state,
            &self.branch_state,
            &self.commit_state,
            &self.stash_state,
            &self.worktree_state,
        ];
        GitSessionSnapshot {
            sub_tab: self.sub_tab.key().to_string(),
            focus: self.focus.key().to_string(),
            extra_sub_tab: self.extra_sub_tab.key().to_string(),
            log_graph: self.log_mode.is_graph(),
            selections: states.iter().map(|s| s.selected().unwrap_or(0)).collect(),
            detail_scroll: self.detail_scroll,
            detail_horizontal_scroll: self.detail_horizontal_scroll,
            detail_page: self.detail_page,
        }
    }

    pub fn restore_repos(&mut self, repos: Vec<String>) {
        self.registered_repos = repos;
    }

    pub fn register_repo(&mut self, path: String) {
        if !path.is_empty() && !self.registered_repos.contains(&path) {
            self.registered_repos.push(path);
        }
    }

    pub(crate) fn refresh(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let snap_tx = tx.clone();
        tokio::spawn(async move {
            let res = load_snapshot().await;
            let _ = snap_tx.send(Action::Git(GitAction::SnapshotLoaded(res)));
        });
        let helpers_tx = tx.clone();
        tokio::spawn(async move {
            let messages = load_commit_history(COMMIT_HISTORY_LIMIT).await;
            let template = load_commit_template().await;
            let _ = helpers_tx.send(Action::Git(GitAction::CommitHelpersLoaded {
                messages,
                template,
            }));
        });
        self.spawn_repo_statuses(tx);
    }

    /// Load branch / ahead-behind / dirty status of every registered repo.
    pub(crate) fn spawn_repo_statuses(&self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let repos = self.registered_repos.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let statuses = load_repo_statuses(&repos).await;
            let _ = tx.send(Action::Git(GitAction::RepoStatusesLoaded(statuses)));
        });
    }

    pub(crate) fn diff_options(&self) -> DiffOptions {
        DiffOptions {
            ignore_ws: self.ignore_ws,
            context: if self.expanded_context {
                DIFF_CONTEXT_EXPANDED
            } else {
                DIFF_CONTEXT_DEFAULT
            },
        }
    }

    pub(crate) fn selected_stash(&self) -> Option<GitStashItem> {
        self.stash_state
            .selected()
            .and_then(|idx| self.stashes.get(idx))
            .cloned()
    }

    pub(crate) fn reset_stash_files(&mut self, index: usize) {
        self.stash_files.clear();
        self.stash_file_state = ListState::default();
        self.stash_files_index = Some(index);
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.set_detail_text(MSG_STASH_FILES_LOADING.to_string());
    }

    pub(crate) fn apply_stash_files(
        &mut self,
        index: usize,
        files: Vec<CommitFileItem>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.sub_tab != GitSubTab::Stashes
            || self.selected_stash().map(|s| s.index) != Some(index)
        {
            return;
        }
        let empty = files.is_empty();
        self.stash_files = files;
        self.stash_files_index = Some(index);
        self.stash_file_state = ListState::default();
        if empty {
            let tx = tx.clone();
            tokio::spawn(async move {
                let res = stash_show(index).await;
                let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
            });
            return;
        }
        self.stash_file_state.select(Some(0));
        self.select_stash_file(0);
    }

    /// Show the patch of one changed file inside the selected stash.
    pub(crate) fn select_stash_file(&mut self, idx: usize) {
        let Some(file) = self.stash_files.get(idx) else {
            return;
        };
        self.stash_file_state.select(Some(idx));
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.set_detail_text(file.patch.clone());
    }

    pub(crate) fn move_stash_file(&mut self, delta: isize) {
        if self.stash_files.is_empty() {
            return;
        }
        let cur = self.stash_file_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, self.stash_files.len() as isize - 1) as usize;
        if next as isize != cur {
            self.select_stash_file(next);
        }
    }

    /// Selected changed-file path of the selected stash.
    pub(crate) fn selected_stash_file(&self) -> Option<String> {
        self.stash_file_state
            .selected()
            .and_then(|idx| self.stash_files.get(idx))
            .map(|f| f.path.clone())
    }

    /// Load blame for the current file when inline blame is enabled.
    pub(crate) fn load_inline_blame(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let changed = self.inline_blame_path != path;
        self.inline_blame_path = path.to_string();
        if changed {
            self.inline_blame_lines.clear();
        }
        if !self.inline_blame || tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let path = path.to_string();
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = crate::modules::git::client::load_blame(&path).await;
            let _ = tx.send(Action::Git(GitAction::InlineBlameLoaded {
                path,
                result: res,
            }));
        });
    }

    /// Line number (new side when possible) under the diff scroll position.
    pub(crate) fn inline_blame_line_no(&self) -> Option<usize> {
        if !self.inline_blame {
            return None;
        }
        let page_start = if self.detail_pages > 1 {
            self.detail_page * self.detail_page_size as usize
        } else {
            0
        };
        let row = page_start + self.detail_scroll as usize;
        if !self.compare_rows.is_empty() {
            let row = self.compare_rows.get(row)?;
            row.new_no.or(row.old_no)
        } else {
            None
        }
    }

    pub(crate) fn load_selected_detail(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        // Reloading the conflict view that is already on screen (snapshot
        // refresh, `:refresh`, `r`) must not drop the user's in-progress Final
        // Result edits or flip the pane to the plain diff comparison.
        let keep_conflict = self.sub_tab == GitSubTab::Files
            && self
                .selected_file()
                .filter(|item| item.is_conflicted())
                .is_some_and(|item| self.conflict_view_for(&item.path));
        if !keep_conflict {
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.detail_page = 0;
            self.clear_conflict_sides();
        }
        match self.sub_tab {
            GitSubTab::Files => {
                let Some(item) = self.selected_file() else {
                    self.set_detail_text(if self.selected_dir().is_some() {
                        LABEL_DIR_DETAIL_HINT.to_string()
                    } else {
                        MSG_CLEAN_TREE.to_string()
                    });
                    self.file_view = GitFileView::Diff;
                    return;
                };
                self.file_view = GitFileView::Diff;
                let path = item.path.clone();
                self.load_inline_blame(&path, tx);
                if item.is_conflicted() {
                    let conflict_tx = tx.clone();
                    tokio::spawn(async move {
                        let res = load_conflict_sides(&path).await;
                        let _ = conflict_tx.send(Action::Git(GitAction::ConflictSidesLoaded {
                            path,
                            result: res,
                        }));
                    });
                }
                let opts = self.diff_options();
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res =
                        load_file_diff(&item.path, item.is_staged(), item.is_untracked(), &opts)
                            .await;
                    let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
                });
            }
            GitSubTab::Branches => {
                if let Some(b) = self.selected_branch() {
                    let mut info = format!(
                        "{LABEL_BRANCH_NAME}{}\n{LABEL_BRANCH_CURRENT}{}",
                        b.name, b.is_current
                    );
                    if !b.upstream.is_empty() {
                        info.push_str(&format!(
                            "\nUpstream: {} {}{} {}{}",
                            b.upstream, BRANCH_AHEAD_MARK, b.ahead, BRANCH_BEHIND_MARK, b.behind
                        ));
                        if b.gone {
                            info.push_str(&format!(" ({BRANCH_GONE_LABEL})"));
                        }
                    }
                    if b.kind == BranchKind::Remote
                        && let Some(remote) = remote_for_branch(&self.remotes, &b.name)
                    {
                        info.push_str(&format!(
                            "\n{LABEL_BRANCH_REMOTE}{}\n{LABEL_BRANCH_URL}{}\n{LABEL_BRANCH_PROTOCOL}{}",
                            remote.name,
                            remote.url,
                            remote_protocol_label(&remote.url)
                        ));
                        if let Some(push_url) = &remote.push_url {
                            info.push_str(&format!("\n{LABEL_BRANCH_PUSH_URL}{push_url}"));
                        }
                    }
                    info.push_str("\n\n");
                    info.push_str(HINT_BRANCH_CHECKOUT);
                    self.set_detail_text(info);
                } else if self.branches.is_empty() {
                    self.set_detail_text(String::new());
                }
            }
            GitSubTab::Log => {
                let Some(hash) = self.selected_commit_hash() else {
                    self.reset_commit_detail();
                    return;
                };
                if self.commit_detail_hash.as_deref() != Some(hash.as_str()) {
                    // New commit: drop the previous commit's files while loading.
                    self.reset_commit_detail();
                }
                self.commit_loading = true;
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = load_commit_show(&hash).await;
                    let _ = tx.send(Action::Git(GitAction::CommitDetailLoaded {
                        hash,
                        result: res,
                    }));
                });
            }
            GitSubTab::Stashes => {
                let Some(s) = self.selected_stash() else {
                    self.stash_files.clear();
                    self.stash_files_index = None;
                    self.set_detail_text(MSG_NO_STASHES.to_string());
                    return;
                };
                if self.stash_files_index == Some(s.index) && !self.stash_files.is_empty() {
                    let idx = self.stash_file_state.selected().unwrap_or(0);
                    self.select_stash_file(idx);
                    return;
                }
                self.reset_stash_files(s.index);
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = load_stash_files(s.index).await;
                    let _ = tx.send(Action::Git(GitAction::StashFilesLoaded {
                        index: s.index,
                        result: res,
                    }));
                });
            }
            GitSubTab::Worktrees => {
                if let Some(idx) = self.worktree_state.selected()
                    && let Some(w) = self.worktrees.get(idx)
                {
                    self.set_detail_text(
                        INFO_WORKTREE
                            .replace(PH_PATH, &w.path)
                            .replace(PH_BRANCH, &w.branch)
                            .replace(PH_HEAD, &w.head),
                    );
                } else {
                    self.set_detail_text(MSG_NO_WORKTREES.to_string());
                }
            }
        }
    }

    pub(crate) fn selected_commit_hash(&self) -> Option<String> {
        if self.sub_tab != GitSubTab::Log {
            return None;
        }
        match self.log_mode {
            GitLogMode::List => self
                .commit_state
                .selected()
                .and_then(|i| self.commits.get(i))
                .map(|c| c.hash.clone()),
            GitLogMode::Graph => self
                .graph_state
                .selected()
                .and_then(|i| self.graph.get(i))
                .map(|r| r.hash.clone()),
        }
    }

    pub(crate) fn current_list_len(&self) -> usize {
        match self.sub_tab {
            GitSubTab::Files => {
                if self.file_rows.is_empty() {
                    self.files.len()
                } else {
                    self.file_rows.len()
                }
            }
            GitSubTab::Branches => self.branch_rows.len(),
            GitSubTab::Log => match self.log_mode {
                GitLogMode::List => self.commits.len(),
                GitLogMode::Graph => self.graph.len(),
            },
            GitSubTab::Stashes => self.stashes.len(),
            GitSubTab::Worktrees => self.worktrees.len(),
        }
    }

    pub(crate) fn current_list_state_mut(&mut self) -> &mut ListState {
        match self.sub_tab {
            GitSubTab::Files => &mut self.file_state,
            GitSubTab::Branches => &mut self.branch_state,
            GitSubTab::Log => match self.log_mode {
                GitLogMode::List => &mut self.commit_state,
                GitLogMode::Graph => &mut self.graph_state,
            },
            GitSubTab::Stashes => &mut self.stash_state,
            GitSubTab::Worktrees => &mut self.worktree_state,
        }
    }

    /// Clear the commit changed-files state and detail text.
    pub(crate) fn reset_commit_detail(&mut self) {
        self.commit_files.clear();
        self.commit_file_state = ListState::default();
        self.commit_files_hscroll = 0;
        self.commit_detail_hash = None;
        self.commit_meta = None;
        self.commit_loading = false;
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.set_detail_text(String::new());
    }

    /// Apply a loaded `git show` result for the still-selected Log commit,
    /// preserving the selected changed file across refreshes when possible.
    pub(crate) fn apply_commit_detail(&mut self, hash: String, detail: CommitDetail) {
        let same_commit = self.commit_detail_hash.as_deref() == Some(hash.as_str());
        let previous_path = if same_commit {
            self.commit_file_state
                .selected()
                .and_then(|idx| self.commit_files.get(idx))
                .map(|f| f.path.clone())
        } else {
            None
        };
        self.commit_detail_hash = Some(hash);
        self.commit_loading = false;
        self.commit_meta = (!detail.meta.hash.is_empty()).then_some(detail.meta);
        self.commit_files = detail.files;
        self.commit_file_state = ListState::default();
        if !same_commit {
            self.commit_files_hscroll = 0;
        }
        if self.commit_files.is_empty() {
            self.set_detail_text(String::new());
            return;
        }
        let selected = previous_path
            .and_then(|path| self.commit_files.iter().position(|f| f.path == path))
            .unwrap_or(0);
        self.commit_file_state.select(Some(selected));
        let patch = self.commit_files[selected].patch.clone();
        if !same_commit {
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.detail_page = 0;
            self.commit_files_hscroll = 0;
        }
        self.set_detail_text(patch);
    }

    /// Select a changed file of the current commit and show its diff.
    pub(crate) fn select_commit_file(&mut self, idx: usize) {
        if idx >= self.commit_files.len() {
            return;
        }
        let changed = self.commit_file_state.selected() != Some(idx);
        self.commit_file_state.select(Some(idx));
        if !changed && !self.detail_text.is_empty() {
            return;
        }
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        let patch = self.commit_files[idx].patch.clone();
        self.set_detail_text(patch);
    }

    /// Move the changed-file selection in the Log detail pane.
    pub(crate) fn move_commit_file(&mut self, delta: isize) {
        if self.commit_files.is_empty() {
            return;
        }
        let cur = self.commit_file_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, self.commit_files.len() as isize - 1) as usize;
        if next as isize != cur {
            self.select_commit_file(next);
        }
    }

    /// Toggle the merged Log view between flat commit list and graph layout,
    /// keeping the same commit selected when it exists in both lists.
    pub(crate) fn toggle_log_mode(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab != GitSubTab::Log {
            return;
        }
        let current_hash = self.selected_commit_hash();
        self.log_mode = self.log_mode.toggled();
        let len = self.current_list_len();
        let index = current_hash
            .as_ref()
            .and_then(|hash| self.commit_index_for_hash(hash))
            .unwrap_or(0)
            .min(len.saturating_sub(1));
        if len == 0 {
            self.current_list_state_mut().select(None);
        } else {
            self.current_list_state_mut().select(Some(index));
        }
        if self.selected_commit_hash() != current_hash || self.commit_detail_hash.is_none() {
            self.load_selected_detail(tx);
        }
        let _ = tx.send(Action::Notify {
            message: if self.log_mode.is_graph() {
                MSG_LOG_MODE_GRAPH.to_string()
            } else {
                MSG_LOG_MODE_LIST.to_string()
            },
            is_error: false,
        });
    }

    fn commit_index_for_hash(&self, hash: &str) -> Option<usize> {
        match self.log_mode {
            GitLogMode::List => self.commits.iter().position(|c| c.hash == hash),
            GitLogMode::Graph => self.graph.iter().position(|r| r.hash == hash),
        }
    }

    /// Whether the row at `index` can hold the list selection (Files / Branches
    /// section headers are skipped by j/k and gg/G navigation).
    pub(crate) fn row_selectable(&self, index: usize) -> bool {
        match self.sub_tab {
            GitSubTab::Files if !self.file_rows.is_empty() => {
                self.file_rows.get(index).is_none_or(FileRow::is_selectable)
            }
            GitSubTab::Branches if !self.branch_rows.is_empty() => {
                matches!(self.branch_rows.get(index), Some(BranchRow::Item(_)))
            }
            _ => true,
        }
    }

    fn step_selectable(&self, start: usize, delta: isize) -> usize {
        let len = self.current_list_len();
        if len == 0 {
            return 0;
        }
        let start = start.min(len - 1);
        if delta == 0 {
            return start;
        }
        let dir = delta.signum();
        let target = (start as isize + delta).clamp(0, len as isize - 1) as usize;
        if self.row_selectable(target) {
            return target;
        }
        // The clamped target is a section header: continue past it in the
        // movement direction, then fall back toward the start (gg / G at a
        // leading or trailing header).
        let mut idx = target as isize + dir;
        while idx >= 0 && idx < len as isize {
            if self.row_selectable(idx as usize) {
                return idx as usize;
            }
            idx += dir;
        }
        let mut idx = target as isize - dir;
        while idx >= 0 && idx < len as isize {
            if self.row_selectable(idx as usize) {
                return idx as usize;
            }
            if idx == start as isize {
                break;
            }
            idx -= dir;
        }
        if self.row_selectable(start) {
            return start;
        }
        (0..len)
            .find(|&index| self.row_selectable(index))
            .unwrap_or(start)
    }

    pub(crate) fn move_selection(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        let len = self.current_list_len();
        if len == 0 {
            self.current_list_state_mut().select(None);
            return;
        }
        let cur = self.current_list_state_mut().selected().unwrap_or(0);
        let next = self.step_selectable(cur, delta);
        self.current_list_state_mut().select(Some(next));
        self.load_selected_detail(tx);
        self.maybe_load_more_log(tx);
    }

    /// Grow the Log window when the last loaded commit becomes selected.
    pub(crate) fn maybe_load_more_log(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab != GitSubTab::Log
            || self.log_loading
            || self.log_limit >= LOG_LIMIT_MAX
            || tokio::runtime::Handle::try_current().is_err()
        {
            return;
        }
        let len = self.current_list_len();
        let selected = self.current_list_state_mut().selected();
        if len == 0 || selected != Some(len - 1) || len < self.log_limit {
            return;
        }
        self.log_limit = (self.log_limit + LOG_LIMIT_STEP).min(LOG_LIMIT_MAX);
        self.reload_log(tx);
    }

    /// Reload the Log list with the current scope, filter and limit.
    pub(crate) fn reload_log(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        self.log_request_seq = self.log_request_seq.wrapping_add(1);
        self.log_loading = true;
        if !self.log_scope.uses_graph() {
            self.log_mode = GitLogMode::List;
        }
        let seq = self.log_request_seq;
        let limit = self.log_limit;
        let scope = self.log_scope.clone();
        let side = self.log_ref_side;
        let grep = self.log_filter.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = load_log(limit, &scope, side, &grep).await;
            let _ = tx.send(Action::Git(GitAction::LogLoaded { seq, result }));
        });
    }

    /// Replace the Log lists with a fresh scoped result, keeping selection.
    pub(crate) fn apply_log_data(
        &mut self,
        data: crate::modules::git::client::LogData,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let prev_hash = self.selected_commit_hash();
        self.log_loading = false;
        self.commits = data.commits;
        self.graph = data.graph;
        for (state, len) in [
            (&mut self.commit_state, self.commits.len()),
            (&mut self.graph_state, self.graph.len()),
        ] {
            if len == 0 {
                state.select(None);
            } else {
                let sel = state.selected().unwrap_or(0).min(len - 1);
                state.select(Some(sel));
            }
        }
        if let Some(hash) = prev_hash
            && let Some(idx) = self.commit_index_for_hash(&hash)
        {
            self.current_list_state_mut().select(Some(idx));
        }
        self.load_selected_detail(tx);
    }

    pub(crate) fn apply_snapshot(&mut self, snap: GitSnapshot, tx: &mpsc::UnboundedSender<Action>) {
        self.is_repo = true;
        self.repo_error = None;
        self.repo_name = snap.repo_name;
        self.branch = snap.branch;

        let prev_file = self.selected_file().map(|f| f.path);
        self.files = snap.files;
        self.rebuild_file_rows();
        if self.files.is_empty() {
            self.file_state.select(None);
            self.file_view = GitFileView::Diff;
        } else if let Some(pf) = prev_file {
            let pos = self.files.iter().position(|f| f.path == pf).unwrap_or(0);
            self.file_state.select(self.row_for(pos));
        } else {
            self.file_state.select(self.row_for(0));
        }
        if matches!(
            self.file_view,
            GitFileView::HunkStage { .. } | GitFileView::Blame { .. }
        ) {
            self.file_view = GitFileView::Diff;
        }

        let prev_branch = self.selected_branch().map(|b| b.name);
        self.branches = snap.branches;
        self.remotes = snap.remotes;
        self.branch_rows.clear();
        self.branch_state = ListState::default();
        self.rebuild_branch_rows();
        let target = prev_branch
            .filter(|name| self.branches.iter().any(|b| &b.name == name))
            .or_else(|| {
                self.branches
                    .iter()
                    .find(|b| b.is_current)
                    .map(|b| b.name.clone())
            });
        if let Some(name) = target {
            self.choose_branch(&name);
        } else if self.branches.is_empty() {
            self.branch_state.select(None);
        }

        self.commits = snap.commits;
        if self.commits.is_empty() {
            self.commit_state.select(None);
        } else if self.commit_state.selected().is_none() {
            self.commit_state.select(Some(0));
        } else if self.commit_state.selected().unwrap_or(0) >= self.commits.len() {
            self.commit_state.select(Some(self.commits.len() - 1));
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
        self.ahead = snap.ahead;
        self.behind = snap.behind;
        self.last_fetch = snap.last_fetch;

        self.prepare_conflict_merge_view();
        self.load_selected_detail(tx);
        if !self.log_scope.is_default()
            || self.log_ref_side.is_remote()
            || !self.log_filter.is_empty()
            || self.log_limit != LOG_LIMIT_DEFAULT
        {
            self.reload_log(tx);
        }
        self.spawn_repo_statuses(tx);
    }

    /// Consume `pending_conflict_merge` and focus the first conflicted file
    /// in the three-pane merge view. The caller loads its detail afterwards.
    pub(crate) fn prepare_conflict_merge_view(&mut self) {
        if !std::mem::take(&mut self.pending_conflict_merge) {
            return;
        }
        self.focus_first_conflict();
    }

    /// Select the first conflicted file in the three-pane merge view. Returns
    /// `false` when no conflicted file remains.
    pub(crate) fn focus_first_conflict(&mut self) -> bool {
        let Some(idx) = self.files.iter().position(|f| f.is_conflicted()) else {
            return false;
        };
        self.set_sub_tab(GitSubTab::Files);
        self.focus = GitFocus::Detail;
        self.file_view = GitFileView::Diff;
        self.file_state.select(self.row_for(idx));
        true
    }

    /// Open the hunk/line staging view for the selected file.
    pub(crate) fn open_hunk_stage(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.selected_file() else {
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
        let Some(item) = self.selected_file() else {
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

    /// Move the detail view to the next (`direction > 0`) or previous change
    /// block, crossing pages when the current page is paginated.
    pub(crate) fn jump_hunk(&mut self, direction: isize) {
        if direction == 0 {
            return;
        }
        let anchors: Vec<usize> = if !self.compare_rows.is_empty() {
            self.compare_rows
                .iter()
                .enumerate()
                .filter(|(_, row)| {
                    row.kind == CompareRowKind::Section
                        && row
                            .section
                            .as_deref()
                            .is_some_and(|s| s.starts_with(CMP_MARKER_HUNK))
                })
                .map(|(idx, _)| idx)
                .collect()
        } else {
            self.detail_text
                .lines()
                .enumerate()
                .filter(|(_, line)| line.starts_with(MARKER_HUNK))
                .map(|(idx, _)| idx)
                .collect()
        };
        if anchors.is_empty() {
            return;
        }
        let page_start = if self.detail_pages > 1 {
            self.detail_page * self.detail_page_size as usize
        } else {
            0
        };
        let current = page_start + self.detail_scroll as usize;
        let target = if direction > 0 {
            anchors.iter().find(|&&idx| idx > current).copied()
        } else {
            anchors.iter().rev().find(|&&idx| idx < current).copied()
        };
        let Some(target) = target else {
            return;
        };
        if self.detail_pages > 1 && self.detail_page_size > 0 {
            let page = target / self.detail_page_size as usize;
            let offset = target % self.detail_page_size as usize;
            if page != self.detail_page {
                self.detail_page = page.min(self.detail_pages.saturating_sub(1));
                self.invalidate_compare_cache();
            }
            self.detail_scroll = offset.min(u16::MAX as usize) as u16;
        } else {
            self.detail_scroll = target.min(u16::MAX as usize) as u16;
        }
        self.clamp_detail_scrolls();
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

    /// Start a push / pull in the background while the header shows a spinner.
    pub(crate) fn start_remote_op<F>(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
        op: GitRemoteOp,
        fut: F,
    ) where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        self.remote_busy = Some(op);
        self.spinner_frame = 0;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = fut.await;
            let _ = tx.send(Action::Git(GitAction::RemoteOperationFinished(res)));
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
