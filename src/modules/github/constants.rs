//! Centralized string constants for the GitHub module (no magic values).

// ── gh executable & non-interactive environment ────────────────────────────
pub const GH_BIN: &str = "gh";
pub const ENV_GH_PROMPT_DISABLED: &str = "GH_PROMPT_DISABLED";
pub const ENV_GH_NO_UPDATE_NOTIFIER: &str = "GH_NO_UPDATE_NOTIFIER";
pub const ENV_NO_COLOR: &str = "NO_COLOR";
pub const ENV_VALUE_DISABLED: &str = "1";
pub const GH_NON_INTERACTIVE_ENV: &[(&str, &str)] = &[
    (ENV_GH_PROMPT_DISABLED, ENV_VALUE_DISABLED),
    (ENV_GH_NO_UPDATE_NOTIFIER, ENV_VALUE_DISABLED),
    (ENV_NO_COLOR, ENV_VALUE_DISABLED),
];

// ── gh subcommands ─────────────────────────────────────────────────────────
pub const CMD_AUTH_STATUS: &[&str] = &["auth", "status"];
pub const CMD_REPO_VIEW: &[&str] = &["repo", "view"];
pub const CMD_PR_LIST: &[&str] = &["pr", "list"];
pub const CMD_PR_VIEW: &[&str] = &["pr", "view"];
pub const CMD_PR_CHECKOUT: &[&str] = &["pr", "checkout"];
pub const CMD_PR_MERGE: &[&str] = &["pr", "merge"];
pub const CMD_PR_CLOSE: &[&str] = &["pr", "close"];
pub const CMD_PR_REOPEN: &[&str] = &["pr", "reopen"];
pub const CMD_ISSUE_LIST: &[&str] = &["issue", "list"];
pub const CMD_ISSUE_VIEW: &[&str] = &["issue", "view"];
pub const CMD_ISSUE_CREATE: &[&str] = &["issue", "create"];
pub const CMD_ISSUE_CLOSE: &[&str] = &["issue", "close"];
pub const CMD_ISSUE_REOPEN: &[&str] = &["issue", "reopen"];
pub const CMD_ISSUE_COMMENT: &[&str] = &["issue", "comment"];
pub const CMD_RUN_LIST: &[&str] = &["run", "list"];
pub const CMD_RUN_VIEW: &[&str] = &["run", "view"];
pub const CMD_RUN_RERUN: &[&str] = &["run", "rerun"];

// ── gh flags & values ──────────────────────────────────────────────────────
pub const FLAG_JSON: &str = "--json";
pub const FLAG_LIMIT: &str = "--limit";
pub const FLAG_STATE: &str = "--state";
pub const FLAG_SEARCH: &str = "--search";
pub const FLAG_ASSIGNEE: &str = "--assignee";
pub const FLAG_AUTHOR: &str = "--author";
pub const FLAG_TITLE: &str = "--title";
pub const FLAG_BODY: &str = "--body";
pub const FLAG_WEB: &str = "--web";
pub const FLAG_MERGE: &str = "--merge";
pub const FLAG_SQUASH: &str = "--squash";
pub const FLAG_REBASE: &str = "--rebase";
pub const FLAG_LOG: &str = "--log";
pub const FLAG_LOG_FAILED: &str = "--log-failed";

pub const GH_STATE_OPEN: &str = "open";
pub const GH_STATE_ALL: &str = "all";
pub const GH_ASSIGNEE_ME: &str = "@me";
pub const GH_SEARCH_REVIEW_REQUESTED_ME: &str = "review-requested:@me";
pub const GH_LIST_LIMIT: &str = "30";

// ── gh JSON field lists ────────────────────────────────────────────────────
pub const REPO_VIEW_FIELDS: &str = "nameWithOwner,url,description,defaultBranchRef,isPrivate";
pub const PR_LIST_FIELDS: &str =
    "number,title,author,state,isDraft,headRefName,baseRefName,reviewDecision,updatedAt,url,labels";
