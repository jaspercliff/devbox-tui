//! Centralized string constants for the Git module (no magic values).

// ── Git executable & environment ───────────────────────────────────────────
pub const GIT_BIN: &str = "git";
pub const ENV_GIT_SEQUENCE_EDITOR: &str = "GIT_SEQUENCE_EDITOR";
pub const ENV_GIT_EDITOR: &str = "GIT_EDITOR";
pub const ENV_GIT_TERMINAL_PROMPT: &str = "GIT_TERMINAL_PROMPT";
pub const ENV_GIT_TERMINAL_PROMPT_OFF: &str = "0";
pub const ENV_GCM_INTERACTIVE: &str = "GCM_INTERACTIVE";
pub const ENV_GCM_INTERACTIVE_NEVER: &str = "never";
pub const EDITOR_NOOP: &str = "true";
pub const GIT_NON_INTERACTIVE_ENV: [(&str, &str); 2] = [
    (ENV_GIT_TERMINAL_PROMPT, ENV_GIT_TERMINAL_PROMPT_OFF),
    (ENV_GCM_INTERACTIVE, ENV_GCM_INTERACTIVE_NEVER),
];

// ── Hidden Git editor messages ─────────────────────────────────────────────
pub const MSG_MISSING_EDITOR_SOURCE: &str = "Missing editor source path";
pub const MSG_MISSING_EDITOR_TARGET: &str = "Missing editor target path";

// ── Git command argument lists ─────────────────────────────────────────────
pub const CMD_TOPLEVEL: &[&str] = &["rev-parse", "--show-toplevel"];
pub const CMD_HEAD_BRANCH: &[&str] = &["rev-parse", "--abbrev-ref", "HEAD"];
pub const CMD_GIT_DIR: &[&str] = &["rev-parse", "--git-dir"];
pub const CMD_STATUS: &[&str] = &["status", "--porcelain=v1", "-uall"];
pub const CMD_BRANCH_LIST: &[&str] = &["branch"];
pub const CMD_LOG: &[&str] = &["log", "-n", "50", "--pretty=format:%h\t%an\t%ar\t%s"];
pub const CMD_STASH_LIST: &[&str] = &["stash", "list", "--pretty=format:stash@{%gd}: %gs"];
pub const CMD_GRAPH_LOG: &[&str] = &[
    "log",
    "--graph",
    "--decorate",
    ARG_EXCLUDE_REMOTES,
    ARG_ALL,
    "-n",
    "100",
    "--pretty=format:%h%x1f%an%x1f%ar%x1f%D%x1f%s",
];
pub const GRAPH_FIELD_SEPARATOR: char = '\x1f';
pub const GRAPH_REF_HEAD_PREFIX: &str = "HEAD -> ";
pub const GRAPH_REF_TAG_PREFIX: &str = "tag: ";
pub const GRAPH_REF_SEPARATOR: &str = ", ";
pub const GRAPH_HEAD_LABEL: &str = "HEAD";
pub const CMD_WORKTREE_LIST: &[&str] = &["worktree", "list", "--porcelain"];
pub const CMD_DIFF_UNSTAGED: &[&str] = &["diff", "--no-ext-diff", "--unified=3", "--"];
pub const CMD_DIFF_STAGED: &[&str] = &["diff", "--cached", "--no-ext-diff", "--unified=3", "--"];
pub const CMD_SHOW_COMMIT: &[&str] = &["show", "--stat", "--patch"];
pub const CMD_BLAME: &[&str] = &["blame", "--line-porcelain", "--date=short", "--"];
pub const CMD_APPLY_CACHED: &[&str] = &["apply", "--cached", "--unidiff-zero", "-"];
pub const CMD_APPLY_REVERSE_CACHED: &[&str] =
    &["apply", "--reverse", "--cached", "--unidiff-zero", "-"];
pub const CMD_CHERRY_PICK: &[&str] = &["cherry-pick"];
pub const CMD_CHERRY_PICK_ABORT: &[&str] = &["cherry-pick", "--abort"];
pub const CMD_CHERRY_PICK_CONTINUE: &[&str] = &["cherry-pick", "--continue"];
pub const CMD_REVERT: &[&str] = &["revert", "--no-edit"];
pub const CMD_REVERT_ABORT: &[&str] = &["revert", "--abort"];
pub const CMD_REVERT_CONTINUE: &[&str] = &["revert", "--continue"];
pub const CMD_REBASE_INTERACTIVE: &[&str] = &["rebase", "-i"];
pub const CMD_REBASE_CONTINUE: &[&str] = &["rebase", "--continue"];
pub const CMD_REBASE_ABORT: &[&str] = &["rebase", "--abort"];
pub const CMD_REBASE_ROOT: &str = "--root";
pub const CMD_TODO_LOG: &[&str] = &["log", "--reverse", "--format=%h%x09%s"];
pub const CMD_IS_ANCESTOR: &[&str] = &["merge-base", "--is-ancestor"];
pub const CMD_REV_PARSE_SPEC: &[&str] = &["rev-parse"];
pub const CMD_WORKTREE_ADD: &[&str] = &["worktree", "add"];
pub const CMD_WORKTREE_REMOVE: &[&str] = &["worktree", "remove"];
pub const ARG_FORCE: &str = "--force";
pub const CMD_ADD: &[&str] = &["add", "--"];
pub const CMD_ADD_ALL_PATH: &[&str] = &["add", "-A", "--"];
pub const CMD_ADD_ALL: &[&str] = &["add", "-A"];
pub const CMD_RESET_PATH: &[&str] = &["reset", "HEAD", "--"];
pub const CMD_RESET_ALL: &[&str] = &["reset"];
pub const CMD_CLEAN_PATH: &[&str] = &["clean", "-f", "--"];
pub const CMD_CHECKOUT_PATH: &[&str] = &["checkout", "--"];
pub const CMD_CHECKOUT_OURS: &[&str] = &["checkout", "--ours", "--"];
pub const CMD_CHECKOUT_THEIRS: &[&str] = &["checkout", "--theirs", "--"];
pub const CMD_CHECKOUT_BRANCH: &[&str] = &["checkout"];
pub const CMD_CHECKOUT_NEW_BRANCH: &[&str] = &["checkout", "-b"];
pub const CMD_CHECK_REF_FORMAT: &[&str] = &["check-ref-format", "--branch"];
pub const CMD_COMMIT: &[&str] = &["commit", "-m"];
pub const CMD_PULL: &[&str] = &["pull"];
pub const CMD_PUSH: &[&str] = &["push"];
pub const CMD_STASH_PUSH: &[&str] = &["stash", "push"];
pub const CMD_STASH_APPLY: &[&str] = &["stash", "apply"];
pub const CMD_STASH_POP: &[&str] = &["stash", "pop"];
pub const CMD_STASH_DROP: &[&str] = &["stash", "drop"];
pub const CMD_STASH_SHOW: &[&str] = &["stash", "show", "-p"];
pub const CMD_MERGE_ABORT: &[&str] = &["merge", "--abort"];
pub const CMD_COMMIT_NO_EDIT: &[&str] = &["commit", "--no-edit"];
pub const CMD_LS_FILES_UNMERGED: &[&str] = &["ls-files", "--unmerged"];

// ── Git state files inside the git dir ─────────────────────────────────────
pub const FILE_MERGE_HEAD: &str = "MERGE_HEAD";
pub const FILE_REBASE_MERGE: &str = "rebase-merge";
pub const FILE_REBASE_APPLY: &str = "rebase-apply";
pub const FILE_CHERRY_PICK_HEAD: &str = "CHERRY_PICK_HEAD";
pub const FILE_REVERT_HEAD: &str = "REVERT_HEAD";
pub const FILE_REBASE_HEAD: &str = "REBASE_HEAD";

