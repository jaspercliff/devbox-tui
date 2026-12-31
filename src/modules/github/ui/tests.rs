use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Modifier;
use ratatui::text::Line;

use super::super::client::*;
use super::super::constants::*;
use super::super::state::{
    GitHubConfirm, GitHubDetail, GitHubErrorModal, GitHubInput, GitHubLogViewer, GitHubModule,
    GitHubTab, NewIssueField, click_kind,
};
use super::detail::{issue_state_visual, pull_state_visual, run_state_visual};
use super::render_github;
use super::text::*;
use crate::click::{self, Click};
use crate::theme;

const TERM_WIDTH: u16 = 160;
const TERM_HEIGHT: u16 = 48;
const REPO_NAME: &str = "octo/demo";
const REPO_URL: &str = "https://github.com/octo/demo";
const ACTOR_ALICE: &str = "alice";
const ACTOR_BOB: &str = "bob";
const BRANCH_MAIN: &str = "main";
const BRANCH_FEATURE: &str = "feat/login";
const PR_TITLE_LOGIN: &str = "Fix login";
const PR_TITLE_TESTS: &str = "Add tests";
const ISSUE_TITLE_CRASH: &str = "Crash on start";
const RUN_TITLE_BUILD: &str = "Build main";
const COMMENT_BODY: &str = "Looks good";
const ERROR_BOOM: &str = "boom";
const LOG_LINE_COUNT: usize = 80;

fn sample_repo() -> GhRepo {
    GhRepo {
        name_with_owner: REPO_NAME.to_string(),
        url: REPO_URL.to_string(),
        description: "demo repo".to_string(),
        default_branch: BRANCH_MAIN.to_string(),
        is_private: false,
    }
}

fn sample_pr(number: u64, title: &str) -> GhPr {
    GhPr {
        number,
        title: title.to_string(),
        author: ACTOR_ALICE.to_string(),
        state: "OPEN".to_string(),
        is_draft: false,
        head_ref: BRANCH_FEATURE.to_string(),
        base_ref: BRANCH_MAIN.to_string(),
        review_decision: "REVIEW_REQUIRED".to_string(),
        updated_at: "2026-01-02".to_string(),
        url: REPO_URL.to_string(),
        labels: vec!["bug".to_string()],
    }
}

fn sample_issue(number: u64, title: &str) -> GhIssue {
    GhIssue {
        number,
        title: title.to_string(),
        author: ACTOR_ALICE.to_string(),
        state: "OPEN".to_string(),
        labels: vec!["bug".to_string()],
        assignees: vec![ACTOR_ALICE.to_string()],
        updated_at: "2026-01-02".to_string(),
        url: REPO_URL.to_string(),
    }
}

fn sample_run(id: u64, title: &str) -> GhRun {
    GhRun {
        id,
        name: "CI".to_string(),
        display_title: title.to_string(),
        status: "completed".to_string(),
        conclusion: "success".to_string(),
        workflow_name: "CI".to_string(),
        head_branch: BRANCH_MAIN.to_string(),
        event: "push".to_string(),
        created_at: "2026-01-01".to_string(),
        updated_at: "2026-01-02".to_string(),
        url: REPO_URL.to_string(),
    }
}

fn sample_pull_detail() -> GhPrDetail {
    GhPrDetail {
        number: 1,
        title: PR_TITLE_LOGIN.to_string(),
        body: "Fixes the login flow".to_string(),
        author: ACTOR_ALICE.to_string(),
        state: "OPEN".to_string(),
        is_draft: false,
        head_ref: BRANCH_FEATURE.to_string(),
        base_ref: BRANCH_MAIN.to_string(),
        review_decision: "APPROVED".to_string(),
        mergeable: "MERGEABLE".to_string(),
        merge_state_status: "CLEAN".to_string(),
        additions: 10,
        deletions: 2,
        changed_files: 3,
        created_at: "2026-01-01".to_string(),
        updated_at: "2026-01-02".to_string(),
        url: REPO_URL.to_string(),
        labels: vec!["bug".to_string()],
        assignees: vec![ACTOR_ALICE.to_string()],
        checks: vec![
            GhCheck {
                name: "ci/build".to_string(),
                state: CheckState::Success,
                raw: "SUCCESS".to_string(),
            },
            GhCheck {
                name: "ci/lint".to_string(),
                state: CheckState::Failure,
                raw: "FAILURE".to_string(),
            },
            GhCheck {
                name: "ci/e2e".to_string(),
                state: CheckState::Pending,
                raw: "IN_PROGRESS".to_string(),
            },
        ],
        comments: vec![GhComment {
            author: ACTOR_BOB.to_string(),
            body: COMMENT_BODY.to_string(),
            created_at: "2026-01-03".to_string(),
        }],
    }
}

fn sample_issue_detail() -> GhIssueDetail {
    GhIssueDetail {
        number: 5,
        title: ISSUE_TITLE_CRASH.to_string(),
        body: "Crashes on startup".to_string(),
        author: ACTOR_ALICE.to_string(),
        state: "OPEN".to_string(),
        labels: vec!["bug".to_string()],
        assignees: vec![ACTOR_ALICE.to_string()],
        created_at: "2026-01-01".to_string(),
        updated_at: "2026-01-02".to_string(),
        url: REPO_URL.to_string(),
        comments: vec![GhComment {
            author: ACTOR_BOB.to_string(),
            body: COMMENT_BODY.to_string(),
            created_at: "2026-01-03".to_string(),
        }],
    }
}

