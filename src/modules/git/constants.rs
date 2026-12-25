//! Centralized string constants for the Git module (no magic values).

// ── Git executable & environment ───────────────────────────────────────────
pub const GIT_BIN: &str = "git";
pub const ENV_GIT_SEQUENCE_EDITOR: &str = "GIT_SEQUENCE_EDITOR";
pub const ENV_GIT_EDITOR: &str = "GIT_EDITOR";
pub const EDITOR_NOOP: &str = "true";

// ── Hidden CLI modes used as Git editors ───────────────────────────────────
pub const CLI_GIT_SEQUENCE_EDITOR: &str = "--git-sequence-editor";
pub const CLI_GIT_MESSAGE_EDITOR: &str = "--git-message-editor";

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
    "--oneline",
    "--decorate",
    "--all",
    "-n",
    "100",
];
pub const CMD_WORKTREE_LIST: &[&str] = &["worktree", "list", "--porcelain"];
pub const CMD_DIFF_UNSTAGED: &[&str] = &["diff", "--no-ext-diff", "--unified=3", "--"];
pub const CMD_DIFF_STAGED: &[&str] = &["diff", "--cached", "--no-ext-diff", "--unified=3", "--"];
pub const CMD_FILE_DIFF: &[&str] = &["diff", "--", "--"];
pub const CMD_FILE_DIFF_CACHED: &[&str] = &["diff", "--cached", "--", "--"];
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
pub const CMD_ADD: &[&str] = &["add", "--"];
pub const CMD_ADD_ALL: &[&str] = &["add", "-A"];
pub const CMD_RESET_PATH: &[&str] = &["reset", "HEAD", "--"];
pub const CMD_RESET_ALL: &[&str] = &["reset"];
pub const CMD_CLEAN_PATH: &[&str] = &["clean", "-f", "--"];
pub const CMD_CHECKOUT_PATH: &[&str] = &["checkout", "--"];
pub const CMD_CHECKOUT_OURS: &[&str] = &["checkout", "--ours", "--"];
pub const CMD_CHECKOUT_THEIRS: &[&str] = &["checkout", "--theirs", "--"];
pub const CMD_CHECKOUT_BRANCH: &[&str] = &["checkout"];
pub const CMD_CHECKOUT_NEW_BRANCH: &[&str] = &["checkout", "-b"];
pub const CMD_COMMIT: &[&str] = &["commit", "-m"];
pub const CMD_PULL: &[&str] = &["pull"];
pub const CMD_PUSH: &[&str] = &["push"];
pub const CMD_STASH_PUSH: &[&str] = &["stash", "push"];
pub const CMD_STASH_APPLY: &[&str] = &["stash", "apply"];
pub const CMD_STASH_POP: &[&str] = &["stash", "pop"];
pub const CMD_STASH_DROP: &[&str] = &["stash", "drop"];
pub const CMD_STASH_SHOW: &[&str] = &["stash", "show", "-p"];
pub const CMD_MERGE_ABORT: &[&str] = &["merge", "--abort"];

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
pub const REBASE_TODO_COMMENT: &str = "# Interactive rebase todo edited in devbox-tui";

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
pub const MSG_SWITCHED_REPO: &str = "Switched repository to ";
pub const MSG_STAGED_HUNK: &str = "Staged hunk in ";
pub const MSG_UNSTAGED_HUNK: &str = "Unstaged hunk in ";
pub const MSG_STAGED_LINE: &str = "Staged selected line in ";
pub const MSG_UNSTAGED_LINE: &str = "Unstaged selected line in ";
pub const MSG_NO_DIFF: &str = "No diff for hunk staging";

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

// ── UI labels ──────────────────────────────────────────────────────────────
pub const LABEL_MERGING: &str = " merging ";
pub const LABEL_REBASING: &str = " rebasing ";
pub const LABEL_CHERRY_PICKING: &str = " cherry-picking ";
pub const LABEL_REVERTING: &str = " reverting ";
pub const LABEL_GRAPH: &str = "Graph";
pub const LABEL_WORKTREES: &str = "Worktrees";
pub const LABEL_BLAME: &str = "Blame";
pub const LABEL_HUNK_STAGE: &str = "Hunk Stage";
pub const TITLE_REBASE_TODO: &str = " ◈ Interactive Rebase ";
pub const LABEL_NOT_REPO: &str = "Not inside a Git repository. Press 'r' to retry.";
pub const LABEL_DETAIL_HINT: &str = "Select an item to view details.";
