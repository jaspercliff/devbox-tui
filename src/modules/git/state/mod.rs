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

mod basics;
mod conflict;
mod loading;
mod operations;
mod selection;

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