fn sample_run_detail() -> GhRunDetail {
    GhRunDetail {
        id: 77,
        name: "CI".to_string(),
        display_title: RUN_TITLE_BUILD.to_string(),
        status: "completed".to_string(),
        conclusion: "success".to_string(),
        workflow_name: "CI".to_string(),
        head_branch: BRANCH_MAIN.to_string(),
        head_sha: "abcdef1234567890".to_string(),
        event: "push".to_string(),
        created_at: "2026-01-01".to_string(),
        updated_at: "2026-01-02".to_string(),
        url: REPO_URL.to_string(),
        jobs: vec![GhJob {
            name: "build".to_string(),
            status: "completed".to_string(),
            conclusion: "success".to_string(),
            steps: vec![GhStep {
                name: "checkout".to_string(),
                status: "completed".to_string(),
                conclusion: "success".to_string(),
            }],
        }],
    }
}

fn ready_module() -> GitHubModule {
    let mut module = GitHubModule::new();
    module.repo = Some(sample_repo());
    module.started = true;
    module.sub_tab = GitHubTab::Pulls;
    module
}

const CONTRIB_LOGIN: &str = "octocat";

fn contrib_day(date: &str, count: u32, level: u8, weekday: u8) -> GhContributionDay {
    GhContributionDay {
        date: date.to_string(),
        count,
        level,
        weekday,
    }
}

fn sample_contributions() -> GhContributionCalendar {
    GhContributionCalendar {
        login: CONTRIB_LOGIN.to_string(),
        year: 2026,
        total: 6,
        weeks: vec![
            GhContributionWeek {
                days: vec![
                    contrib_day("2026-01-01", 3, 1, 4),
                    contrib_day("2026-01-02", 0, 0, 5),
                    contrib_day("2026-01-03", 2, 4, 6),
                ],
            },
            GhContributionWeek {
                days: vec![
                    contrib_day("2026-01-04", 0, 0, 0),
                    contrib_day("2026-01-05", 1, 1, 1),
                    contrib_day("2026-01-06", 0, 0, 2),
                    contrib_day("2026-01-07", 0, 0, 3),
                    contrib_day("2026-01-08", 0, 0, 4),
                    contrib_day("2026-01-09", 0, 0, 5),
                    contrib_day("2026-01-10", 0, 0, 6),
                ],
            },
            GhContributionWeek {
                days: vec![
                    contrib_day("2026-01-11", 0, 0, 0),
                    contrib_day("2026-01-12", 0, 0, 1),
                    contrib_day("2026-01-13", 0, 0, 2),
                    contrib_day("2026-01-14", 0, 0, 3),
                    contrib_day("2026-01-15", 0, 0, 4),
                    contrib_day("2026-01-16", 0, 0, 5),
                    contrib_day("2026-01-17", 0, 0, 6),
                ],
            },
        ],
    }
}

fn wide_contributions() -> GhContributionCalendar {
    let mut calendar = sample_contributions();
    let base = calendar.weeks[1].clone();
    calendar.weeks = (0..CONTRIB_NARROW_WEEKS).map(|_| base.clone()).collect();
    calendar.total = 42;
    calendar
}

const CONTRIB_NARROW_WEEKS: usize = 40;

fn sample_overview() -> GhRepoOverview {
    GhRepoOverview {
        open_pulls: 3,
        open_issues: 1,
        last_merge: Some(GhMergeInfo {
            number: 12,
            title: PR_TITLE_LOGIN.to_string(),
            merged_at: "2026-12-30T10:00:00Z".to_string(),
        }),
        actions_total: 3,
        actions_success: 2,
    }
}

fn contrib_module() -> GitHubModule {
    let mut module = ready_module();
    module.sub_tab = GitHubTab::Summary;
    module.contrib_year = 2026;
    module.contrib_years = vec![2026, 2025, 2024, 2023, 2022, 2021];
    module.contributions = Some(sample_contributions());
    module.contrib_selected = Some("2026-01-01".to_string());
    module
}