pub const PR_DETAIL_FIELDS: &str = "number,title,body,author,state,isDraft,headRefName,baseRefName,reviewDecision,mergeable,mergeStateStatus,additions,deletions,changedFiles,createdAt,updatedAt,url,labels,assignees,statusCheckRollup,comments";
pub const ISSUE_LIST_FIELDS: &str = "number,title,author,state,labels,assignees,updatedAt,url";
pub const ISSUE_DETAIL_FIELDS: &str =
    "number,title,body,author,state,labels,assignees,createdAt,updatedAt,url,comments";
pub const RUN_LIST_FIELDS: &str = "databaseId,name,displayTitle,status,conclusion,workflowName,headBranch,event,createdAt,updatedAt,url";
pub const RUN_DETAIL_FIELDS: &str = "databaseId,name,displayTitle,status,conclusion,workflowName,headBranch,headSha,event,createdAt,updatedAt,url,jobs";

// ── gh api graphql (contribution calendar) ─────────────────────────────────
pub const CMD_API_GRAPHQL: &[&str] = &["api", "graphql"];
pub const CMD_API: &[&str] = &["api"];
pub const FLAG_RAW_FIELD: &str = "-f";
pub const GRAPHQL_QUERY_PREFIX: &str = "query=";
pub const GRAPHQL_ERROR_JOIN: &str = "; ";
pub const CONTRIBUTIONS_QUERY: &str = "query { viewer { login contributionsCollection(from: \"{from}\", to: \"{to}\") { contributionCalendar { totalContributions weeks { contributionDays { contributionCount date weekday contributionLevel } } } } } }";
pub const CONTRIB_FROM_FORMAT: &str = "{year}-01-01T00:00:00Z";
pub const CONTRIB_TO_FORMAT: &str = "{year}-12-31T23:59:59Z";
pub const ERR_CONTRIB_MISSING_DATA: &str = "GitHub response did not include contribution data";
pub const CONTRIB_LEVEL_NONE: &str = "NONE";
pub const CONTRIB_LEVEL_FIRST_QUARTILE: &str = "FIRST_QUARTILE";
pub const CONTRIB_LEVEL_SECOND_QUARTILE: &str = "SECOND_QUARTILE";
pub const CONTRIB_LEVEL_THIRD_QUARTILE: &str = "THIRD_QUARTILE";
pub const CONTRIB_LEVEL_FOURTH_QUARTILE: &str = "FOURTH_QUARTILE";

// ── repository overview (Summary) ─────────────────────────────────────────
pub const REPO_OVERVIEW_QUERY: &str = "query { repository(owner: \"{owner}\", name: \"{name}\") { pullRequests(states: OPEN) { totalCount } issues(states: OPEN) { totalCount } merged: pullRequests(states: MERGED, first: 20, orderBy: {field: UPDATED_AT, direction: DESC}) { nodes { number title mergedAt } } } }";
pub const PH_OWNER: &str = "{owner}";
pub const PH_NAME: &str = "{name}";
pub const PH_PER_PAGE: &str = "{per_page}";
pub const REPO_NAME_SEPARATOR: char = '/';
pub const OVERVIEW_ACTIONS_ENDPOINT_FORMAT: &str = "repos/{repo}/actions/runs?per_page={per_page}";
pub const OVERVIEW_ACTIONS_PER_PAGE: u32 = 100;
pub const OVERVIEW_ACTIONS_WINDOW_DAYS: i64 = 7;
pub const ERR_OVERVIEW_BAD_REPO: &str = "Invalid repository name (expected owner/name)";
pub const ERR_OVERVIEW_MISSING_DATA: &str =
    "GitHub response did not include repository overview data";