// ── Parsing markers ────────────────────────────────────────────────────────
pub const MARKER_STASH_PREFIX: &str = "stash@{";
pub const MARKER_DIFF_GIT: &str = "diff --git";
pub const MARKER_HUNK: &str = "@@";
pub const MARKER_RENAME: &str = " -> ";
pub const MARKER_BRANCH_CURRENT: &str = "* ";
pub const MARKER_WORKTREE: &str = "worktree ";
pub const MARKER_HEAD: &str = "HEAD ";
pub const MARKER_BRANCH: &str = "branch ";
pub const MARKER_BARE: &str = "bare";
pub const LINE_DIFF_ADD: char = '+';
pub const LINE_DIFF_DEL: char = '-';
pub const LINE_DIFF_CTX: char = ' ';
pub const LINE_DIFF_NO_NEWLINE: char = '\\';
pub const LINE_GRAPH_STAR: char = '*';
pub const LINE_GRAPH_PIPE: char = '|';
pub const LINE_GRAPH_SLASH: char = '/';
pub const LINE_GRAPH_BACKSLASH: char = '\\';
pub const LINE_GRAPH_UNDERSCORE: char = '_';
pub const LINE_GRAPH_SPACE: char = ' ';
pub const DEFAULT_REPO_NAME: &str = "repo";
pub const DEFAULT_WORK_DIR: &str = ".";
pub const PORCELAIN_LINE_MIN_LEN: usize = 4;
pub const PORCELAIN_PATH_OFFSET: usize = 3;
pub const UNTRACKED_DIFF_LINE_LIMIT: usize = 500;
pub const ARG_STASH_MESSAGE: &str = "-m";
pub const DEFAULT_GIT_DIR: &str = ".git";
pub const DEFAULT_BRANCH: &str = "HEAD";
pub const UNKNOWN_AUTHOR: &str = "unknown";
pub const NO_DIFF_TEXT: &str = "(no diff)";
pub const DEV_NULL: &str = "/dev/null";

// ── Rebase todo actions ────────────────────────────────────────────────────
pub const REBASE_ACTION_PICK: &str = "pick";
pub const REBASE_ACTION_REWORD: &str = "reword";
pub const REBASE_ACTION_SQUASH: &str = "squash";
pub const REBASE_ACTION_FIXUP: &str = "fixup";
pub const REBASE_ACTION_EDIT: &str = "edit";
pub const REBASE_ACTION_DROP: &str = "drop";
pub const REBASE_ACTION_ORDER: [&str; 6] = [
    REBASE_ACTION_PICK,
    REBASE_ACTION_REWORD,
    REBASE_ACTION_SQUASH,
    REBASE_ACTION_FIXUP,
    REBASE_ACTION_EDIT,
    REBASE_ACTION_DROP,
];
pub const REBASE_TODO_COMMENT: &str = "# Interactive rebase todo edited in xdeck";

// ── Patch header templates ─────────────────────────────────────────────────
pub const PATCH_DIFF_PREFIX: &str = "diff --git a/";
pub const PATCH_DIFF_MIDDLE: &str = " b/";
pub const PATCH_FROM_PREFIX: &str = "--- a/";
pub const PATCH_TO_PREFIX: &str = "+++ b/";
pub const PATCH_HUNK_PREFIX: &str = "@@ -";
pub const PATCH_HUNK_MIDDLE: &str = " +";
pub const PATCH_HUNK_SUFFIX: &str = " @@";
pub const PATCH_HUNK_COUNT_SEPARATOR: char = ',';
pub const HUNK_SINGLE_LINE: usize = 1;
pub const PATCH_NEW_FILE_DEV_NULL: &str = "--- /dev/null";
pub const PATCH_DELETED_FILE_DEV_NULL: &str = "+++ /dev/null";

// ── Result / notification messages ─────────────────────────────────────────
pub const MSG_STAGED: &str = "Staged ";
pub const MSG_UNSTAGED: &str = "Unstaged ";
pub const MSG_STAGED_ALL: &str = "Staged all changes";
pub const MSG_UNSTAGED_ALL: &str = "Unstaged all changes";
pub const MSG_DISCARDED: &str = "Discarded ";
pub const MSG_COMMITTED: &str = "Committed: ";
pub const MSG_SWITCHED_BRANCH: &str = "Switched to branch ";
pub const MSG_CREATED_BRANCH: &str = "Created and switched to branch ";
pub const MSG_PULLED: &str = "Pulled latest changes";
pub const MSG_PULL_COMPLETE: &str = "Pull complete";
pub const MSG_PUSHED: &str = "Pushed to remote";
pub const MSG_STASHED: &str = "Stashed changes";
pub const MSG_STASHED_WITH_MSG: &str = "Stashed: ";
pub const MSG_APPLIED_STASH: &str = "Applied stash@{";
pub const MSG_POPPED_STASH: &str = "Popped stash@{";
pub const MSG_DROPPED_STASH: &str = "Dropped stash@{";
pub const MSG_RESOLVED_OURS: &str = "Resolved (ours): ";
pub const MSG_RESOLVED_THEIRS: &str = "Resolved (theirs): ";
pub const MSG_MARKED_RESOLVED: &str = "Marked resolved: ";
pub const MSG_MERGE_ABORTED: &str = "Merge aborted";
pub const MSG_MERGE_CONCLUDED: &str = "Merge concluded";
pub const MSG_MERGE_CONFLICTS_REMAIN: &str = "Resolve remaining conflicts before merging";
pub const MSG_REBASE_ABORTED: &str = "Rebase aborted";
pub const MSG_CHERRY_PICK_ABORTED: &str = "Cherry-pick aborted";
pub const MSG_CHERRY_PICK_CONTINUED: &str = "Cherry-pick continued";
pub const MSG_REVERT_ABORTED: &str = "Revert aborted";
pub const MSG_REVERT_CONTINUED: &str = "Revert continued";
pub const MSG_REBASE_CONTINUED: &str = "Rebase continued";
pub const MSG_CHERRY_PICKED: &str = "Cherry-picked ";
pub const MSG_REVERTED: &str = "Reverted ";
pub const MSG_REBASE_DONE: &str = "Interactive rebase completed";
pub const MSG_WORKTREE_ADDED: &str = "Added worktree ";
pub const MSG_WORKTREE_REMOVED: &str = "Removed worktree ";
pub const MSG_WORKTREE_REMOVE_WARNING: &str =
    "Uncommitted changes and untracked files in this worktree will be discarded.";
pub const TITLE_REMOVE_WORKTREE: &str = " ⚠ Remove Worktree ";
pub const TITLE_REMOVE_WORKTREE_AND_BRANCH: &str = " ⚠ Remove Worktree & Delete Branch ";
pub const MSG_REMOVE_WORKTREE_QUESTION: &str = "Remove worktree '{path}'?";
pub const MSG_REMOVE_WORKTREE_BRANCH_LINE: &str = "Branch: {branch} · d: also delete branch";
pub const MSG_BRANCH_IN_WORKTREE_LINE: &str = "Checked out in worktree: {path}";
pub const MSG_REMOVE_WORKTREE_AND_BRANCH_WARNING: &str = "Both the worktree and branch '{branch}' (including uncommitted changes and unmerged commits) will be deleted.";
pub const LABEL_WORKTREE_UNMERGED: &str = " ⚠ unmerged ";
pub const MSG_WORKTREE_BRANCH_UNMERGED: &str =
    "Branch '{branch}' has unmerged commits; deleting it will discard them.";
pub const LABEL_REMOVE_AND_DELETE_CONFIRM: &str = " Remove & Delete ";
pub const MSG_WORKTREE_REMOVE_CURRENT_REASON: &str = "This worktree is the repository currently open in xdeck. Switch to another worktree before removing it.";
pub const MSG_WORKTREE_REMOVE_MAIN_REASON: &str =
    "Git does not allow removing the main working tree. Remove a linked worktree instead.";
pub const TITLE_WORKTREE_REMOVE_BLOCKED: &str = " ⚠ Cannot Remove Worktree ";
/// Braille spinner frames shown right of the branch badge during push / pull.
pub const GIT_SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
pub const TITLE_BRANCH_DELETE_BLOCKED: &str = " ⚠ Cannot Delete Branch ";
pub const MSG_BRANCH_USED_BY_WORKTREE: &str = "This branch is checked out in the worktree at '{path}'. Switch that worktree to another branch or remove it first.";
pub const MSG_BRANCH_NOT_FULLY_MERGED: &str = "This branch has commits that are not merged into the current branch. Merge it first, then delete it.";
pub const GIT_ERROR_USED_BY_WORKTREE: &str = "used by worktree at ";
pub const GIT_ERROR_NOT_FULLY_MERGED: &str = "not fully merged";
pub const GIT_ERROR_QUOTE: char = '\'';
pub const HINT_WORKTREE_REMOVE_CLOSE: &str = " Enter / Esc ";
pub const LABEL_WORKTREE_REMOVE_CLOSE: &str = " Close ";
pub const HINT_WORKTREE_REMOVE_COPY: &str = " · y 复制 ";
pub const WORKTREE_ERROR_MODAL_MIN_WIDTH: u16 = 60;
pub const WORKTREE_ERROR_MODAL_HEIGHT: u16 = 11;
pub const WORKTREE_ERROR_FOOTER_HEIGHT: u16 = 2;
pub const MODAL_HORIZONTAL_PADDING: u16 = 8;
pub const MSG_SWITCHED_REPO: &str = "Switched repository to ";
pub const MSG_STAGED_HUNK: &str = "Staged hunk in ";
pub const MSG_UNSTAGED_HUNK: &str = "Unstaged hunk in ";
pub const MSG_STAGED_LINE: &str = "Staged selected line in ";
pub const MSG_UNSTAGED_LINE: &str = "Unstaged selected line in ";
pub const MSG_NO_DIFF: &str = "No diff for hunk staging";
pub const MSG_CLEAN_TREE: &str = "Working tree clean.";
pub const MSG_NO_STASHES: &str = "No stashes. Press 's' to stash current changes.";
pub const MSG_NO_WORKTREES: &str = "No worktrees found.";
pub const INFO_WORKTREE: &str =
    "Worktree: {path}\nBranch: {branch}\nHEAD: {head}\n\nPress [Enter] to switch.";