fn render_lines_with(module: &mut GitHubModule, width: u16, height: u16) -> Vec<String> {
    click::clear();
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| render_github(module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    buffer
        .content()
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect()
}

fn render_lines(module: &mut GitHubModule) -> Vec<String> {
    render_lines_with(module, TERM_WIDTH, TERM_HEIGHT)
}

fn render_text(module: &mut GitHubModule) -> String {
    render_lines(module).join("\n")
}

// ── Text helpers & state visuals ───────────────────────────────────────────

#[test]
fn test_text_helpers() {
    assert_eq!(char_width('a'), 1);
    assert_eq!(char_width('中'), 2);
    assert_eq!(display_width("ab中"), 4);
    assert_eq!(display_width(""), 0);

    assert_eq!(sanitize_inline("a\n\tb\u{7}  "), "a  b");
    assert_eq!(sanitize_inline("  x  y  "), "x  y");

    assert_eq!(sanitize_block("a\tb\r\nc\n\n"), vec!["a    b", "c"]);
    assert!(sanitize_block("").is_empty());
    assert_eq!(sanitize_block("single"), vec!["single"]);

    let lines = vec![Line::from("abcde"), Line::from(""), Line::from("ab")];
    assert_eq!(wrapped_line_count(&lines, 3), 2 + 1 + 1);
    assert_eq!(max_scroll_for(&lines, 3, 2), 2);
    assert_eq!(max_scroll_for(&lines, 3, 10), 0);
}

#[test]
fn test_state_visuals() {
    assert_eq!(pull_state_visual("OPEN", false).0, ICON_OPEN);
    assert_eq!(pull_state_visual("open", false).1, STATE_LABEL_OPEN);
    assert_eq!(pull_state_visual("OPEN", true).0, ICON_DRAFT);
    assert_eq!(pull_state_visual("MERGED", false).0, ICON_MERGED);
    assert_eq!(pull_state_visual("CLOSED", false).0, ICON_FAILURE);

    assert_eq!(issue_state_visual("OPEN").0, ICON_OPEN);
    assert_eq!(issue_state_visual("CLOSED").0, ICON_MERGED);
    assert_eq!(issue_state_visual("closed").1, STATE_LABEL_CLOSED);

    assert_eq!(run_state_visual("completed", "success").0, ICON_MERGED);
    assert_eq!(run_state_visual("completed", "failure").0, ICON_FAILURE);
    assert_eq!(run_state_visual("completed", "timed_out").0, ICON_FAILURE);
    assert_eq!(
        run_state_visual("completed", "startup_failure").0,
        ICON_FAILURE
    );
    assert_eq!(
        run_state_visual("completed", "action_required").0,
        ICON_FAILURE
    );
    assert_eq!(run_state_visual("completed", "skipped").0, ICON_SKIPPED);
    assert_eq!(run_state_visual("completed", "neutral").0, ICON_SKIPPED);
    assert_eq!(run_state_visual("completed", "cancelled").0, ICON_SKIPPED);
    assert_eq!(run_state_visual("completed", "other").0, ICON_OPEN);
    assert_eq!(run_state_visual("in_progress", "").0, ICON_PENDING);
    assert_eq!(run_state_visual("queued", "").1, STATE_LABEL_PENDING);
}

// ── Frame states ───────────────────────────────────────────────────────────

#[test]
fn test_header_pills_counts_and_clicks() {
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN), sample_pr(2, PR_TITLE_TESTS)];
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];

    let lines = render_lines(&mut m);
    assert!(lines[0].contains(&HEADER_TITLE_REPO.replace(PH_REPO, REPO_NAME)));
    assert!(lines[1].contains("Summary 0"));
    assert!(lines[1].contains("Pulls 2"));
    assert!(lines[1].contains("Issues 1"));
    assert!(lines[1].contains("Actions 0"));
    assert!(lines[1].contains(&FILTER_LABEL_FORMAT.replace(PH_FILTER, FILTER_PULLS_OPEN)));

    // Pills register sub-tab click regions: " Summary 0 " + surrounding space.
    let first_pill_width = PILL_COUNT_FORMAT
        .replace(PH_LABEL, TAB_LABEL_SUMMARY)
        .replace(PH_COUNT, "0")
        .chars()
        .count() as u16
        + 2;
    let first_pill_x = 2;
    let second_pill_x = first_pill_x + first_pill_width + 1;
    assert_eq!(
        click::hit(first_pill_x, 1),
        Some(Click::Module(click_kind::SUB_TAB, 0, 0))
    );
    assert_eq!(
        click::hit(second_pill_x, 1),
        Some(Click::Module(click_kind::SUB_TAB, 1, 0))
    );

    m.sub_tab = GitHubTab::Issues;
    let text = render_text(&mut m);
    assert!(text.contains(&FILTER_LABEL_FORMAT.replace(PH_FILTER, FILTER_ISSUES_ASSIGNED)));

    m.sub_tab = GitHubTab::Actions;
    let text = render_text(&mut m);
    assert!(text.contains(RUNS_SCOPE_LABEL));
}

#[test]
fn test_header_spinner_only_while_pending() {
    let mut m = ready_module();
    m.pending = 1;
    m.spinner_frame = 0;
    let lines = render_lines(&mut m);
    assert!(lines[0].contains(SPINNER_FRAMES[0]));

    m.spinner_frame = 3;
    let lines = render_lines(&mut m);
    assert!(lines[0].contains(SPINNER_FRAMES[3]));

    m.pending = 0;
    let lines = render_lines(&mut m);
    assert!(!lines[0].contains(SPINNER_FRAMES[3]));
}

#[test]
fn test_bootstrapping_state() {
    let mut m = GitHubModule::new();
    let text = render_text(&mut m);
    assert!(text.contains(HEADER_TITLE_PLAIN));
    assert!(text.contains(MSG_BOOTSTRAPPING.trim()));
}

#[test]
fn test_fatal_states() {
    let mut m = GitHubModule::new();
    m.fatal = Some(GhError::MissingCli);
    let text = render_text(&mut m);
    assert!(text.contains(ERR_GH_MISSING.lines().next().unwrap()));
    assert!(text.contains(MSG_RETRY_HINT));
    assert!(
        text.contains(&FILTER_LABEL_FORMAT.replace(PH_FILTER, "Pulls"))
            || text.contains(MSG_RETRY_HINT)
    );

    m.repo = Some(sample_repo());
    m.fatal = Some(GhError::NotAuthenticated("token expired".to_string()));
    let text = render_text(&mut m);
    assert!(text.contains(ERR_GH_AUTH_HINT.lines().next().unwrap()));
    assert!(text.contains("token expired"));
    assert!(text.contains(MSG_RETRY_HINT));

    m.fatal = Some(GhError::Failed(ERROR_BOOM.to_string()));
    let text = render_text(&mut m);
    assert!(text.contains(ERROR_BOOM));
}