pub const RUN_CONCLUSION_EMPTY: &str = "";
pub const OVERVIEW_PANEL_HEIGHT: u16 = 3;
pub const PANE_TITLE_REPO_OVERVIEW: &str = " Repository ";
pub const OVERVIEW_LOADING: &str = " Loading repository overview…";
pub const OVERVIEW_EMPTY: &str = " —";
pub const OVERVIEW_ERROR_PREFIX: &str = " Failed to load: ";
pub const OVERVIEW_SEPARATOR: &str = " · ";
pub const OVERVIEW_PRS_FORMAT: &str = "PRs {open_pulls} open";
pub const OVERVIEW_ISSUES_FORMAT: &str = "Issues {open_issues} open";
pub const OVERVIEW_ACTIONS_FORMAT: &str = "Actions 7d: {rate}% ({success}/{total})";
pub const OVERVIEW_ACTIONS_NONE: &str = "Actions 7d: no completed runs";
pub const OVERVIEW_LAST_MERGED_FORMAT: &str = "Last merged: #{number} {title} · {date}";
pub const OVERVIEW_LAST_MERGED_NONE: &str = "Last merged: none";
pub const OVERVIEW_TITLE_MAX_CHARS: usize = 32;
pub const OVERVIEW_DATE_CHARS: usize = 10;
pub const ELLIPSIS: &str = "…";
pub const PH_OPEN_PULLS: &str = "{open_pulls}";
pub const PH_OPEN_ISSUES: &str = "{open_issues}";
pub const PH_RATE: &str = "{rate}";
pub const PH_SUCCESS: &str = "{success}";

pub const PH_VIEW: &str = "{view}";
pub const VIEW_COMMAND_REFRESH: &str = "refresh";
pub const VIEW_COMMAND_PULLS: &str = "pulls";
pub const VIEW_COMMAND_PRS: &str = "prs";
pub const VIEW_COMMAND_ISSUES: &str = "issues";
pub const VIEW_COMMAND_ACTIONS: &str = "actions";
pub const VIEW_COMMAND_RUNS: &str = "runs";
pub const VIEW_COMMAND_SUMMARY: &str = "summary";
pub const VIEW_COMMAND_CONTRIBUTIONS: &str = "contributions";
pub const VIEW_COMMAND_CONTRIB: &str = "contrib";

// ── normalized gh state values ─────────────────────────────────────────────
pub const PR_STATE_MERGED: &str = "MERGED";
pub const PR_STATE_CLOSED: &str = "CLOSED";
pub const RUN_STATUS_COMPLETED: &str = "completed";
pub const RUN_CONCLUSION_SUCCESS: &str = "success";
pub const RUN_CONCLUSION_FAILURE: &str = "failure";
pub const RUN_CONCLUSION_CANCELLED: &str = "cancelled";
pub const RUN_CONCLUSION_SKIPPED: &str = "skipped";
pub const RUN_CONCLUSION_NEUTRAL: &str = "neutral";
pub const RUN_CONCLUSION_TIMED_OUT: &str = "timed_out";
pub const RUN_CONCLUSION_ACTION_REQUIRED: &str = "action_required";
pub const RUN_CONCLUSION_STARTUP_FAILURE: &str = "startup_failure";
pub const CHECK_PASS_VALUES: &[&str] = &["success", "pass", "passing"];
pub const CHECK_FAIL_VALUES: &[&str] = &[
    "failure",
    "fail",
    "failing",
    "error",
    "timed_out",
    "cancelled",
    "canceled",
    "action_required",
    "startup_failure",
    "startupfailure",
];
pub const CHECK_SKIP_VALUES: &[&str] = &["skipped", "neutral", "stale"];

/// Case-insensitive substrings in gh stderr that indicate an auth problem.
pub const AUTH_ERROR_MARKERS: &[&str] = &[
    "gh auth login",
    "not logged in",
    "not logged into",
    "authentication",
    "bad credentials",
    "http 401",
    "http 403",
];

// ── error messages ─────────────────────────────────────────────────────────
pub const ERR_GH_MISSING: &str =
    "gh CLI is not installed.\nInstall it from https://cli.github.com/ and run `gh auth login`.";
pub const ERR_GH_AUTH_HINT: &str =
    "GitHub CLI is not authenticated.\nRun `gh auth login` in a terminal.";