// ── Error messages ─────────────────────────────────────────────────────────
pub const ERR_GIT_LAUNCH: &str = "Failed to run git: ";
pub const ERR_READ_FILE: &str = "Cannot read '";
pub const ERR_EMPTY_COMMIT: &str = "Commit message cannot be empty";
pub const ERR_EMPTY_BRANCH: &str = "Branch name cannot be empty";
pub const ERR_EMPTY_PATH: &str = "Path cannot be empty";
pub const ERR_NO_OPERATION: &str = "No merge, rebase, cherry-pick or revert in progress to abort";
pub const ERR_REPO_NOT_FOUND: &str = "Not a git repository: ";
pub const ERR_COMMIT_NOT_ANCESTOR: &str = "Select a commit on the current branch to rebase";
pub const ERR_REBASE_EDITOR: &str = "Failed to prepare interactive rebase editor";
pub const ERR_TODO_WRITE: &str = "Failed to write rebase todo";
pub const ERR_PATCH_EMPTY: &str = "No patch generated";
pub const ERR_DETAIL_PREFIX: &str = "Error: ";
pub const MSG_HUNK_STAGING: &str = "Hunk staging: {path} ({hunks} hunks)";
pub const MSG_NO_CONFLICTS: &str = "No conflicted files to resolve";
pub const ERR_DIR_HAS_CONFLICTS: &str = "Cannot stage a directory containing conflicted files";
pub const PH_PATH: &str = "{path}";
pub const PH_BRANCH: &str = "{branch}";
pub const PH_HEAD: &str = "{head}";
pub const PH_HUNKS: &str = "{hunks}";

// ── Temp files & commit specs ──────────────────────────────────────────────
pub const REBASE_TMP_DIR_PREFIX: &str = "x-git-rebase-";
pub const REBASE_TODO_FILE: &str = "todo";
pub const REBASE_EDITOR_QUEUE_FILE: &str = "editor-queue.json";
pub const COMMIT_SPEC_PARENT_SUFFIX: &str = "^";
pub const RANGE_SEPARATOR: &str = "..";
pub const HEAD_SPEC: &str = "HEAD";

// ── Blame / worktree porcelain markers ─────────────────────────────────────
pub const BLAME_AUTHOR_PREFIX: &str = "author ";
pub const BLAME_AUTHOR_TIME_PREFIX: &str = "author-time ";
pub const BLAME_SUMMARY_PREFIX: &str = "summary ";
pub const BLAME_CONTENT_PREFIX: &str = "\t";
pub const BLAME_DATE_FORMAT: &str = "%Y-%m-%d";
pub const BLAME_COLOR_BUCKETS: usize = 6;
pub const BLAME_HASH_MIN_LEN: usize = 4;
pub const BLAME_HASH_FOLD_PRIME: usize = 31;
pub const WORKTREE_BRANCH_REFS_PREFIX: &str = "refs/heads/";
pub const WORKTREE_DETACHED_LABEL: &str = "detached";
pub const WORKTREE_BARE_LABEL: &str = "bare";

// ── Compare (side-by-side / conflict) & file tree ─────────────────────────
pub const CMD_SHOW_STAGE: &[&str] = &["show"];
pub const CONFLICT_STAGE_OURS: &str = ":2:";
pub const CONFLICT_STAGE_THEIRS: &str = ":3:";
pub const CMP_MARKER_DIFF_GIT: &str = "diff --git";
pub const CMP_MARKER_INDEX: &str = "index ";
pub const CMP_MARKER_HUNK: &str = "@@";
pub const CMP_MARKER_OLD_FILE: &str = "--- ";
pub const CMP_MARKER_NEW_FILE: &str = "+++ ";
pub const CMP_MARKER_OLD_LINE: char = '-';
pub const CMP_MARKER_NEW_LINE: char = '+';
pub const CMP_MARKER_CONTEXT_LINE: char = ' ';
pub const CMP_TAB_CHAR: char = '\t';
pub const CMP_TAB_WIDTH: usize = 4;
pub const CMP_CONTROL_PLACEHOLDER: char = ' ';
pub const CMP_GUTTER_MODIFIED: &str = "≠";
pub const CMP_GUTTER_REMOVED: &str = "-";
pub const CMP_GUTTER_ADDED: &str = "+";
pub const CMP_GUTTER_FILLER: &str = "~";
pub const CMP_GUTTER_CONTEXT: &str = " ";
pub const CMP_GUTTER_SEPARATOR: &str = " │ ";
pub const CMP_GUTTER_NO_WIDTH: usize = 4;
pub const CMP_GUTTER_MARKER_WIDTH: u16 = 2;
pub const CMP_GUTTER_NO_PAD: u16 = 1;
pub const CMP_GUTTER_SEPARATOR_WIDTH: u16 = 3;
pub const CMP_GUTTER_WIDTH: u16 = CMP_GUTTER_MARKER_WIDTH
    + CMP_GUTTER_NO_WIDTH as u16
    + CMP_GUTTER_NO_PAD
    + CMP_GUTTER_SEPARATOR_WIDTH;
pub const CMP_TITLE_BEFORE: &str = "Before";
pub const CMP_TITLE_AFTER: &str = "After";
pub const CMP_TITLE_OURS: &str = "Ours";
pub const CMP_TITLE_RESULT: &str = "Final Result";
pub const CMP_TITLE_THEIRS: &str = "Theirs";
pub const CMP_TITLE_CONFLICT: &str = "Merge Conflict";
pub const CMP_CONFLICT_KEY_HINT: &str = " · Tab Pane · e Edit · u Undo · Enter";
pub const CMP_CONFLICT_APPLY_OURS: &str = "→";
pub const CMP_CONFLICT_APPLY_THEIRS: &str = "←";
pub const CMP_CONFLICT_ARROW_HIT_WIDTH: u16 = 2;
pub const CONFLICT_SIDE_OURS: u16 = 0;
pub const CONFLICT_SIDE_THEIRS: u16 = 1;
pub const CMP_CONFLICT_READY_LABEL: &str = " · Ready";
pub const CMP_TITLE_COMPARE: &str = "Side-by-side Diff";
pub const CMP_HSCROLL_STEP: u16 = 4;
pub const CMP_HSCROLL_PAGE_STEP: u16 = 16;
pub const CMP_HSCROLL_MOUSE_STEP: u16 = 4;
pub const CMP_DETAIL_DEFAULT_PAGE_SIZE: u16 = 40;
pub const CMP_DETAIL_PAGE_FACTOR: u16 = 2;
pub const CMP_DETAIL_OUTER_BORDER_ROWS: u16 = 2;
pub const CMP_DETAIL_INNER_TITLE_ROWS: u16 = 2;
pub const CMP_DETAIL_PANE_BORDER_ROWS: u16 =
    CMP_DETAIL_OUTER_BORDER_ROWS + CMP_DETAIL_INNER_TITLE_ROWS;