#[test]
fn test_list_empty_loading_and_error_states() {
    let mut m = ready_module();
    let text = render_text(&mut m);
    assert!(text.contains(LIST_EMPTY_PULLS.trim()));
    assert!(text.contains(MSG_SELECT_ITEM));

    m.list_loading = true;
    let text = render_text(&mut m);
    assert!(text.contains(LIST_LOADING.trim()));

    m.list_loading = false;
    m.list_error = Some(ERROR_BOOM.to_string());
    let text = render_text(&mut m);
    assert!(text.contains(&format!("{LIST_ERROR_PREFIX}{ERROR_BOOM}")));

    m.list_error = None;
    m.sub_tab = GitHubTab::Issues;
    let text = render_text(&mut m);
    assert!(text.contains(LIST_EMPTY_ISSUES.trim()));

    m.sub_tab = GitHubTab::Actions;
    let text = render_text(&mut m);
    assert!(text.contains(LIST_EMPTY_RUNS.trim()));
}

#[test]
fn test_list_rows_and_click_regions() {
    let mut m = ready_module();
    m.pulls = vec![
        sample_pr(1, PR_TITLE_LOGIN),
        sample_pr(2, PR_TITLE_TESTS),
        GhPr {
            number: 3,
            title: "WIP".to_string(),
            state: "MERGED".to_string(),
            ..Default::default()
        },
        GhPr {
            number: 4,
            title: "Draft".to_string(),
            state: "OPEN".to_string(),
            is_draft: true,
            ..Default::default()
        },
    ];
    m.pull_state.select(Some(1));

    let text = render_text(&mut m);
    assert!(text.contains(PANE_TITLE_LIST_PULLS));
    assert!(text.contains(&format!("{ICON_OPEN} {HASH_PREFIX}1 {PR_TITLE_LOGIN}")));
    assert!(text.contains(&format!("{ICON_OPEN} {HASH_PREFIX}2 {PR_TITLE_TESTS}")));
    assert!(text.contains(&format!("{ICON_MERGED} {HASH_PREFIX}3 WIP")));
    assert!(text.contains(&format!("{ICON_DRAFT} {HASH_PREFIX}4 Draft")));
    assert!(text.contains(LIST_ITEM_SELECTED_SYMBOL.trim()));

    // Body starts at y=3; list pane inner rows start at y=4.
    assert_eq!(click::hit(5, 4), Some(Click::Module(click_kind::ROW, 0, 0)));
    assert_eq!(click::hit(5, 5), Some(Click::Module(click_kind::ROW, 1, 0)));
    // Pane borders/background: list pane on the left, detail pane on the right.
    assert_eq!(
        click::hit(5, 3),
        Some(Click::Module(click_kind::PANE, click_kind::PANE_LIST, 0))
    );
    assert_eq!(
        click::hit(120, 10),
        Some(Click::Module(click_kind::PANE, click_kind::PANE_DETAIL, 0))
    );

    // Issue rows and run rows use the same layout.
    m.sub_tab = GitHubTab::Issues;
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];
    m.issue_state.select(Some(0));
    let text = render_text(&mut m);
    assert!(text.contains(PANE_TITLE_LIST_ISSUES));
    assert!(text.contains(&format!("{ICON_OPEN} {HASH_PREFIX}5 {ISSUE_TITLE_CRASH}")));

    m.sub_tab = GitHubTab::Actions;
    m.runs = vec![sample_run(77, RUN_TITLE_BUILD)];
    m.run_state.select(Some(0));
    let text = render_text(&mut m);
    assert!(text.contains(PANE_TITLE_LIST_RUNS));
    assert!(text.contains(&format!("{ICON_MERGED} {HASH_PREFIX}77 {RUN_TITLE_BUILD}")));
}

// ── Detail pane ────────────────────────────────────────────────────────────

#[test]
fn test_detail_pull_rendering() {
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));
    m.detail = Some(GitHubDetail::Pull(sample_pull_detail()));

    let text = render_text(&mut m);
    assert!(text.contains(&DETAIL_TITLE_PULL.replace(PH_NUMBER, "1")));
    assert!(text.contains(&format!("# 1 {PR_TITLE_LOGIN}")));
    assert!(text.contains(&format!("{ICON_OPEN} {STATE_LABEL_OPEN}")));
    assert!(text.contains(&DETAIL_AUTHOR_FORMAT.replace(PH_AUTHOR, ACTOR_ALICE)));
    assert!(
        text.contains(
            &DETAIL_BRANCH_FORMAT
                .replace(PH_HEAD, BRANCH_FEATURE)
                .replace(PH_BASE, BRANCH_MAIN)
        )
    );
    assert!(
        text.contains(
            &DETAIL_REVIEW_FORMAT
                .replace(PH_REVIEW, "APPROVED")
                .replace(PH_MERGEABLE, "MERGEABLE")
                .replace(PH_MERGE_STATE, "CLEAN")
        )
    );
    assert!(
        text.contains(
            &DETAIL_CHANGES_FORMAT
                .replace(PH_ADDITIONS, "10")
                .replace(PH_DELETIONS, "2")
                .replace(PH_FILES, "3")
        )
    );
    assert!(text.contains(&DETAIL_LABELS_FORMAT.replace(PH_LABELS, "bug")));
    assert!(text.contains(&DETAIL_ASSIGNEES_FORMAT.replace(PH_ASSIGNEES, ACTOR_ALICE)));
    assert!(text.contains(&DETAIL_URL_FORMAT.replace(PH_URL, REPO_URL)));
    assert!(
        text.contains(
            &DETAIL_CHECKS_SUMMARY_FORMAT
                .replace(PH_PASSED, "1")
                .replace(PH_FAILED, "1")
                .replace(PH_PENDING, "1")
                .replace(PH_SKIPPED, "0")
        )
    );
    assert!(text.contains("ci/build"));
    assert!(text.contains("ci/lint"));
    assert!(text.contains("ci/e2e"));
    assert!(text.contains("IN_PROGRESS"));
    assert!(text.contains(DETAIL_SECTION_BODY));
    assert!(text.contains("Fixes the login flow"));
    assert!(text.contains(&DETAIL_SECTION_COMMENTS.replace(PH_COUNT, "1")));
    assert!(
        text.contains(
            &DETAIL_COMMENT_HEADER_FORMAT
                .replace(PH_AUTHOR, ACTOR_BOB)
                .replace(PH_CREATED, "2026-01-03")
        )
    );
    assert!(text.contains(COMMENT_BODY));
}