pub const ERR_GH_SPAWN: &str = "Failed to run gh: ";
pub const ERR_PARSE_GITHUB_JSON: &str = "Failed to parse gh JSON output: ";
pub const ERR_GH_UNKNOWN: &str = "gh command failed without an error message";
pub const ERR_GH_DETAIL_SEPARATOR: &str = "\n\n";
pub const FALLBACK_UNKNOWN_AUTHOR: &str = "unknown";
pub const FALLBACK_EMPTY_NAME: &str = "(unnamed)";

// ── success messages ───────────────────────────────────────────────────────
pub const MSG_CHECKED_OUT_PR: &str = "Checked out PR #{number}";
pub const MSG_MERGED_PR: &str = "Merged PR #{number}";
pub const MSG_CLOSED_PR: &str = "Closed PR #{number}";
pub const MSG_REOPENED_PR: &str = "Reopened PR #{number}";
pub const MSG_CLOSED_ISSUE: &str = "Closed issue #{number}";
pub const MSG_REOPENED_ISSUE: &str = "Reopened issue #{number}";
pub const MSG_COMMENTED_ISSUE: &str = "Commented on issue #{number}";
pub const MSG_CREATED_ISSUE: &str = "Created issue: ";
pub const MSG_RERUN_TRIGGERED: &str = "Triggered rerun for run #{id}";
pub const MSG_OPENED_BROWSER: &str = "Opened in browser";
pub const MSG_COPIED_ERROR: &str = "Copied error to clipboard";
pub const MSG_TITLE_REQUIRED: &str = "Issue title is required";
pub const MSG_COMMENT_REQUIRED: &str = "Comment body is required";

pub const PH_NUMBER: &str = "{number}";
pub const PH_ID: &str = "{id}";
pub const PH_REPO: &str = "{repo}";
pub const PH_TITLE: &str = "{title}";
pub const PH_COUNT: &str = "{count}";
pub const PH_TOTAL: &str = "{total}";
pub const PH_YEAR: &str = "{year}";
pub const PH_FROM: &str = "{from}";
pub const PH_TO: &str = "{to}";
pub const PH_MONTH: &str = "{month}";
pub const PH_DAY: &str = "{day}";
pub const PH_DATE: &str = "{date}";
pub const SPACE: &str = " ";
pub const PH_LABEL: &str = "{label}";
pub const PH_AUTHOR: &str = "{author}";
pub const PH_CREATED: &str = "{created}";
pub const PH_UPDATED: &str = "{updated}";
pub const PH_URL: &str = "{url}";
pub const PH_HEAD: &str = "{head}";
pub const PH_BASE: &str = "{base}";
pub const PH_REVIEW: &str = "{review}";
pub const PH_MERGEABLE: &str = "{mergeable}";
pub const PH_MERGE_STATE: &str = "{merge}";
pub const PH_ADDITIONS: &str = "{additions}";
pub const PH_DELETIONS: &str = "{deletions}";
pub const PH_FILES: &str = "{files}";
pub const PH_LABELS: &str = "{labels}";
pub const PH_ASSIGNEES: &str = "{assignees}";
pub const PH_PASSED: &str = "{passed}";
pub const PH_FAILED: &str = "{failed}";
pub const PH_PENDING: &str = "{pending}";
pub const PH_SKIPPED: &str = "{skipped}";
pub const PH_WORKFLOW: &str = "{workflow}";
pub const PH_BRANCH: &str = "{branch}";
pub const PH_EVENT: &str = "{event}";
pub const PH_SHA: &str = "{sha}";
pub const PH_FILTER: &str = "{filter}";

// ── module identity / views ────────────────────────────────────────────────
pub const MODULE_TITLE: &str = "GitHub";
pub const TAB_LABEL_SUMMARY: &str = "Summary";
pub const TAB_LABEL_PULLS: &str = "Pulls";
pub const TAB_LABEL_ISSUES: &str = "Issues";
pub const TAB_LABEL_ACTIONS: &str = "Actions";
pub const VIEW_SUMMARY_LOWER: &str = "summary";
pub const VIEW_PULLS_LOWER: &str = "pulls";
pub const VIEW_ISSUES_LOWER: &str = "issues";
pub const VIEW_RUNS_LOWER: &str = "runs";
pub const FOCUS_LIST: &str = "list";
pub const FOCUS_DETAIL: &str = "detail";
pub const CONTEXT_SEPARATOR: &str = " · ";
pub const PILL_COUNT_FORMAT: &str = " {label} {count} ";
pub const HEADER_TITLE_PLAIN: &str = " GitHub ";
pub const HEADER_TITLE_REPO: &str = " GitHub · {repo} ";
pub const HEADER_SEPARATOR: &str = " │ ";