pub const CMP_PLAIN_BORDER_ROWS: u16 = 2;
pub const CMP_HSCROLL_COL_PREFIX: &str = "col ";
pub const CMP_HSCROLL_ARROW_LEFT: &str = "◀";
pub const CMP_HSCROLL_ARROW_RIGHT: &str = "▶";
pub const CMP_WORD_DIFF_MAX_TOKENS: usize = 200;
pub const CMP_PAIR_MAX_BLOCK: usize = 64;
pub const CMP_TITLE_SEP: &str = "·";
pub const CMP_ROWS_UNIT: &str = "rows";
pub const ICON_COMPARE: &str = "±";
pub const ICON_CONFLICT: &str = "◇";
pub const CMP_CONFLICT_MARK_OURS: &str = "<<<<<<<";
pub const CMP_CONFLICT_MARK_SEP: &str = "=======";
pub const CMP_CONFLICT_MARK_THEIRS: &str = ">>>>>>>";
pub const TREE_DIR_COLLAPSED: &str = "▸";
pub const TREE_DIR_EXPANDED: &str = "▾";
pub const TREE_DIR_SUFFIX: &str = "/";
pub const TREE_PATH_SEPARATOR: char = '/';
pub const TREE_INDENT: &str = "  ";
pub const TREE_ROOT_DIR_LABEL: &str = "(root)";
pub const TREE_MODE_FLAT: &str = "Flat";
pub const TREE_MODE_GROUPED: &str = "Dirs";
pub const ICON_FILES: &str = "±";
pub const LABEL_CHANGED_FILES: &str = "Changed Files";
pub const LABEL_UNSTAGED_CHANGES: &str = "Unstaged changes";
pub const LABEL_STAGED_CHANGES: &str = "Staged changes";
pub const FILE_SECTION_PREFIX: &str = "── ";
pub const FILE_SECTION_SUFFIX: &str = " ──";
pub const HINT_CLEAN_TREE: &str = "工作区干净，没有改动";
pub const BADGE_CONFLICT: &str = " conflict ";
pub const LABEL_DIR_DETAIL_HINT: &str = "Select a file to view its diff.";
pub const LABEL_DIR_ROW: &str = "dir";
pub const MSG_TREE_ON: &str = "Directory grouping enabled";
pub const MSG_TREE_OFF: &str = "Directory grouping disabled";
pub const CMD_TREE: &str = "tree";
pub const CMD_FLAT: &str = "flat";
pub const CMP_LAYOUT_SIDEBAR_PERCENT: u16 = 24;
pub const CMP_LAYOUT_DETAIL_PERCENT: u16 = 100 - CMP_LAYOUT_SIDEBAR_PERCENT;
pub const CMP_SIDEBAR_FILES_PERCENT: u16 = 30;
pub const CMP_SIDEBAR_BRANCHES_PERCENT: u16 = 30;

// ── Sub-tab indices used by click payloads ─────────────────────────────────
pub const TAB_INDEX_FILES: u16 = 0;
pub const TAB_INDEX_BRANCHES: u16 = 1;
pub const TAB_INDEX_LOG: u16 = 2;
pub const TAB_INDEX_STASHES: u16 = 3;
pub const TAB_INDEX_WORKTREES: u16 = 4;
pub const LEGACY_GIT_SELECTIONS_LEN: usize = 6;
pub const LEGACY_GIT_SELECTIONS_LOG_GRAPH_INDEX: usize = 3;

// ── UI labels ──────────────────────────────────────────────────────────────
pub const LABEL_MERGING: &str = " merging ";
pub const LABEL_REBASING: &str = " rebasing ";
pub const LABEL_CHERRY_PICKING: &str = " cherry-picking ";
pub const LABEL_REVERTING: &str = " reverting ";
pub const LABEL_WORKTREES: &str = "Worktrees";
pub const LABEL_BLAME: &str = "Blame";
pub const LABEL_HUNK_STAGE: &str = "Hunk Stage";
pub const TITLE_REBASE_TODO: &str = " ◈ Interactive Rebase ";
pub const CMP_GUTTER_BLANK: &str = " ";
pub const CMP_SECTION_INDENT: &str = "  ";
pub const CMP_HSCROLL_COL_SUFFIX: &str = " cols";
pub const ICON_GIT: &str = "⎇";
pub const ICON_BRANCHES: &str = "⎇";
pub const ICON_COMMIT: &str = "◈";
pub const ICON_GRAPH: &str = "⑂";
pub const ICON_STASHES: &str = "▣";
pub const ICON_WORKTREES: &str = "⑂";
pub const TITLE_GIT: &str = "Git ";
pub const TITLE_GIT_NOT_REPO: &str = "· not a repository ";
pub const TITLE_BRANCH_INFO: &str = "Branch Info";
pub const TITLE_COMMIT_SHOW: &str = "Commit Show";
pub const TITLE_STASH_DIFF: &str = "Stash Diff";
pub const TITLE_WORKTREE_INFO: &str = "Worktree Info";
pub const TAB_TITLE_FILES: &str = "Files";
pub const TAB_TITLE_BRANCHES: &str = "Branches";
pub const TAB_TITLE_STASHES: &str = "Stashes";
pub const TAB_KEY_FILES: &str = "files";
pub const TAB_KEY_BRANCHES: &str = "branches";
pub const TAB_KEY_LOG: &str = "log";
/// Legacy session key for the removed standalone Graph tab; restored as
/// `Log` with graph display mode.
pub const LEGACY_TAB_KEY_GRAPH: &str = "graph";
pub const TAB_KEY_STASHES: &str = "stashes";
pub const TAB_KEY_WORKTREES: &str = "worktrees";
pub const FOCUS_KEY_LIST: &str = "list";
pub const FOCUS_KEY_DETAIL: &str = "detail";
pub const LABEL_DIFF: &str = "Diff";
pub const LABEL_NOT_REPO: &str = "Not inside a Git repository. Press 'r' to retry.";
pub const LABEL_DETAIL_HINT: &str = "Select an item to view details.";

// ── Merged Log view (list / graph) and commit changed files ────────────────
pub const TITLE_LOG_LIST: &str = "Commit Log";
pub const TITLE_LOG_GRAPH: &str = "Git Log";
pub const ICON_LOG_LIST: &str = "◈";
pub const LOG_EMPTY_LIST_HINT: &str = "没有提交记录";
pub const LOG_EMPTY_GRAPH_HINT: &str = "没有图形化提交记录";
pub const MSG_LOG_MODE_LIST: &str = "Log view: List";
pub const MSG_LOG_MODE_GRAPH: &str = "Log view: Graph";
pub const MSG_LOG_REMOTE_ON: &str = "Log view: Remote branches";
pub const MSG_LOG_REMOTE_OFF: &str = "Log view: Local branches";
pub const LOG_EMPTY_REMOTE_HINT: &str = "没有远程分支提交";
/// Right-aligned Log panel title hint: current ref side plus the `v` toggle.
pub const LOG_REF_HINT_LOCAL: &str = " Local · v Remote ";
pub const LOG_REF_HINT_REMOTE: &str = " Remote · v Local ";
pub const LOG_LIST_META_GAP: &str = "  ";
pub const CMD_LOG_TAB: &str = "log";
pub const CMD_LOG_TAB_ALIAS: &str = "lg";
pub const ICON_LOG_FILES: &str = "▤";
pub const LABEL_LOG_FILES: &str = "Commit Files";
pub const LOG_FILES_EMPTY_HINT: &str = "该提交没有变更文件";
pub const LABEL_LOG_LOADING: &str = "正在加载提交…";
pub const LABEL_LOG_DIFF_HINT: &str = "选择左侧变更文件查看对比";
pub const CMP_LOG_FILES_PERCENT: u16 = 20;
pub const CMP_LOG_DIFF_PERCENT: u16 = 100 - CMP_LOG_FILES_PERCENT;

// ── IDEA-style commit details header ───────────────────────────────────────
pub const ICON_COMMIT_HEADER: &str = "◈";
pub const LABEL_COMMIT_HEADER: &str = "Commit";
pub const SHOW_COMMIT_PREFIX: &str = "commit ";
pub const SHOW_AUTHOR_PREFIX: &str = "Author: ";
pub const SHOW_AUTHOR_EMAIL_PREFIX: &str = " <";
pub const SHOW_DATE_PREFIX: &str = "Date: ";
pub const SHOW_MESSAGE_INDENT: &str = "    ";
pub const COMMIT_HEADER_MAX_MESSAGE_LINES: usize = 3;
pub const COMMIT_HEADER_BORDER_ROWS: u16 = 2;
pub const COMMIT_HEADER_META_ROWS: u16 = 1;
pub const COMMIT_HEADER_MAX_ROWS: u16 =
    COMMIT_HEADER_BORDER_ROWS + COMMIT_HEADER_META_ROWS + COMMIT_HEADER_MAX_MESSAGE_LINES as u16;
pub const COMMIT_HEADER_META_SEP: &str = " · ";
pub const COMMIT_HEADER_EMPTY_MESSAGE: &str = "(no commit message)";
pub const COMMIT_HEADER_MORE_MARKER: &str = " …";

// ── IDEA-style inline commit message box (Files view) ──────────────────────
pub const FOCUS_KEY_MESSAGE: &str = "message";
pub const LABEL_COMMIT_MESSAGE: &str = "Commit Message";
pub const COMMIT_BOX_PLACEHOLDER: &str = "描述你的改动…";
pub const COMMIT_BOX_CURSOR: &str = "▏";
pub const COMMIT_BOX_ROWS: u16 = 5;
pub const MSG_COMMIT_MESSAGE_EMPTY: &str = "Commit message cannot be empty";