#[test]
fn test_detail_issue_rendering() {
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];
    m.issue_state.select(Some(0));
    m.detail = Some(GitHubDetail::Issue(sample_issue_detail()));

    let text = render_text(&mut m);
    assert!(text.contains(&DETAIL_TITLE_ISSUE.replace(PH_NUMBER, "5")));
    assert!(text.contains(&format!("# 5 {ISSUE_TITLE_CRASH}")));
    assert!(text.contains(&format!("{ICON_OPEN} {STATE_LABEL_OPEN}")));
    assert!(text.contains(&DETAIL_AUTHOR_FORMAT.replace(PH_AUTHOR, ACTOR_ALICE)));
    assert!(text.contains(&DETAIL_ASSIGNEES_FORMAT.replace(PH_ASSIGNEES, ACTOR_ALICE)));
    assert!(text.contains(&DETAIL_LABELS_FORMAT.replace(PH_LABELS, "bug")));
    assert!(text.contains(DETAIL_SECTION_BODY));
    assert!(text.contains("Crashes on startup"));
    assert!(text.contains(&DETAIL_SECTION_COMMENTS.replace(PH_COUNT, "1")));
    assert!(text.contains(COMMENT_BODY));
}

#[test]
fn test_detail_run_rendering() {
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Actions;
    m.runs = vec![sample_run(77, RUN_TITLE_BUILD)];
    m.run_state.select(Some(0));
    m.detail = Some(GitHubDetail::Run(sample_run_detail()));

    let text = render_text(&mut m);
    assert!(text.contains(&DETAIL_TITLE_RUN.replace(PH_ID, "77")));
    assert!(text.contains(&format!("#77 {RUN_TITLE_BUILD}")));
    assert!(text.contains(&format!("{ICON_MERGED} {STATE_LABEL_SUCCESS}")));
    assert!(text.contains(&DETAIL_WORKFLOW_FORMAT.replace(PH_WORKFLOW, "CI")));
    assert!(
        text.contains(
            &DETAIL_RUN_META_FORMAT
                .replace(PH_BRANCH, BRANCH_MAIN)
                .replace(PH_EVENT, "push")
                .replace(PH_SHA, "abcdef1")
        )
    );
    assert!(text.contains(&DETAIL_SECTION_JOBS.replace(PH_COUNT, "1")));
    assert!(text.contains("build"));
    assert!(text.contains("checkout"));
    assert!(text.contains(DETAIL_HINT_LOGS));
}

#[test]
fn test_detail_status_states() {
    let mut m = ready_module();
    let text = render_text(&mut m);
    assert!(text.contains(MSG_SELECT_ITEM));
    assert!(text.contains(PANE_TITLE_DETAIL));

    m.detail_loading = true;
    let text = render_text(&mut m);
    assert!(text.contains(MSG_DETAIL_LOADING.trim()));

    m.detail_loading = false;
    m.detail_error = Some(ERROR_BOOM.to_string());
    let text = render_text(&mut m);
    assert!(text.contains(ERROR_BOOM));
}

#[test]
fn test_detail_checks_limit_shows_more_line() {
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));
    let mut detail = sample_pull_detail();
    detail.checks = (0..(DETAIL_MAX_CHECK_LINES + 3))
        .map(|i| GhCheck {
            name: format!("job-{i}"),
            state: CheckState::Success,
            raw: "SUCCESS".to_string(),
        })
        .collect();
    m.detail = Some(GitHubDetail::Pull(detail));

    let text = render_text(&mut m);
    assert_eq!(text.matches("job-").count(), DETAIL_MAX_CHECK_LINES);
    assert!(text.contains(&DETAIL_CHECK_MORE_FORMAT.replace(PH_COUNT, "3")));
}