// session keys
pub const SESSION_TAB_SUMMARY: &str = "summary";
/// Older sessions stored the home view under `contributions`; restore as Summary.
pub const SESSION_TAB_CONTRIBUTIONS_LEGACY: &str = "contributions";
pub const SESSION_TAB_PULLS: &str = "pulls";
pub const SESSION_TAB_ISSUES: &str = "issues";
pub const SESSION_TAB_ACTIONS: &str = "actions";
pub const SESSION_FILTER_PULLS_OPEN: &str = "open";
pub const SESSION_FILTER_PULLS_REVIEW: &str = "review";
pub const SESSION_FILTER_PULLS_ALL: &str = "all";
pub const SESSION_FILTER_ISSUES_ASSIGNED: &str = "assigned";
pub const SESSION_FILTER_ISSUES_CREATED: &str = "created";
pub const SESSION_FILTER_ISSUES_OPEN: &str = "open";

// ── filter labels ──────────────────────────────────────────────────────────
pub const FILTER_PULLS_OPEN: &str = "Open";
pub const FILTER_PULLS_REVIEW: &str = "Review requested";
pub const FILTER_PULLS_ALL: &str = "All";
pub const FILTER_ISSUES_ASSIGNED: &str = "Assigned to me";
pub const FILTER_ISSUES_CREATED: &str = "Created by me";
pub const FILTER_ISSUES_OPEN: &str = "All open";
pub const FILTER_LABEL_FORMAT: &str = "Filter: {filter}  (f to cycle)";
pub const RUNS_SCOPE_LABEL: &str = "Latest 30 workflow runs";

// ── status line ────────────────────────────────────────────────────────────
pub const STATUS_LOADING: &str = "loading";
pub const STATUS_GH_MISSING: &str = "gh missing";
pub const STATUS_GH_AUTH: &str = "gh not logged in";
pub const STATUS_GH_ERROR: &str = "gh error";
pub const STATUS_VIEW_FORMAT: &str = "{repo} · {view} {count}";

// ── spinner & loading ──────────────────────────────────────────────────────
pub const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
pub const SPINNER_TITLE_SUFFIX: &str = " ";
pub const MSG_BOOTSTRAPPING: &str = " Loading GitHub…";
pub const MSG_DETAIL_LOADING: &str = " Loading details…";
pub const MSG_SELECT_ITEM: &str = "Select an item on the left to view details.";
pub const MSG_RETRY_HINT: &str = "Press r to retry";

// ── list pane ──────────────────────────────────────────────────────────────
pub const PANE_TITLE_LIST_PULLS: &str = " Pulls ";
pub const PANE_TITLE_LIST_ISSUES: &str = " Issues ";
pub const PANE_TITLE_LIST_RUNS: &str = " Actions ";
pub const PANE_TITLE_DETAIL: &str = " Details ";
pub const DETAIL_TITLE_PULL: &str = " Pull #{number} ";
pub const DETAIL_TITLE_ISSUE: &str = " Issue #{number} ";
pub const DETAIL_TITLE_RUN: &str = " Run #{id} ";
pub const LIST_EMPTY_PULLS: &str = "  No pull requests";
pub const LIST_EMPTY_ISSUES: &str = "  No issues";
pub const LIST_EMPTY_RUNS: &str = "  No workflow runs";
pub const LIST_LOADING: &str = "  Loading…";
pub const LIST_ERROR_PREFIX: &str = "  Failed to load: ";
pub const LIST_ITEM_SELECTED_SYMBOL: &str = "▶ ";
pub const HASH_PREFIX: &str = "#";