// ── Commit show parsing (changed files per commit) ─────────────────────────
pub const SHOW_NEW_FILE_MARKER: &str = "new file mode ";
pub const SHOW_DELETED_FILE_MARKER: &str = "deleted file mode ";
pub const SHOW_RENAME_FROM_MARKER: &str = "rename from ";
pub const SHOW_RENAME_TO_MARKER: &str = "rename to ";
pub const SHOW_COPY_FROM_MARKER: &str = "copy from ";
pub const SHOW_B_PATH_PREFIX: &str = " b/";
pub const SHOW_PATH_PREFIX_A: &str = "a/";
pub const SHOW_PATH_PREFIX_B: &str = "b/";
pub const COMMIT_STATUS_ADDED: char = 'A';
pub const COMMIT_STATUS_DELETED: char = 'D';
pub const COMMIT_STATUS_RENAMED: char = 'R';
pub const COMMIT_STATUS_COPIED: char = 'C';
pub const COMMIT_STATUS_MODIFIED: char = 'M';

// ── AI prompt hints & git AI context ──────────────────────────────────────
pub const CMD_LOG_SUBJECTS: &str = "log";
pub const CMD_LOG_LIMIT_PREFIX: &str = "-n";
pub const CMD_LOG_FORMAT_SUBJECT: &str = "--pretty=format:%s";
pub const AI_HINT_COMMIT_IDLE: &str = "  Ctrl+G AI 生成提交信息（可继续编辑）";
pub const AI_HINT_COMMIT_PENDING: &str = "  AI 生成中，请稍候…";
pub const AI_HINT_BRANCH_IDLE: &str = "  Ctrl+G AI 生成分支名（可继续编辑）";
pub const AI_HINT_BRANCH_PENDING: &str = "  AI 生成中，请稍候…";
pub const ERR_NO_AI_CHANGES: &str = "没有可供 AI 分析的 Git 变更（暂存区与工作区均为空）";

// ── Modal single-line input row ────────────────────────────────────────────
pub const INPUT_PREFIX: &str = "  › ";
pub const INPUT_CURSOR: &str = "▏";
pub const INPUT_OVERFLOW_MARKER: &str = "…";
pub const COMMIT_MODAL_PLACEHOLDER: &str = "describe your change...";
pub const STASH_MODAL_PLACEHOLDER: &str = "optional message...";

// ── Branches / tags / sync (IDEA-aligned) ──────────────────────────────────
pub const CMD_LOCAL_BRANCH_REFS: &[&str] = &[
    "for-each-ref",
    "--sort=-committerdate",
    "--format=%(HEAD)%00%(refname:short)%00%(upstream:short)%00%(upstream:track)%00%(refname)",
    "refs/heads",
];
pub const CMD_LOCAL_BRANCH_MERGED: &[&str] = &[
    "for-each-ref",
    "--merged=HEAD",
    "--format=%(refname:short)",
    "refs/heads",
];
pub const CMD_REMOTE_BRANCH_REFS: &[&str] = &[
    "for-each-ref",
    "--sort=refname",
    "--format=%(refname:short)%00%(symref)",
    "refs/remotes",
];
pub const CMD_TAG_REFS: &[&str] = &[
    "for-each-ref",
    "--sort=-creatordate",
    "--format=%(refname:short)",
    "refs/tags",
];
pub const REF_FIELD_SEP: char = '\0';
pub const BRANCH_HEAD_MARK: &str = "*";
pub const TRACK_AHEAD_PREFIX: &str = "ahead ";
pub const TRACK_BEHIND_PREFIX: &str = "behind ";
pub const TRACK_GONE_MARKER: &str = "gone";
pub const REMOTE_HEAD_SUFFIX: &str = "/HEAD";
pub const CMD_REMOTE_VERBOSE: &[&str] = &["remote", "-v"];
pub const REMOTE_FETCH_TOKEN: &str = "(fetch)";
pub const REMOTE_PUSH_TOKEN: &str = "(push)";
pub const REMOTE_URL_SCHEME_SEP: &str = "://";
pub const REMOTE_URL_SSH: &str = "ssh://";
pub const REMOTE_URL_SSH_GIT: &str = "ssh+git://";
pub const REMOTE_URL_GIT_SSH: &str = "git+ssh://";
pub const REMOTE_URL_HTTPS: &str = "https://";
pub const REMOTE_URL_HTTP: &str = "http://";
pub const REMOTE_URL_GIT: &str = "git://";
pub const REMOTE_URL_FILE: &str = "file://";
pub const REMOTE_SCP_USER_SEP: char = '@';
pub const REMOTE_SCP_HOST_SEP: char = ':';
pub const REMOTE_SCP_PATH_SEP: char = '/';
pub const REMOTE_PROTOCOL_SSH: &str = "SSH";
pub const REMOTE_PROTOCOL_HTTPS: &str = "HTTPS";
pub const REMOTE_PROTOCOL_HTTP: &str = "HTTP";
pub const REMOTE_PROTOCOL_GIT: &str = "Git";
pub const REMOTE_PROTOCOL_LOCAL: &str = "Local";
pub const REMOTE_PROTOCOL_OTHER: &str = "Other";
pub const LABEL_BRANCH_NAME: &str = "Branch: ";
pub const LABEL_BRANCH_CURRENT: &str = "Current: ";
pub const LABEL_BRANCH_REMOTE: &str = "Remote: ";
pub const LABEL_BRANCH_URL: &str = "URL: ";
pub const LABEL_BRANCH_PUSH_URL: &str = "Push URL: ";
pub const LABEL_BRANCH_PROTOCOL: &str = "Protocol: ";
pub const HINT_BRANCH_CHECKOUT: &str = "Press [Enter] to checkout this branch.";
pub const BRANCH_SECTION_LOCAL: &str = "Local";
pub const BRANCH_SECTION_REMOTE: &str = "Remote";
pub const BRANCH_SECTION_TAGS: &str = "Tags";
/// Remote branches whose branch name starts with one of these prefixes are
/// automated pull-request branches (Dependabot etc.) and stay out of the
/// Branches list to keep it readable.
pub const IGNORED_REMOTE_BRANCH_PREFIXES: &[&str] = &["dependabot/"];
pub const BRANCH_AHEAD_MARK: &str = "↑";
pub const BRANCH_BEHIND_MARK: &str = "↓";
pub const BRANCH_GONE_LABEL: &str = "gone";
pub const BRANCH_ROW_CURRENT_PREFIX: &str = " ● ";
pub const BRANCH_ROW_IDLE_PREFIX: &str = "   ";
pub const BRANCH_CURRENT_TAG: &str = " current ";
pub const BRANCH_CURRENT_GAP: &str = " ";
/// Marks a local branch that is checked out in another worktree.
pub const BRANCH_WORKTREE_SUFFIX: &str = " (worktree)";
pub const TRUNCATION_ELLIPSIS: &str = "…";
pub const TITLE_FILTER: &str = " Filter ";
pub const TITLE_RENAME_BRANCH: &str = " Rename Branch ";
pub const TITLE_NEW_TAG: &str = " New Tag ";
pub const PROMPT_RENAME_BRANCH_HINT: &str = "  Enter:Rename  Esc:Cancel";
pub const PROMPT_TAG_HINT: &str = "  Enter:Create tag  Esc:Cancel";
pub const FILTER_HINT: &str = "  /: live filter  Enter:apply  Esc:clear  Ctrl+U:clear";
pub const MSG_FILTER_EMPTY: &str = "(no matches)";
pub const MSG_FILTER_CLEARED: &str = "Filter cleared";
pub const MSG_BRANCH_FILTER: &str = "Branch filter: ";
pub const MSG_LOG_FILTER: &str = "Log filter: ";