#[test]
fn test_detail_body_truncated_and_old_comments_hidden() {
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));
    let mut detail = sample_pull_detail();
    detail.body = (0..(DETAIL_MAX_BODY_LINES + 10))
        .map(|i| format!("body line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    detail.comments = (0..(DETAIL_MAX_COMMENTS + 2))
        .map(|i| GhComment {
            author: format!("user{i}"),
            body: format!("comment {i}"),
            created_at: "2026-01-03".to_string(),
        })
        .collect();
    m.detail = Some(GitHubDetail::Pull(detail));

    // First render measures the content so max scroll can be clamped.
    let _ = render_lines(&mut m);
    assert!(m.detail_max_scroll > 0);

    m.detail_scroll = u16::MAX;
    let text = render_text(&mut m);
    assert_eq!(m.detail_scroll, m.detail_max_scroll);
    assert!(text.contains(DETAIL_TRUNCATED_SUFFIX));
    assert!(text.contains(&DETAIL_COMMENTS_MORE_FORMAT.replace(PH_COUNT, "2")));
    assert!(text.contains("comment 4"));
    assert!(text.contains("comment 2"));
    assert!(!text.contains("comment 1"));
    assert!(!text.contains("@user0"));
}

// ── Modals ─────────────────────────────────────────────────────────────────

#[test]
fn test_confirm_modal_rendering_and_overlay() {
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));
    m.confirm = Some(GitHubConfirm::MergePr {
        number: 1,
        title: PR_TITLE_LOGIN.to_string(),
    });

    let text = render_text(&mut m);
    assert!(text.contains(CONFIRM_TITLE_MERGE));
    assert!(
        text.contains(
            &CONFIRM_MSG_MERGE
                .replace(PH_NUMBER, "1")
                .replace(PH_TITLE, PR_TITLE_LOGIN)
        )
    );
    assert!(text.contains(CONFIRM_HINT_MERGE));
    // The modal overlay swallows clicks everywhere, including the list rows.
    assert_eq!(click::hit(5, 4), Some(Click::ModalOverlay));
    assert_eq!(click::hit(150, 45), Some(Click::ModalOverlay));

    m.confirm = Some(GitHubConfirm::ClosePr {
        number: 1,
        title: PR_TITLE_LOGIN.to_string(),
    });
    let text = render_text(&mut m);
    assert!(text.contains(CONFIRM_TITLE_CLOSE_PR));
    assert!(
        text.contains(
            &CONFIRM_MSG_CLOSE_PR
                .replace(PH_NUMBER, "1")
                .replace(PH_TITLE, PR_TITLE_LOGIN)
        )
    );
    assert!(text.contains(CONFIRM_HINT_YES_NO));

    m.confirm = Some(GitHubConfirm::CloseIssue {
        number: 5,
        title: ISSUE_TITLE_CRASH.to_string(),
    });
    let text = render_text(&mut m);
    assert!(text.contains(CONFIRM_TITLE_CLOSE_ISSUE));
    assert!(
        text.contains(
            &CONFIRM_MSG_CLOSE_ISSUE
                .replace(PH_NUMBER, "5")
                .replace(PH_TITLE, ISSUE_TITLE_CRASH)
        )
    );

    m.confirm = Some(GitHubConfirm::RerunRun {
        run_id: 77,
        title: RUN_TITLE_BUILD.to_string(),
    });
    let text = render_text(&mut m);
    assert!(text.contains(CONFIRM_TITLE_RERUN));
    assert!(
        text.contains(
            &CONFIRM_MSG_RERUN
                .replace(PH_ID, "77")
                .replace(PH_TITLE, RUN_TITLE_BUILD)
        )
    );
}

#[test]
fn test_error_modal_rendering() {
    let mut m = ready_module();
    m.error_modal = Some(GitHubErrorModal::new(ERROR_BOOM.to_string()));
    let text = render_text(&mut m);
    assert!(text.contains(ERROR_MODAL_TITLE));
    assert!(text.contains(ERROR_BOOM));
    assert!(text.contains(ERROR_MODAL_HINT));
    assert_eq!(click::hit(5, 5), Some(Click::ModalOverlay));
}

#[test]
fn test_comment_input_modal_rendering() {
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;
    m.input = Some(GitHubInput::comment(3));

    let text = render_text(&mut m);
    assert!(text.contains(&TITLE_COMMENT_ISSUE.replace(PH_NUMBER, "3")));
    assert!(text.contains(COMMENT_PLACEHOLDER));
    assert!(text.contains(COMMENT_HINT));
    assert_eq!(click::hit(10, 10), Some(Click::ModalOverlay));
}

#[test]
fn test_new_issue_input_modal_rendering() {
    let mut m = ready_module();
    m.input = Some(GitHubInput::new_issue());

    let text = render_text(&mut m);
    assert!(text.contains(TITLE_NEW_ISSUE));
    assert!(text.contains(NEW_ISSUE_TITLE_LABEL));
    assert!(text.contains(NEW_ISSUE_TITLE_PLACEHOLDER));
    assert!(text.contains(INPUT_CURSOR));
    assert!(text.contains(NEW_ISSUE_BODY_LABEL));
    assert!(text.contains(NEW_ISSUE_BODY_PLACEHOLDER));
    assert!(text.contains(NEW_ISSUE_HINT));

    // Filled title with the body focused: title shown, no title cursor.
    m.input = Some(GitHubInput::NewIssue {
        title: "Fix the bug".to_string(),
        body: tui_textarea::TextArea::default(),
        focus: NewIssueField::Body,
    });
    let text = render_text(&mut m);
    assert!(text.contains("Fix the bug"));
    assert!(!text.contains(INPUT_CURSOR));
    assert!(!text.contains(NEW_ISSUE_TITLE_PLACEHOLDER));
}