// ── detail rendering ───────────────────────────────────────────────────────
pub const STATE_LABEL_OPEN: &str = "OPEN";
pub const STATE_LABEL_CLOSED: &str = "CLOSED";
pub const STATE_LABEL_MERGED: &str = "MERGED";
pub const STATE_LABEL_DRAFT: &str = "DRAFT";
pub const STATE_LABEL_SUCCESS: &str = "success";
pub const STATE_LABEL_PENDING: &str = "pending";
pub const STATE_LABEL_FAILURE: &str = "failure";
pub const STATE_LABEL_SKIPPED: &str = "skipped";
pub const STATE_LABEL_COMPLETED: &str = "completed";
pub const STATE_LABEL_CANCELLED: &str = "cancelled";
pub const ICON_OPEN: &str = "●";
pub const ICON_MERGED: &str = "✔";
pub const ICON_DRAFT: &str = "◐";
pub const ICON_FAILURE: &str = "✕";
pub const ICON_PENDING: &str = "◌";
pub const ICON_SKIPPED: &str = "⊘";
pub const ICON_CHECK_PASS: &str = "✓";
pub const ICON_CHECK_FAIL: &str = "✗";
pub const DETAIL_AUTHOR_FORMAT: &str = "by @{author}";
pub const DETAIL_BRANCH_FORMAT: &str = "branch: {head} → {base}";
pub const DETAIL_REVIEW_FORMAT: &str =
    "review: {review} · mergeable: {mergeable} · merge state: {merge}";
pub const DETAIL_CHANGES_FORMAT: &str = "changes: +{additions} -{deletions} · {files} files";
pub const DETAIL_LABELS_FORMAT: &str = "labels: {labels}";
pub const DETAIL_ASSIGNEES_FORMAT: &str = "assignees: {assignees}";
pub const DETAIL_DATES_FORMAT: &str = "updated: {updated} · created: {created}";
pub const DETAIL_URL_FORMAT: &str = "url: {url}";
pub const DETAIL_CHECKS_SUMMARY_FORMAT: &str =
    "checks: ✓ {passed} · ✗ {failed} · ◌ {pending} · ⊘ {skipped}";
pub const DETAIL_CHECK_MORE_FORMAT: &str = "  … {count} more checks";
pub const DETAIL_COMMENTS_MORE_FORMAT: &str = "… {count} earlier comments hidden";
pub const DETAIL_SECTION_BODY: &str = "── Description ──";
pub const DETAIL_SECTION_COMMENTS: &str = "── Comments ({count}) ──";
pub const DETAIL_SECTION_JOBS: &str = "── Jobs ({count}) ──";
pub const DETAIL_EMPTY_BODY: &str = "(no description)";
pub const DETAIL_EMPTY_JOBS: &str = "(no jobs)";
pub const DETAIL_EMPTY_VALUE: &str = "—";
pub const DETAIL_EMPTY_COMMENTS: &str = "(no comments)";
pub const DETAIL_JOBS_MORE_FORMAT: &str = "… {count} more jobs";
pub const DETAIL_TRUNCATED_SUFFIX: &str = "… (truncated)";
pub const DETAIL_RUN_META_FORMAT: &str = "branch: {branch} · event: {event} · commit: {sha}";
pub const DETAIL_WORKFLOW_FORMAT: &str = "workflow: {workflow}";
pub const DETAIL_COMMENT_HEADER_FORMAT: &str = "@{author} · {created}";
pub const DETAIL_DIVIDER: &str = "────────────────────────────────────────────────";
pub const DETAIL_HINT_LOGS: &str = "Press l to view run logs";
pub const DETAIL_MAX_CHECK_LINES: usize = 12;
pub const DETAIL_MAX_COMMENTS: usize = 3;
pub const DETAIL_MAX_JOBS: usize = 20;
pub const DETAIL_MAX_BODY_LINES: usize = 500;