pub const CMD_FETCH: &[&str] = &["fetch", "--all", "--prune"];
pub const CMD_PUSH_FORCE_LEASE: &[&str] = &["push", "--force-with-lease"];
pub const CMD_PUSH_SET_UPSTREAM: &[&str] = &["push", "-u"];
pub const REMOTE_DEFAULT: &str = "origin";
pub const CMD_REV_VERIFY_REF: &[&str] = &["rev-parse", "--verify", "--quiet"];
pub const ARG_TRACK: &str = "--track";
pub const TAG_CHECKOUT_PREFIX: &str = "tags/";
pub const CMD_MERGE: &[&str] = &["merge"];
pub const CMD_REBASE_ONTO: &[&str] = &["rebase"];
pub const CMD_BRANCH_DELETE: &[&str] = &["branch", "-d"];
pub const CMD_BRANCH_FORCE_DELETE: &[&str] = &["branch", "-D"];
pub const CMD_BRANCH_RENAME: &[&str] = &["branch", "-m"];
pub const CMD_PUSH_DELETE_FLAG: &str = "--delete";
pub const CMD_TAG: &[&str] = &["tag"];
pub const CMD_TAG_DELETE: &[&str] = &["tag", "-d"];
pub const CMD_CHECK_REF_FORMAT_TAG: &[&str] = &["check-ref-format"];
pub const REF_TAGS_PREFIX: &str = "refs/tags/";
pub const MSG_FETCHED: &str = "Fetched remotes";
pub const MSG_PUSHED_SET_UPSTREAM: &str = "Pushed and set upstream to ";
pub const MSG_MERGED: &str = "Merged ";
pub const MSG_REBASED_ONTO: &str = "Rebased onto ";
pub const MSG_DELETED_BRANCH: &str = "Deleted branch ";
pub const MSG_DELETED_REMOTE_BRANCH: &str = "Deleted remote branch ";
pub const MSG_RENAMED_BRANCH: &str = "Renamed branch ";
pub const MSG_CREATED_TAG: &str = "Created tag ";
pub const MSG_DELETED_TAG: &str = "Deleted tag ";
pub const MSG_CHECKED_OUT_TAG: &str = "Checked out tag ";
pub const MSG_DETACHED_HEAD: &str = " (detached HEAD)";
pub const MSG_CREATED_TRACKING_BRANCH: &str = "Created tracking branch ";
pub const MSG_ALREADY_ON_BRANCH: &str = "Already on ";
pub const ERR_REMOTE_BRANCH_FORMAT: &str = "Remote branch must be in <remote>/<branch> form";
pub const ERR_BRANCH_IS_CURRENT: &str = "Cannot operate on the current branch";
pub const ERR_EMPTY_TAG: &str = "Tag name cannot be empty";
pub const ERR_INVALID_TAG: &str = "Invalid tag name";
pub const PUSH_NO_UPSTREAM_MARKER: &str = "has no upstream branch";
pub const PUSH_REJECTED_MARKERS: [&str; 4] = [
    "rejected",
    "non-fast-forward",
    "fetch first",
    "Updates were rejected",
];
pub const TITLE_FORCE_PUSH: &str = " Force Push ";
pub const MSG_FORCE_PUSH_PROMPT: &str = "Push rejected. Force push with --force-with-lease?";
pub const MSG_FORCE_PUSH_DONE: &str = "Force pushed (with lease)";
pub const LABEL_FORCE_PUSH_YES: &str = " y ";
pub const LABEL_FORCE_PUSH_NO: &str = " n / Esc ";

// ── Authentication prompts (git cannot ask in the TUI) ─────────────────────
pub const TITLE_GIT_AUTH_FAILED: &str = " ⚠ Git Authentication Failed ";
pub const AUTH_ERROR_MARKERS: [&str; 6] = [
    "could not read Username",
    "could not read Password",
    "terminal prompts disabled",
    "Authentication failed",
    "HTTP Basic: Access denied",
    "Permission denied (publickey)",
];
pub const AUTH_REMOTE_FOR_MARKER: &str = "for '";
pub const AUTH_REMOTE_END: char = '\'';
pub const MSG_AUTH_SUBJECT: &str = "Git remote authentication failed";
pub const MSG_AUTH_HINT: &str = "No saved Git credentials. Sign in once in a terminal (run 'git push'), or switch the remote to SSH, then retry.";
pub const MSG_AUTH_HINT_WITH_REMOTE: &str = "No saved Git credentials for {remote}. Sign in once in a terminal (run 'git push'), or switch the remote to SSH, then retry.";
pub const PH_REMOTE: &str = "{remote}";

// ── Log scopes, filtering & commit actions ────────────────────────────────
pub const CMD_LOG_PRETTY_FORMAT: &str = "--pretty=format:%h\t%an\t%ar\t%s";
pub const CMD_GRAPH_PRETTY_FORMAT: &str = "--pretty=format:%h%x1f%an%x1f%ar%x1f%D%x1f%s";
pub const CMD_REFLOG_PRETTY_FORMAT: &str = "--pretty=format:%h%x1f%an%x1f%ar%x1f%gd%x1f%gs";
pub const CMD_LOG_LIMIT_FLAG: &str = "-n";
pub const CMD_LOG_FOLLOW: &str = "--follow";
pub const CMD_LOG_PATH_SEP: &str = "--";
pub const LOG_LIMIT_DEFAULT: usize = 100;
pub const LOG_LIMIT_STEP: usize = 100;
pub const LOG_LIMIT_MAX: usize = 5000;
pub const LOG_SCOPE_CLEARED: &str = "Log scope reset to full history";
pub const CMD_RESET_SOFT: &[&str] = &["reset", "--soft"];
pub const CMD_RESET_MIXED: &[&str] = &["reset", "--mixed"];
pub const CMD_RESET_HARD: &[&str] = &["reset", "--hard"];
pub const RESET_HEAD_PARENT: &str = "HEAD~1";
pub const MSG_RESET_DONE: &str = "Reset current branch to ";
pub const MSG_CHECKED_OUT_REVISION: &str = "Checked out revision ";
pub const MSG_UNDID_COMMIT: &str = "Undid last commit (changes kept staged)";
pub const ERR_NO_PARENT_COMMIT: &str = "No previous commit to undo";
pub const TITLE_RESET_MENU: &str = " Reset Current Branch ";
pub const RESET_MENU_HINT: &str = "  s:soft  m:mixed  h:hard  Esc:cancel";
pub const LABEL_RESET_SOFT_DESC: &str = "keep changes staged";
pub const LABEL_RESET_MIXED_DESC: &str = "keep changes unstaged";
pub const LABEL_RESET_HARD_DESC: &str = "discard all changes";
pub const TITLE_UNDO_COMMIT: &str = " Undo Last Commit ";
pub const MSG_UNDO_PROMPT: &str = "Undo last commit? Changes stay staged (reset --soft HEAD~1).";
pub const VIEWER_HINT: &str = "  j/k:scroll  Ctrl+d/u:page  Esc:close";
pub const MSG_DIFF_WITH_WORKING: &str = "Diff with Working Tree";
pub const MSG_COMPARE_WITH_CURRENT: &str = "Compare with Current Branch";
pub const MSG_NO_DIFF_TO_SHOW: &str = "(no differences)";
pub const MSG_EDITOR_FILE_MISSING: &str = "File not in working tree: ";
pub const EDIT_FILE_COMMIT_MESSAGE: &str = "COMMIT_EDITMSG";
pub const EDIT_FILE_CONFLICT_PANE: &str = "conflict-pane.txt";
pub const MSG_COMMIT_EDITOR_UPDATED: &str = "Updated commit message from editor";
pub const MSG_CONFLICT_EDITOR_UPDATED: &str = "Updated conflict buffer from editor";
pub const KEY_OPEN_EDITOR: char = 'e';
pub const MSG_FILE_HISTORY_PREFIX: &str = "File History: ";
pub const MSG_FILE_HISTORY_EMPTY: &str = "No commits found for this file";
pub const MSG_REFLOG_EMPTY: &str = "No reflog entries";
pub const CMD_SHOW_STAT_PATCH: &[&str] = &["show", "--stat", "--patch", "--no-color"];

// ── Commit window enhancements ─────────────────────────────────────────────
pub const CMD_COMMIT_AMEND: &str = "--amend";
pub const MSG_AMENDED: &str = "Amended commit: ";
pub const MSG_COMMIT_PUSH_HINT: &str = " · press P to push";
pub const CMD_CONFIG_GET_TEMPLATE: &[&str] = &["config", "--get", "commit.template"];
pub const GITMESSAGE_FILE: &str = ".gitmessage";
pub const COMMIT_HISTORY_LIMIT: usize = 20;
pub const LABEL_AMEND: &str = " AMEND ";
pub const MSG_AMEND_ON: &str = "Amend enabled";
pub const MSG_AMEND_OFF: &str = "Amend disabled";