#[test]
fn test_log_viewer_modal_states_and_scrolling() {
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Actions;

    // Loading state.
    m.log_viewer = Some(GitHubLogViewer::new(9, 1));
    let text = render_text(&mut m);
    assert!(text.contains(LOG_VIEWER_TITLE.replace(PH_ID, "9").trim_end()));
    assert!(text.contains(LOG_VIEWER_LOADING));
    assert!(text.contains(LOG_VIEWER_HINT));
    assert_eq!(click::hit(10, 10), Some(Click::ModalOverlay));

    // Error state.
    let mut viewer = GitHubLogViewer::new(9, 2);
    viewer.loading = false;
    viewer.error = Some(ERROR_BOOM.to_string());
    m.log_viewer = Some(viewer);
    let text = render_text(&mut m);
    assert!(text.contains(ERROR_BOOM));

    // Empty logs state.
    let mut viewer = GitHubLogViewer::new(9, 3);
    viewer.loading = false;
    viewer.text = "\n  \n".to_string();
    m.log_viewer = Some(viewer);
    let text = render_text(&mut m);
    assert!(text.contains(LOG_VIEWER_EMPTY));

    // Sanitised content with scrolling clamped to the bottom.
    let many = (0..LOG_LINE_COUNT)
        .map(|i| format!("log line {i:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut viewer = GitHubLogViewer::new(9, 4);
    viewer.loading = false;
    viewer.text = format!("hang\tcol\n{many}");
    m.log_viewer = Some(viewer);

    let text = render_text(&mut m);
    assert!(text.contains("hang    col"));
    assert!(text.contains("log line 00"));
    let max_scroll = m.log_viewer.as_ref().unwrap().max_scroll;
    assert!(max_scroll > 0);
    assert_eq!(m.log_viewer.as_ref().unwrap().scroll, 0);

    m.log_viewer.as_mut().unwrap().scroll = u16::MAX;
    let text = render_text(&mut m);
    let viewer = m.log_viewer.as_ref().unwrap();
    assert_eq!(viewer.scroll, max_scroll);
    assert_eq!(viewer.max_scroll, max_scroll);
    assert!(text.contains(&format!("log line {:02}", LOG_LINE_COUNT - 1)));
    assert!(!text.contains("log line 00"));
}

// ── Contributions view ─────────────────────────────────────────────────────

#[test]
fn test_contributions_view_rendering_and_clicks() {
    let mut m = contrib_module();
    let lines = render_lines(&mut m);
    let text = lines.join("\n");

    assert!(
        lines[1].contains(
            &PILL_COUNT_FORMAT
                .replace(PH_LABEL, TAB_LABEL_SUMMARY)
                .replace(PH_COUNT, "6")
        )
    );
    assert!(lines[1].contains(CONTRIB_SCOPE_LABEL));
    assert!(lines[4].contains("6 contributions in 2026"));
    assert!(lines[5].contains("Jan"));
    assert!(lines[7].contains("Mon"));
    assert!(lines[9].contains("Wed"));
    assert!(lines[11].contains("Fri"));
    assert!(lines[12].contains(CONTRIB_CELL));
    assert!(lines[13].contains(CONTRIB_LEGEND_LESS));
    assert!(lines[13].contains(CONTRIB_LEGEND_MORE));
    assert!(lines[14].contains("3 contributions on Jan 1, 2026"));
    assert!(lines[15].contains(CONTRIB_SELECT_HINT));
    assert!(text.contains(PANE_TITLE_YEARS));
    for year in ["2026", "2025", "2024", "2023", "2022", "2021"] {
        assert!(text.contains(year), "missing year {year}");
    }

    // Header sub-tab pill for Summary is clickable.
    let mut x = 2u16;
    for tab in GitHubTab::ALL {
        let label = PILL_COUNT_FORMAT
            .replace(PH_LABEL, tab.label())
            .replace(PH_COUNT, "0");
        let width = label.chars().count() as u16 + 2;
        if tab == GitHubTab::Summary {
            assert_eq!(
                click::hit(x + 1, 1),
                Some(Click::Module(click_kind::SUB_TAB, tab.index(), 0))
            );
        }
        x += width + 1;
    }

    // Year rows register click regions in the right-hand pane.
    assert_eq!(
        click::hit(150, 4),
        Some(Click::Module(click_kind::CONTRIB_YEAR, 0, 0))
    );
    assert_eq!(
        click::hit(150, 5),
        Some(Click::Module(click_kind::CONTRIB_YEAR, 1, 0))
    );
    assert_eq!(
        click::hit(150, 9),
        Some(Click::Module(click_kind::CONTRIB_YEAR, 5, 0))
    );

    // Wide layout (cell width 2): grid starts at x=5, y=6.
    assert_eq!(
        click::hit(7, 7),
        Some(Click::Module(click_kind::CONTRIB_CELL, 1, 1))
    );
    assert_eq!(
        click::hit(8, 7),
        Some(Click::Module(click_kind::CONTRIB_CELL, 1, 1))
    );
    assert_eq!(click::hit(5, 7), None);
    assert_eq!(
        click::hit(5, 10),
        Some(Click::Module(click_kind::CONTRIB_CELL, 0, 4))
    );
    assert_eq!(
        click::hit(10, 12),
        Some(Click::Module(click_kind::CONTRIB_CELL, 2, 6))
    );
    assert_eq!(click::hit(11, 12), None);
}

#[test]
fn test_contributions_selected_cell_uses_highlight_color() {
    let mut m = contrib_module();
    m.contrib_selected = Some("2026-01-01".to_string());
    click::clear();
    let mut terminal = Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).unwrap();
    terminal
        .draw(|frame| render_github(&mut m, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    // Week 0, weekday 4 (2026-01-01) sits at x=5, y=10 in the wide layout.
    let selected = &buffer[(5, 10)];
    assert_eq!(selected.symbol(), CONTRIB_CELL);
    assert_eq!(selected.fg, theme::yellow());
    assert!(selected.modifier.contains(Modifier::BOLD));
    assert!(!selected.modifier.contains(Modifier::REVERSED));

    // A non-selected cell keeps its green level colour.
    let other = &buffer[(7, 7)];
    assert_eq!(other.symbol(), CONTRIB_CELL);
    assert_ne!(other.fg, theme::yellow());
    assert!(!other.modifier.contains(Modifier::REVERSED));
}

#[test]
fn test_contributions_selected_day_text() {
    let mut m = contrib_module();
    m.contrib_selected = Some("2026-01-02".to_string());
    let text = render_text(&mut m);
    assert!(text.contains("No contributions on Jan 2, 2026"));

    m.contrib_selected = Some("2026-01-05".to_string());
    let text = render_text(&mut m);
    assert!(text.contains("1 contribution on Jan 5, 2026"));

    m.contrib_selected = Some("2026-01-03".to_string());
    let text = render_text(&mut m);
    assert!(text.contains("2 contributions on Jan 3, 2026"));

    m.contrib_selected = Some("2026-99-99".to_string());
    let text = render_text(&mut m);
    assert!(!text.contains("contributions on"));
}

#[test]
fn test_contributions_loading_error_and_empty_states() {
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Summary;
    let text = render_text(&mut m);
    assert!(text.contains(CONTRIB_EMPTY.trim()));

    m.contrib_loading = true;
    m.spinner_frame = 2;
    let text = render_text(&mut m);
    assert!(text.contains(CONTRIB_LOADING.trim()));
    assert!(text.contains(SPINNER_FRAMES[2]));

    m.contrib_loading = false;
    m.contrib_error = Some(ERROR_BOOM.to_string());
    let text = render_text(&mut m);
    assert!(text.contains(&format!("{LIST_ERROR_PREFIX}{ERROR_BOOM}")));
}

#[test]
fn test_repo_overview_panel_rendering() {
    let mut m = contrib_module();
    m.overview = Some(sample_overview());
    let text = render_text(&mut m);
    assert!(text.contains(PANE_TITLE_REPO_OVERVIEW));
    assert!(text.contains("PRs 3 open"));
    assert!(text.contains("Issues 1 open"));
    assert!(text.contains("Actions 7d: 67% (2/3)"));
    assert!(text.contains("Last merged: #12 Fix login · 2026-12-30"));

    // No completed runs and no merge produce fallbacks instead of NaN/empty ids.
    m.overview = Some(GhRepoOverview {
        open_pulls: 0,
        open_issues: 0,
        last_merge: None,
        actions_total: 0,
        actions_success: 0,
    });
    let text = render_text(&mut m);
    assert!(text.contains("PRs 0 open"));
    assert!(text.contains(OVERVIEW_ACTIONS_NONE));
    assert!(text.contains(OVERVIEW_LAST_MERGED_NONE));

    // Long merge titles are truncated so the rest of the strip stays visible.
    let long_title = "A very long pull request title that keeps going and going";
    m.overview = Some(GhRepoOverview {
        last_merge: Some(GhMergeInfo {
            number: 7,
            title: long_title.to_string(),
            merged_at: "2026-12-30T10:00:00Z".to_string(),
        }),
        ..GhRepoOverview::default()
    });
    let text = render_text(&mut m);
    assert!(text.contains(ELLIPSIS));
    assert!(!text.contains(long_title));

    // Loading and inline error states.
    m.overview = None;
    m.overview_loading = true;
    m.spinner_frame = 2;
    let text = render_text(&mut m);
    assert!(text.contains(OVERVIEW_LOADING.trim()));
    assert!(text.contains(SPINNER_FRAMES[2]));

    m.overview_loading = false;
    m.overview_error = Some(ERROR_BOOM.to_string());
    let text = render_text(&mut m);
    assert!(text.contains(&format!("{OVERVIEW_ERROR_PREFIX}{ERROR_BOOM}")));

    m.overview_error = None;
    let text = render_text(&mut m);
    assert!(text.contains(OVERVIEW_EMPTY.trim()));
}

#[test]
fn test_contributions_narrow_cell_layout() {
    let mut m = contrib_module();
    m.contributions = Some(wide_contributions());
    m.contrib_selected = Some("2026-01-05".to_string());
    let lines = render_lines_with(&mut m, 80, 30);
    let text = lines.join("\n");
    assert!(text.contains("42 contributions in 2026"));
    assert!(text.contains("1 contribution on Jan 5, 2026"));

    // 40 weeks at 80 columns falls back to single-column cells: grid x=5, y=6.
    assert_eq!(
        click::hit(7, 9),
        Some(Click::Module(click_kind::CONTRIB_CELL, 2, 3))
    );
    assert_eq!(
        click::hit(8, 9),
        Some(Click::Module(click_kind::CONTRIB_CELL, 3, 3))
    );
    assert_eq!(
        click::hit(5, 6),
        Some(Click::Module(click_kind::CONTRIB_CELL, 0, 0))
    );
}