// ── layout ─────────────────────────────────────────────────────────────────
pub const LIST_PANE_PERCENT: u16 = 42;
pub const DETAIL_PANE_PERCENT: u16 = 58;
pub const CONFIRM_MODAL_WIDTH: u16 = 64;
pub const CONFIRM_MODAL_HEIGHT: u16 = 9;
pub const ERROR_MODAL_WIDTH: u16 = 84;
pub const ERROR_MODAL_HEIGHT: u16 = 14;
pub const COMMENT_MODAL_WIDTH: u16 = 72;
pub const COMMENT_MODAL_HEIGHT: u16 = 16;
pub const NEW_ISSUE_MODAL_WIDTH: u16 = 72;
pub const NEW_ISSUE_MODAL_HEIGHT: u16 = 20;
pub const LOG_MODAL_WIDTH: u16 = 112;
pub const LOG_MODAL_HEIGHT: u16 = 38;

// ── key bindings (help modal) ──────────────────────────────────────────────
pub const KEYBINDINGS_PULLS: &[(&str, &str)] = &[
    ("1 2 3 4", "Switch view"),
    ("[ / ]", "Cycle view"),
    ("j/k", "Move / scroll"),
    ("Tab / Enter", "List / detail"),
    ("gg / G", "Top / bottom"),
    ("f / F", "Cycle filter"),
    ("c", "Checkout PR branch"),
    ("m", "Merge PR"),
    ("x / X", "Close / reopen PR"),
    ("a", "AI summary"),
    ("o", "Open in browser"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_ISSUES: &[(&str, &str)] = &[
    ("1 2 3 4", "Switch view"),
    ("[ / ]", "Cycle view"),
    ("j/k", "Move / scroll"),
    ("Tab / Enter", "List / detail"),
    ("gg / G", "Top / bottom"),
    ("f / F", "Cycle filter"),
    ("n", "New issue"),
    ("c", "Comment on issue"),
    ("x / X", "Close / reopen issue"),
    ("a", "AI summary"),
    ("o", "Open in browser"),
    ("r", "Refresh"),
];
pub const KEYBINDINGS_ACTIONS: &[(&str, &str)] = &[
    ("1 2 3 4", "Switch view"),
    ("[ / ]", "Cycle view"),
    ("j/k", "Move / scroll"),
    ("Tab / Enter", "List / detail"),
    ("gg / G", "Top / bottom"),
    ("l", "View run logs"),
    ("R", "Rerun run"),
    ("o", "Open in browser"),
    ("r", "Refresh"),
];

// ── modal: confirm ─────────────────────────────────────────────────────────
pub const CONFIRM_TITLE_MERGE: &str = " Merge Pull Request ";
pub const CONFIRM_MSG_MERGE: &str = "Merge PR #{number} \"{title}\"?";
pub const CONFIRM_HINT_MERGE: &str = "y merge commit · s squash · r rebase · Esc cancel";
pub const CONFIRM_TITLE_CLOSE_PR: &str = " Close Pull Request ";
pub const CONFIRM_MSG_CLOSE_PR: &str = "Close PR #{number} \"{title}\"?";
pub const CONFIRM_TITLE_CLOSE_ISSUE: &str = " Close Issue ";
pub const CONFIRM_MSG_CLOSE_ISSUE: &str = "Close issue #{number} \"{title}\"?";
pub const CONFIRM_TITLE_RERUN: &str = " Rerun Workflow Run ";
pub const CONFIRM_MSG_RERUN: &str = "Rerun run #{id} \"{title}\"?";
pub const CONFIRM_HINT_YES_NO: &str = "y confirm · n / Esc cancel";

// ── modal: error ───────────────────────────────────────────────────────────
pub const ERROR_MODAL_TITLE: &str = " ⚠ Error ";
pub const ERROR_MODAL_HINT: &str = "y copy · Esc close";

// ── modal: input ───────────────────────────────────────────────────────────
pub const TITLE_COMMENT_ISSUE: &str = " Comment on Issue #{number} ";
pub const COMMENT_PLACEHOLDER: &str = "Write a comment…";
pub const COMMENT_HINT: &str = "Ctrl+E editor · Ctrl+S submit · Esc cancel";
pub const TITLE_NEW_ISSUE: &str = " New Issue ";
pub const NEW_ISSUE_TITLE_LABEL: &str = "Title";
pub const NEW_ISSUE_BODY_LABEL: &str = "Body";
pub const NEW_ISSUE_TITLE_PLACEHOLDER: &str = "Issue title…";
pub const NEW_ISSUE_BODY_PLACEHOLDER: &str = "Describe the issue… (optional)";
pub const NEW_ISSUE_HINT: &str = "Tab switch field · Ctrl+E editor · Ctrl+S submit · Esc cancel";
pub const EDIT_FILE_COMMENT_BODY: &str = "comment.md";
pub const EDIT_FILE_ISSUE_BODY: &str = "issue-body.md";
pub const MSG_COMMENT_UPDATED: &str = "Updated comment from editor";
pub const MSG_ISSUE_BODY_UPDATED: &str = "Updated issue body from editor";
pub const KEY_OPEN_EDITOR: char = 'e';
pub const INPUT_CURSOR: &str = "▏";
pub const INPUT_PREFIX: &str = "> ";

// ── modal: run log viewer ──────────────────────────────────────────────────
pub const LOG_VIEWER_TITLE: &str = " Log · Run #{id} ";
pub const LOG_VIEWER_LOADING: &str = " Loading run logs…";
pub const LOG_VIEWER_EMPTY: &str = "No logs available for this run.";
pub const LOG_VIEWER_HINT: &str = "j/k scroll · Ctrl+d/u page · g/G top/bottom · Esc close";

// ── contributions view ─────────────────────────────────────────────────────
pub const CONTRIB_SCOPE_LABEL: &str = "Contribution calendar";
pub const PANE_TITLE_CONTRIBUTIONS: &str = " Contributions ";
pub const PANE_TITLE_YEARS: &str = " Years ";
pub const CONTRIB_YEAR_COUNT: usize = 6;
pub const CONTRIB_DATE_FMT: &str = "%Y-%m-%d";
pub const CONTRIB_YEAR_PANE_WIDTH: u16 = 12;
pub const CONTRIB_DAY_LABEL_WIDTH: u16 = 4;
pub const CONTRIB_CELL_WIDTH_WIDE: u16 = 2;
pub const CONTRIB_CELL_WIDTH_NARROW: u16 = 1;
pub const CONTRIB_CELL: &str = "■";
pub const CONTRIB_MONTH_LABELS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
pub const CONTRIB_WEEKDAY_LABELS: [&str; 7] = ["", "Mon", "", "Wed", "", "Fri", ""];
pub const CONTRIB_TITLE_FORMAT: &str = "{total} contributions in {year}";
pub const CONTRIB_SELECTED_NONE: &str = "No contributions on {date}";
pub const CONTRIB_SELECTED_ONE: &str = "1 contribution on {date}";
pub const CONTRIB_SELECTED_MANY: &str = "{count} contributions on {date}";
pub const CONTRIB_DATE_FORMAT: &str = "{month} {day}, {year}";
pub const CONTRIB_LEGEND_LESS: &str = "Less";
pub const CONTRIB_LEGEND_MORE: &str = "More";
pub const CONTRIB_LEGEND_SEPARATOR: &str = "  ";
pub const CONTRIB_LOADING: &str = " Loading contributions…";
pub const CONTRIB_EMPTY: &str = " No contribution data for this year";
pub const CONTRIB_SELECT_HINT: &str =
    "h/l day · j/k week · y/Y year · gg/G first/last · click to select";
pub const KEYBINDINGS_SUMMARY: &[(&str, &str)] = &[
    ("1 2 3 4", "Switch view"),
    ("[ / ]", "Cycle view"),
    ("h j k l / arrows", "Move day / week"),
    ("gg / G", "First / last day"),
    ("y / Y", "Older / newer year"),
    ("r", "Refresh"),
];

// ── text sanitising ────────────────────────────────────────────────────────
pub const TAB_REPLACEMENT: &str = "    ";