// ── Diff enhancements (context, whitespace, blame, revert) ────────────────
pub const DIFF_UNIFIED_FLAG: &str = "--unified=";
pub const DIFF_IGNORE_WS_FLAG: &str = "-w";
pub const DIFF_NO_EXT_FLAG: &str = "--no-ext-diff";
pub const DIFF_STAGED_FLAG: &str = "--cached";
pub const DIFF_PATH_SEP: &str = "--";
pub const DIFF_CONTEXT_DEFAULT: usize = 3;
pub const DIFF_CONTEXT_EXPANDED: usize = 10;
pub const LABEL_IGNORE_WS: &str = "ignore-ws";
pub const LABEL_CONTEXT_EXPANDED: &str = "ctx+10";
pub const MSG_IGNORE_WS_ON: &str = "Ignoring whitespace changes";
pub const MSG_IGNORE_WS_OFF: &str = "Showing whitespace changes";
pub const MSG_CONTEXT_EXPANDED: &str = "Expanded diff context (10 lines)";
pub const MSG_CONTEXT_DEFAULT: &str = "Default diff context (3 lines)";
pub const MSG_INLINE_BLAME_ON: &str = "Inline blame enabled";
pub const MSG_INLINE_BLAME_OFF: &str = "Inline blame disabled";
pub const LABEL_INLINE_BLAME: &str = "blame";
pub const INLINE_BLAME_PREFIX: &str = " ↳ ";
pub const INLINE_BLAME_EMPTY: &str = "No blame info for this line";
pub const CMD_APPLY_REVERSE_WORKTREE: &[&str] = &["apply", "--reverse", "--unidiff-zero", "-"];
pub const MSG_REVERTED_HUNK: &str = "Reverted hunk in ";
pub const MSG_REVERTED_LINE: &str = "Reverted line in ";

// ── Stash enhancements ─────────────────────────────────────────────────────
pub const ARG_STASH_INCLUDE_UNTRACKED: &str = "-u";
pub const CMD_APPLY_WORKTREE: &[&str] = &["apply", "-"];
pub const MSG_APPLIED_STASH_FILE: &str = "Applied stash file ";
pub const LABEL_STASH_FILES: &str = "Stash Files";
pub const STASH_INCLUDE_UNTRACKED_ON: &str = "  include untracked: on";
pub const STASH_INCLUDE_UNTRACKED_OFF: &str = "  include untracked: off";

// ── Conflict per-hunk resolution ───────────────────────────────────────────
pub const CONFLICT_MARKER_OURS: &str = "<<<<<<<";
pub const CONFLICT_MARKER_SEP: &str = "=======";
pub const CONFLICT_MARKER_THEIRS: &str = ">>>>>>>";
pub const MSG_CONFLICT_EMPTY: &str = "No conflict hunks left in this file";
pub const MSG_CONFLICT_UNRESOLVED: &str =
    "{hunks} conflict hunk(s) still unresolved; resolve them before applying the Final Result";
pub const MSG_CONFLICT_EDIT_UPDATED_SUFFIX: &str =
    " updated; press Enter in the conflict view to apply";
pub const MSG_CONFLICT_RESOLVED_HUNK: &str = "Resolved conflict hunk";
pub const MSG_CONFLICT_NOTHING_TO_UNDO: &str = "Nothing to undo in conflict resolution";
pub const CONFLICT_UNDO_LIMIT: usize = 50;
pub const MSG_PART_SEPARATOR: &str = " · ";
pub const ERR_CONFLICT_WRITE: &str = "Failed to write resolved file: ";
pub const MSG_CONFLICT_OPEN_MERGE_VIEW: &str =
    "Conflicts detected — resolve them in the three-pane merge view";
pub const GIT_CONFLICT_ERROR_MARKERS: &[&str] = &[
    "CONFLICT (",
    "Automatic merge failed",
    "could not apply",
    "Resolve all conflicts manually",
];

// ── Multi-repo status & fetch-all ──────────────────────────────────────────
pub const CMD_REV_LIST_AHEAD: &[&str] = &["rev-list", "--left-right", "--count"];
pub const UPSTREAM_SPEC: &str = "@{u}";
pub const MSG_FETCHED_REPOS_PREFIX: &str = "Fetched repos: ";
pub const MSG_FETCHED_REPOS_FAILURES: &str = " (failed: ";
pub const LABEL_REPO_DIRTY: &str = " dirty ";
pub const MSG_REPO_STATUS_ERROR: &str = "unavailable";

// ── AI viewers ─────────────────────────────────────────────────────────────
pub const AI_THINKING: &str = "AI 生成中…";
pub const TITLE_AI_EXPLAIN: &str = " AI Explain ";
pub const TITLE_AI_REVIEW: &str = " AI Review ";
pub const TITLE_AI_PR: &str = " AI PR Description ";
pub const AI_PROMPT_EMPTY: &str = "AI 未返回内容";
pub const CMD_AI_EXPLAIN: &str = "explain";
pub const CMD_AI_REVIEW: &str = "review";
pub const CMD_AI_PR: &str = "pr";
pub const ERR_AI_USAGE: &str = "Usage: :ai explain|review|pr";
pub const AI_BRANCH_BASES: [&str; 5] = [
    "main",
    "master",
    "origin/main",
    "origin/master",
    "origin/develop",
];

// ── Shared git argument helpers for the features above ────────────────────
pub const ARG_NO_EDIT: &str = "--no-edit";
pub const ARG_ALL: &str = "--all";
pub const ARG_EXCLUDE_REMOTES: &str = "--exclude=refs/remotes/*";
pub const ARG_REMOTES: &str = "--remotes";
pub const ARG_GRAPH: &str = "--graph";
pub const ARG_DECORATE: &str = "--decorate";
pub const ARG_REFLOG_WALK: &str = "-g";
pub const ARG_AUTHOR_PREFIX: &str = "--author=";
pub const ARG_GREP_PREFIX: &str = "--grep=";
pub const CMD_CONFIG_USER_NAME: &[&str] = &["config", "user.name"];
pub const CMD_LOG_ONELINE: &[&str] = &["log", "--oneline"];
pub const CMD_DIFF_STAT: &[&str] = &["diff", "--stat"];
pub const RANGE_THREE_DOTS: &str = "...";
pub const FETCH_HEAD_FILE: &str = "FETCH_HEAD";
pub const FETCH_JUST_NOW: &str = "just now";
pub const FETCH_AGO_SUFFIX: &str = " ago";
pub const FETCH_MINUTE_SECS: u64 = 60;
pub const FETCH_HOUR_SECS: u64 = 3600;
pub const FETCH_DAY_SECS: u64 = 86400;
pub const FETCH_UNIT_MINUTE: &str = "m";
pub const FETCH_UNIT_HOUR: &str = "h";
pub const FETCH_UNIT_DAY: &str = "d";
pub const LAST_FETCH_PREFIX: &str = "fetched ";
pub const CMD_STASH_SHOW_STAT_PATCH: &[&str] = &["stash", "show", "--stat", "--patch"];
pub const CMD_LOG_MESSAGES: &str = "log";
pub const LOG_MESSAGES_FORMAT: &str = "--pretty=format:%B%x1e";
pub const COMMIT_MESSAGE_SEP: char = '\x1e';

// ── UI additions for the IDEA-aligned views ────────────────────────────────
pub const LOG_SCOPE_LABEL_BRANCH: &str = "branch";
pub const LOG_SCOPE_LABEL_USER: &str = "user";
pub const LOG_SCOPE_LABEL_REFLOG: &str = "reflog";
pub const LOG_SCOPE_LABEL_FILE: &str = "file:";
pub const MSG_SCOPE_BRANCH_ON: &str = "Log scope: current branch";
pub const MSG_SCOPE_BRANCH_OFF: &str = "Log scope: all branches";
pub const MSG_SCOPE_USER_ON: &str = "Log scope: current user";
pub const MSG_SCOPE_REFLOG_ON: &str = "Log scope: reflog";
pub const MSG_REFLOG_OFF: &str = "Log scope: all branches";
pub const TITLE_SET_UPSTREAM: &str = " Set Upstream ";
pub const MSG_SET_UPSTREAM_PROMPT: &str =
    "The current branch has no upstream. Push and set upstream to origin/";
pub const MSG_STASH_FILES_LOADING: &str = "Loading stash files…";
pub const LOG_SCOPE_USER_FALLBACK: &str = "unknown";
pub const GIT_LOG_CMD: &str = "log";
pub const CMD_DIFF: &[&str] = &["diff"];
pub const MSG_PULLED_REPOS_PREFIX: &str = "Pulled repos: ";
pub const REPO_LIST_SEP: &str = ", ";
pub const REPO_RESULT_CLOSE: &str = ")";
pub const LABEL_RESET_SOFT: &str = "soft";
pub const LABEL_RESET_MIXED: &str = "mixed";
pub const LABEL_RESET_HARD: &str = "hard";
pub const RESET_MODE_OPEN: &str = " (";
pub const RESET_MODE_CLOSE: &str = ")";
pub const BRANCH_RENAME_ARROW: &str = " → ";
pub const ERR_NO_UPSTREAM_TEXT: &str = "no upstream";

// ── New modal / inline UI strings ──────────────────────────────────────────
pub const TITLE_NEW_BRANCH_FROM: &str = " New Branch From Commit ";
pub const PROMPT_NEW_BRANCH_FROM_LABEL: &str = "Base: ";
pub const PROMPT_NEW_TAG_BASE_LABEL: &str = "Base: ";
pub const PROMPT_RENAME_BRANCH_LABEL: &str = "Rename: ";
pub const RESET_MENU_HEADER: &str = "Reset HEAD to ";
pub const HUNK_CONFLICT_PREFIX: &str = " hunk ";
pub const INLINE_BLAME_SEP: &str = " · ";
pub const COMMIT_BOX_SEP: &str = " · ";
pub const NO_BRANCHES_HINT: &str = "没有分支";
pub const NO_STASHES_HINT: &str = "没有 stash，按 S 暂存当前改动";
pub const NO_WORKTREES_HINT: &str = "没有 worktree";
pub const REPO_KIND_LABEL: &str = " repo ";
pub const WORKTREE_CURRENT_MARK: &str = " ● ";
pub const WORKTREE_NORMAL_MARK: &str = "   ";
pub const VIEWER_EMPTY_LOADING: &str = AI_THINKING;
pub const TITLE_CONFLICT_EDIT_OURS: &str = " Edit Ours ";
pub const TITLE_CONFLICT_EDIT_RESULT: &str = " Edit Final Result ";
pub const TITLE_CONFLICT_EDIT_THEIRS: &str = " Edit Theirs ";
pub const CONFLICT_EDIT_HINT: &str = "  Ctrl+S:Save changes  Ctrl+E:External editor  Esc:Cancel";
pub const MODAL_CONFIRM_LABEL: &str = " Confirm     ";
pub const MODAL_CANCEL_LABEL: &str = " Cancel";
pub const RESET_MENU_SOFT_KEY: &str = " s ";
pub const RESET_MENU_MIXED_KEY: &str = " m ";
pub const RESET_MENU_HARD_KEY: &str = " h ";
pub const TITLE_NEW_CHOICE: &str = " ⎇ New ";
pub const NEW_CHOICE_BRANCH_KEY: &str = "b";
pub const NEW_CHOICE_WORKTREE_KEY: &str = "w";
pub const LABEL_NEW_CHOICE_BRANCH: &str = "New branch";
pub const LABEL_NEW_CHOICE_WORKTREE: &str = "New worktree";
pub const DESC_NEW_CHOICE_BRANCH: &str = "create and switch to a new branch from HEAD";
pub const DESC_NEW_CHOICE_WORKTREE: &str = "add a worktree at a path with a new branch";
pub const NEW_CHOICE_HINT: &str = "  b:branch  w:worktree  Esc:cancel";
pub const BRANCH_FILTER_PREFIX: &str = " filter: ";
pub const LOG_FILTER_PREFIX: &str = " search: ";
pub const LOG_SCOPE_PREFIX: &str = " scope: ";

// ── Add to .gitignore (Files view) ─────────────────────────────────────────
pub const GITIGNORE_FILE: &str = ".gitignore";
pub const MSG_GITIGNORE_ADDED: &str = "Added to .gitignore: ";
pub const MSG_GITIGNORE_EXISTS: &str = "Already in .gitignore: ";
pub const ERR_GITIGNORE_READ: &str = "Failed to read .gitignore: ";
pub const ERR_GITIGNORE_WRITE: &str = "Failed to write .gitignore: ";
pub const ERR_NO_FILE_SELECTED: &str = "No file selected";

pub const PROMPT_NEW_BRANCH_FROM_HINT: &str = "  Enter:Create branch  Esc:Cancel";
pub const LOG_LOADING_SUFFIX: &str = " · loading…";
/// Leading marker for non-collapsible list section headers (Local/Remote/Tags
/// in Branches). Deliberately not a triangle so sections are not mistaken for
/// expandable directory rows.
pub const TREE_SECTION_PREFIX: &str = " ▍ ";

// ── In-app keybinding help (`?`) ───────────────────────────────────────────
pub const KEYBINDINGS_FILES_LIST: &[(&str, &str)] = &[
    ("j/k gg/G", "Move"),
    ("Space", "Stage / unstage item"),
    ("a / u", "Stage all / Unstage all"),
    ("Enter", "Fold / unfold directory"),
    ("T", "Dirs / Flat tree"),
    ("h", "Hunk stage"),
    ("b / B", "Blame / Inline blame"),
    ("w / E", "Ignore whitespace / Context"),
    ("A", "Amend toggle"),
    ("e", "Edit file"),
    ("i", "Add to .gitignore"),
    ("dd / x", "Discard changes"),
    ("F7/Shift+F7", "Prev / Next hunk"),
    ("c / p / P", "Commit / Pull / Push"),
    ("Tab", "Focus / Commit box"),
    ("Ctrl+S/Ctrl+G", "Message: commit / AI draft"),
    ("[ / ]", "Switch view"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_FILES_DETAIL: &[(&str, &str)] = &[
    ("j/k gg/G", "Scroll"),
    ("←/→ / $ / 0", "Hscroll / End / Home"),
    ("n / N", "Page down / up"),
    ("F7/Shift+F7", "Prev / Next hunk"),
    ("[ / ]", "Prev / next conflict hunk"),
    ("o / t / b", "Take left / right / both"),
    ("Tab/S-Tab", "Conflict pane"),
    ("← / →", "Click arrows on a conflict hunk"),
    ("u", "Undo conflict choice"),
    ("e", "Edit file / focused pane"),
    ("C", "Resolve conflict menu"),
    ("c / p / P", "Commit / Pull / Push"),
    ("Tab / [ / ]", "Focus / Switch view"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_FILES_MESSAGE: &[(&str, &str)] = &[
    ("Type + Enter", "Edit commit message"),
    ("Ctrl+E", "Open in editor"),
    ("Ctrl+S/Enter", "Commit"),
    ("Ctrl+P", "Commit & push"),
    ("Ctrl+G", "AI draft"),
    ("↑ / ↓", "Recall recent message"),
    ("Esc", "Back to list"),
    ("Tab", "Switch focus"),
    ("c", "Commit dialog"),
];
pub const KEYBINDINGS_BRANCHES: &[(&str, &str)] = &[
    ("j/k gg/G", "Move"),
    ("Space / Enter", "Checkout"),
    ("n", "New branch / worktree"),
    ("m", "Merge into current"),
    ("i", "Rebase onto branch"),
    ("d", "Delete branch / tag"),
    ("F2", "Rename branch"),
    ("t", "Create tag"),
    ("/", "Filter branches"),
    ("c / p / P", "Commit / Pull / Push"),
    ("Tab / [ / ]", "Focus / Switch view"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_LOG: &[(&str, &str)] = &[
    ("j/k gg/G", "Move"),
    ("v", "Local / Remote branches"),
    ("m", "List / Graph"),
    ("/", "Filter commits"),
    ("a / b", "User / Branch scope"),
    ("H", "Reflog timeline"),
    ("f", "File history (detail)"),
    ("i / y / R", "Rebase / Cherry-pick / Revert"),
    ("U / u", "Reset menu / Undo commit"),
    ("o / t", "New branch / Tag"),
    ("Enter", "Checkout commit (list)"),
    ("e / E / D", "AI Explain / Review / PR"),
    ("W / V", "Diff worktree / Compare branch"),
    ("←/→ / n / N", "Hscroll / Detail page"),
    ("c / p / P", "Commit / Pull / Push"),
    ("Tab / [ / ]", "Focus / Switch view"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_STASHES: &[(&str, &str)] = &[
    ("j/k gg/G", "Move"),
    ("S", "Stash changes"),
    ("Space / Enter", "Apply stash"),
    ("u", "Pop stash"),
    ("dd / x", "Drop stash"),
    ("c / p / P", "Commit / Pull / Push"),
    ("Tab / [ / ]", "Focus / Switch view"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_STASH_FILES: &[(&str, &str)] = &[
    ("j/k", "Move file"),
    ("Space", "Apply selected file"),
    ("S", "Stash changes"),
    ("Enter", "Apply stash"),
    ("u", "Pop stash"),
    ("dd / x", "Drop stash"),
    ("Esc", "Back"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_WORKTREES: &[(&str, &str)] = &[
    ("j/k gg/G", "Move"),
    ("Space / Enter", "Switch worktree"),
    ("o", "Add worktree"),
    ("dd / x", "Remove worktree"),
    ("F", "Fetch all repos"),
    ("p", "Pull all repos"),
    ("Tab / [ / ]", "Focus / Switch view"),
    ("r", "Refresh"),
];
