use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

use super::TAB_INDEX;
use super::client::*;
use super::constants::*;
use super::state::{
    GitHubConfirm, GitHubDetail, GitHubErrorModal, GitHubFocus, GitHubInput, GitHubLogViewer,
    GitHubModule, GitHubTab, NewIssueField, click_kind,
};
use crate::action::{Action, GitAction, GitHubAction};
use crate::modules::Module;
use crate::theme::VimMode;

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
const RUN_TITLE_DEPLOY: &str = "Deploy";
const COMMENT_BODY: &str = "Looks good";
const ERROR_BOOM: &str = "boom";

fn press(module: &mut GitHubModule, code: KeyCode, tx: &mpsc::UnboundedSender<Action>) {
    module.handle_key(KeyEvent::new(code, KeyModifiers::NONE), tx);
}

fn press_ctrl(module: &mut GitHubModule, c: char, tx: &mpsc::UnboundedSender<Action>) {
    module.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL), tx);
}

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

fn old_sample_contributions() -> GhContributionCalendar {
    let mut calendar = sample_contributions();
    for week in &mut calendar.weeks {
        for day in &mut week.days {
            day.date = day.date.replace("2026", "2020");
        }
    }
    calendar
}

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

fn new_issue_state(module: &GitHubModule) -> (String, String, NewIssueField) {
    match module.input.as_ref() {
        Some(GitHubInput::NewIssue { title, body, focus }) => {
            (title.clone(), body.lines().join("\n"), *focus)
        }
        _ => panic!("expected new issue input"),
    }
}

fn comment_state(module: &GitHubModule) -> (u64, String) {
    match module.input.as_ref() {
        Some(GitHubInput::CommentIssue { number, editor }) => (*number, editor.lines().join("\n")),
        _ => panic!("expected comment input"),
    }
}

// ── Navigation & state ─────────────────────────────────────────────────────

#[test]
fn test_tab_switch_and_cycle_keys() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();

    assert_eq!(m.sub_tab, GitHubTab::Summary);
    press(&mut m, KeyCode::Char('2'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Pulls);
    press(&mut m, KeyCode::Char('3'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Issues);
    press(&mut m, KeyCode::Char('4'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Actions);
    press(&mut m, KeyCode::Char('['), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Issues);
    press(&mut m, KeyCode::Char(']'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Actions);
    press(&mut m, KeyCode::Char(']'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Summary);
    press(&mut m, KeyCode::Char('1'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Summary);
    press(&mut m, KeyCode::Char('['), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Actions);
}

#[test]
fn test_tab_index_helpers() {
    assert_eq!(GitHubTab::ALL.len(), 4);
    for (index, tab) in GitHubTab::ALL.iter().enumerate() {
        assert_eq!(tab.index() as usize, index);
        assert_eq!(GitHubTab::from_index(index as u16), Some(*tab));
        assert_eq!(tab.next().prev(), *tab);
        assert_eq!(tab.prev().next(), *tab);
        assert_eq!(GitHubTab::from_session(tab.session_key()), Some(*tab));
    }
    assert_eq!(GitHubTab::from_index(99), None);
    assert_eq!(GitHubTab::from_session("nope"), None);
}

#[test]
fn test_filter_cycles_without_repo() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();
    m.sub_tab = GitHubTab::Pulls;

    assert_eq!(m.pull_filter, PullFilter::Open);
    press(&mut m, KeyCode::Char('f'), &tx);
    assert_eq!(m.pull_filter, PullFilter::ReviewRequested);
    press(&mut m, KeyCode::Char('f'), &tx);
    assert_eq!(m.pull_filter, PullFilter::All);
    press(&mut m, KeyCode::Char('f'), &tx);
    assert_eq!(m.pull_filter, PullFilter::Open);
    press(&mut m, KeyCode::Char('F'), &tx);
    assert_eq!(m.pull_filter, PullFilter::All);

    m.sub_tab = GitHubTab::Issues;
    press(&mut m, KeyCode::Char('f'), &tx);
    assert_eq!(m.issue_filter, IssueFilter::Created);
    press(&mut m, KeyCode::Char('f'), &tx);
    assert_eq!(m.issue_filter, IssueFilter::All);
    press(&mut m, KeyCode::Char('F'), &tx);
    assert_eq!(m.issue_filter, IssueFilter::Created);

    m.sub_tab = GitHubTab::Actions;
    press(&mut m, KeyCode::Char('f'), &tx);
    press(&mut m, KeyCode::Char('F'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Actions);
}

#[test]
fn test_session_restore_and_keys() {
    let mut m = GitHubModule::new();
    assert_eq!(m.session_tab_key(), SESSION_TAB_SUMMARY);
    assert_eq!(m.session_pull_filter_key(), SESSION_FILTER_PULLS_OPEN);
    assert_eq!(m.session_issue_filter_key(), SESSION_FILTER_ISSUES_ASSIGNED);

    m.restore_session(
        Some(SESSION_TAB_ACTIONS),
        Some(SESSION_FILTER_PULLS_ALL),
        Some(SESSION_FILTER_ISSUES_CREATED),
    );
    assert_eq!(m.sub_tab, GitHubTab::Actions);
    assert_eq!(m.pull_filter, PullFilter::All);
    assert_eq!(m.issue_filter, IssueFilter::Created);
    assert_eq!(m.session_tab_key(), SESSION_TAB_ACTIONS);
    assert_eq!(m.session_pull_filter_key(), SESSION_FILTER_PULLS_ALL);
    assert_eq!(m.session_issue_filter_key(), SESSION_FILTER_ISSUES_CREATED);

    // Invalid values keep the current selection.
    m.restore_session(Some("bogus"), Some("bogus"), Some("bogus"));
    assert_eq!(m.sub_tab, GitHubTab::Actions);
    assert_eq!(m.pull_filter, PullFilter::All);
    assert_eq!(m.issue_filter, IssueFilter::Created);

    for filter in [
        PullFilter::Open,
        PullFilter::ReviewRequested,
        PullFilter::All,
    ] {
        assert_eq!(PullFilter::from_session(filter.session_key()), Some(filter));
    }
    for filter in [
        IssueFilter::Assigned,
        IssueFilter::Created,
        IssueFilter::All,
    ] {
        assert_eq!(
            IssueFilter::from_session(filter.session_key()),
            Some(filter)
        );
    }
}

#[test]
fn test_toggle_focus_requires_items() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();

    press(&mut m, KeyCode::Tab, &tx);
    assert_eq!(m.focus, GitHubFocus::List);

    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));
    press(&mut m, KeyCode::Tab, &tx);
    assert_eq!(m.focus, GitHubFocus::Detail);
    press(&mut m, KeyCode::Esc, &tx);
    assert_eq!(m.focus, GitHubFocus::List);
    press(&mut m, KeyCode::Enter, &tx);
    assert_eq!(m.focus, GitHubFocus::Detail);
    press(&mut m, KeyCode::Enter, &tx);
    assert_eq!(m.focus, GitHubFocus::List);
}

#[test]
fn test_detail_scroll_keys() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.focus = GitHubFocus::Detail;
    m.detail_max_scroll = 5;
    m.detail_viewport_rows = 3;

    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.detail_scroll, 1);
    press(&mut m, KeyCode::Down, &tx);
    assert_eq!(m.detail_scroll, 2);
    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(m.detail_scroll, 1);
    press(&mut m, KeyCode::Up, &tx);
    assert_eq!(m.detail_scroll, 0);

    press(&mut m, KeyCode::Char('G'), &tx);
    assert_eq!(m.detail_scroll, 5);
    press(&mut m, KeyCode::Char('g'), &tx);
    press(&mut m, KeyCode::Char('g'), &tx);
    assert_eq!(m.detail_scroll, 0);

    press(&mut m, KeyCode::PageDown, &tx);
    assert_eq!(m.detail_scroll, 2);
    press(&mut m, KeyCode::PageDown, &tx);
    assert_eq!(m.detail_scroll, 4);
    press_ctrl(&mut m, 'd', &tx);
    assert_eq!(m.detail_scroll, 5);
    press_ctrl(&mut m, 'u', &tx);
    assert_eq!(m.detail_scroll, 3);
    press(&mut m, KeyCode::PageUp, &tx);
    assert_eq!(m.detail_scroll, 1);

    // A pending `g` is consumed by a non-`g` key, which is handled normally.
    press(&mut m, KeyCode::Char('g'), &tx);
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.detail_scroll, 2);

    // List focus keeps the detail scroll untouched.
    m.focus = GitHubFocus::List;
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.detail_scroll, 2);
}

#[tokio::test]
async fn test_selection_navigation() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.pulls = vec![
        sample_pr(1, PR_TITLE_LOGIN),
        sample_pr(2, PR_TITLE_TESTS),
        sample_pr(3, "Third"),
    ];

    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.selected_index(), Some(1));
    assert_eq!(m.selected_key(), Some(2));
    assert!(m.detail_loading);

    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.selected_index(), Some(2));
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.selected_index(), Some(2));

    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(m.selected_index(), Some(1));
    press(&mut m, KeyCode::Char('k'), &tx);
    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(m.selected_index(), Some(0));

    press(&mut m, KeyCode::Char('G'), &tx);
    assert_eq!(m.selected_index(), Some(2));
    press(&mut m, KeyCode::Char('g'), &tx);
    press(&mut m, KeyCode::Char('g'), &tx);
    assert_eq!(m.selected_index(), Some(0));

    // Empty list ignores movement keys.
    m.pulls.clear();
    m.pull_state.select(None);
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.selected_index(), None);
}

// ── Modals ─────────────────────────────────────────────────────────────────

#[test]
fn test_confirm_modals_open_and_cancel() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.pulls = vec![sample_pr(7, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));

    press(&mut m, KeyCode::Char('m'), &tx);
    assert_eq!(
        m.confirm,
        Some(GitHubConfirm::MergePr {
            number: 7,
            title: PR_TITLE_LOGIN.to_string(),
        })
    );
    assert!(m.is_capturing_input());
    assert_eq!(m.vim_mode(), VimMode::Command);

    // While the modal is open, normal-mode keys are swallowed.
    press(&mut m, KeyCode::Char('1'), &tx);
    press(&mut m, KeyCode::Char('x'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Pulls);
    assert!(matches!(m.confirm, Some(GitHubConfirm::MergePr { .. })));

    press(&mut m, KeyCode::Esc, &tx);
    assert_eq!(m.confirm, None);
    assert!(!m.is_capturing_input());

    press(&mut m, KeyCode::Char('m'), &tx);
    press(&mut m, KeyCode::Char('n'), &tx);
    assert_eq!(m.confirm, None);

    press(&mut m, KeyCode::Char('x'), &tx);
    assert_eq!(
        m.confirm,
        Some(GitHubConfirm::ClosePr {
            number: 7,
            title: PR_TITLE_LOGIN.to_string(),
        })
    );
    press(&mut m, KeyCode::Esc, &tx);
    assert_eq!(m.confirm, None);

    // Issues: close confirmation.
    m.sub_tab = GitHubTab::Issues;
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];
    m.issue_state.select(Some(0));
    m.focus = GitHubFocus::List;
    press(&mut m, KeyCode::Char('x'), &tx);
    assert_eq!(
        m.confirm,
        Some(GitHubConfirm::CloseIssue {
            number: 5,
            title: ISSUE_TITLE_CRASH.to_string(),
        })
    );
    press(&mut m, KeyCode::Char('n'), &tx);
    assert_eq!(m.confirm, None);

    // Actions: rerun confirmation; m/x do nothing there.
    m.sub_tab = GitHubTab::Actions;
    m.runs = vec![sample_run(77, RUN_TITLE_BUILD)];
    m.run_state.select(Some(0));
    m.focus = GitHubFocus::List;
    press(&mut m, KeyCode::Char('m'), &tx);
    press(&mut m, KeyCode::Char('x'), &tx);
    assert_eq!(m.confirm, None);
    press(&mut m, KeyCode::Char('R'), &tx);
    assert_eq!(
        m.confirm,
        Some(GitHubConfirm::RerunRun {
            run_id: 77,
            title: RUN_TITLE_BUILD.to_string(),
        })
    );
    press(&mut m, KeyCode::Esc, &tx);
    assert_eq!(m.confirm, None);
}

#[test]
fn test_new_issue_input_flow() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;

    press(&mut m, KeyCode::Char('n'), &tx);
    assert!(matches!(m.input, Some(GitHubInput::NewIssue { .. })));
    assert!(m.is_capturing_input());
    assert_eq!(m.vim_mode(), VimMode::Insert);
    assert_eq!(
        new_issue_state(&m),
        (String::new(), String::new(), NewIssueField::Title)
    );

    // Submitting with an empty title notifies and keeps the modal open.
    press_ctrl(&mut m, 's', &tx);
    assert!(m.input.is_some());
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, MSG_TITLE_REQUIRED);
            assert!(is_error);
        }
        other => panic!("expected notify, got {other:?}"),
    }

    for ch in "Fix bug".chars() {
        press(&mut m, KeyCode::Char(ch), &tx);
    }
    assert_eq!(new_issue_state(&m).0, "Fix bug");
    press(&mut m, KeyCode::Backspace, &tx);
    assert_eq!(new_issue_state(&m).0, "Fix bu");

    // Tab switches the focus to the body; characters go to the body editor.
    press(&mut m, KeyCode::Tab, &tx);
    assert_eq!(new_issue_state(&m).2, NewIssueField::Body);
    press(&mut m, KeyCode::Char('d'), &tx);
    press(&mut m, KeyCode::Char('x'), &tx);
    assert_eq!(new_issue_state(&m).1, "dx");

    // Enter inside the body is inserted as a newline, not a submit.
    press(&mut m, KeyCode::Enter, &tx);
    press(&mut m, KeyCode::Char('y'), &tx);
    assert_eq!(new_issue_state(&m).1, "dx\ny");

    press(&mut m, KeyCode::Tab, &tx);
    assert_eq!(new_issue_state(&m).2, NewIssueField::Title);

    // Esc discards the draft.
    press(&mut m, KeyCode::Esc, &tx);
    assert!(m.input.is_none());
    assert!(!m.is_capturing_input());
    assert_eq!(m.vim_mode(), VimMode::Normal);
}

#[test]
fn test_new_issue_requires_repo() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();
    m.sub_tab = GitHubTab::Issues;
    press(&mut m, KeyCode::Char('n'), &tx);
    assert!(m.input.is_none());
}

#[test]
fn test_comment_input_flow() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];
    m.issue_state.select(Some(0));

    press(&mut m, KeyCode::Char('c'), &tx);
    assert_eq!(comment_state(&m), (5, String::new()));

    press_ctrl(&mut m, 's', &tx);
    assert!(m.input.is_some());
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, MSG_COMMENT_REQUIRED);
            assert!(is_error);
        }
        other => panic!("expected notify, got {other:?}"),
    }

    for ch in "lgtm".chars() {
        press(&mut m, KeyCode::Char(ch), &tx);
    }
    assert_eq!(comment_state(&m), (5, "lgtm".to_string()));

    press(&mut m, KeyCode::Esc, &tx);
    assert!(m.input.is_none());

    // Without a selected issue, `c` does nothing.
    m.issues.clear();
    m.issue_state.select(None);
    press(&mut m, KeyCode::Char('c'), &tx);
    assert!(m.input.is_none());
}

#[test]
fn test_ctrl_e_opens_external_editor_and_applies_comment_body() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];
    m.issue_state.select(Some(0));

    press(&mut m, KeyCode::Char('c'), &tx);
    for ch in "draft".chars() {
        press(&mut m, KeyCode::Char(ch), &tx);
    }
    assert_eq!(comment_state(&m), (5, "draft".to_string()));

    press_ctrl(&mut m, KEY_OPEN_EDITOR, &tx);
    match rx.try_recv() {
        Ok(Action::OpenCode { file, .. }) => assert!(file.ends_with(EDIT_FILE_COMMENT_BODY)),
        other => panic!("expected OpenCode, got {other:?}"),
    }
    let path = m.external_edit.as_ref().unwrap().edit.path().to_path_buf();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "draft\n");

    std::fs::write(&path, "edited\nbody\n").unwrap();
    m.update(&Action::Tick, &tx);
    assert_eq!(comment_state(&m), (5, "edited\nbody".to_string()));
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, MSG_COMMENT_UPDATED);
            assert!(!is_error);
        }
        other => panic!("expected notify, got {other:?}"),
    }

    // Closing the modal drops the session so later editor writes are ignored.
    press(&mut m, KeyCode::Esc, &tx);
    assert!(m.input.is_none());
    assert!(m.external_edit.is_none());
}

#[test]
fn test_error_modal_keys() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.error_modal = Some(GitHubErrorModal::new(ERROR_BOOM.to_string()));
    assert!(m.is_capturing_input());
    assert_eq!(m.vim_mode(), VimMode::Command);

    // Normal keys are swallowed while the modal is open.
    press(&mut m, KeyCode::Char('2'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Pulls);
    assert!(m.error_modal.is_some());

    press(&mut m, KeyCode::Enter, &tx);
    assert!(m.error_modal.is_none());

    m.error_modal = Some(GitHubErrorModal::new(ERROR_BOOM.to_string()));
    press(&mut m, KeyCode::Char('q'), &tx);
    assert!(m.error_modal.is_none());

    m.error_modal = Some(GitHubErrorModal::new(ERROR_BOOM.to_string()));
    press(&mut m, KeyCode::Esc, &tx);
    assert!(m.error_modal.is_none());
    assert_eq!(m.vim_mode(), VimMode::Normal);
}

#[test]
fn test_log_viewer_scrolling_and_close() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Actions;

    let mut viewer = GitHubLogViewer::new(42, 1);
    viewer.loading = false;
    viewer.text = "line one\nline two".to_string();
    viewer.viewport_rows = 5;
    viewer.max_scroll = 20;
    m.log_viewer = Some(viewer);
    assert!(m.is_capturing_input());
    assert_eq!(m.vim_mode(), VimMode::Command);

    fn scroll(m: &GitHubModule) -> u16 {
        m.log_viewer.as_ref().map(|v| v.scroll).unwrap_or(0)
    }

    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(scroll(&m), 1);
    press(&mut m, KeyCode::Down, &tx);
    assert_eq!(scroll(&m), 2);
    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(scroll(&m), 1);
    press(&mut m, KeyCode::Up, &tx);
    assert_eq!(scroll(&m), 0);
    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(scroll(&m), 0);

    press_ctrl(&mut m, 'd', &tx);
    assert_eq!(scroll(&m), 4);
    press(&mut m, KeyCode::PageDown, &tx);
    assert_eq!(scroll(&m), 8);
    press_ctrl(&mut m, 'u', &tx);
    assert_eq!(scroll(&m), 4);
    press(&mut m, KeyCode::PageUp, &tx);
    assert_eq!(scroll(&m), 0);

    press(&mut m, KeyCode::Char('G'), &tx);
    assert_eq!(scroll(&m), 20);
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(scroll(&m), 20);
    press(&mut m, KeyCode::Char('g'), &tx);
    press(&mut m, KeyCode::Char('g'), &tx);
    assert_eq!(scroll(&m), 0);

    // A pending `g` is cancelled by any other key.
    press(&mut m, KeyCode::Char('g'), &tx);
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(scroll(&m), 1);

    press(&mut m, KeyCode::Esc, &tx);
    assert!(m.log_viewer.is_none());

    let mut viewer = GitHubLogViewer::new(42, 2);
    viewer.loading = false;
    m.log_viewer = Some(viewer);
    press(&mut m, KeyCode::Char('q'), &tx);
    assert!(m.log_viewer.is_none());
    assert_eq!(m.vim_mode(), VimMode::Normal);
}

// ── Action callbacks ───────────────────────────────────────────────────────

#[tokio::test]
async fn test_bootstrap_loaded_starts_list_load() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();
    m.sub_tab = GitHubTab::Pulls;
    m.started = true;
    m.bootstrap_seq = 3;
    m.pending = 1;

    m.update(
        &Action::GitHub(GitHubAction::BootstrapLoaded {
            seq: 2,
            result: Ok(sample_repo()),
        }),
        &tx,
    );
    assert!(m.repo.is_none());
    assert_eq!(m.pending, 0);

    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::BootstrapLoaded {
            seq: 3,
            result: Ok(sample_repo()),
        }),
        &tx,
    );
    assert_eq!(m.repo, Some(sample_repo()));
    assert!(m.started);
    assert!(m.fatal.is_none());
    // The bootstrap slot was released and the list load occupies one slot.
    assert_eq!(m.pending, 1);
    assert!(m.list_loading);
    assert_eq!(m.list_seq, 1);
}

#[tokio::test]
async fn test_bootstrap_failure_sets_fatal() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();
    m.started = true;
    m.fatal = None;
    m.pending = 1;
    m.bootstrap_seq = 0;

    m.update(
        &Action::GitHub(GitHubAction::BootstrapLoaded {
            seq: 0,
            result: Err(GhError::NotAuthenticated("nope".to_string())),
        }),
        &tx,
    );
    assert_eq!(m.fatal, Some(GhError::NotAuthenticated("nope".to_string())));
    assert!(m.repo.is_none());
    assert!(!m.started);
    assert_eq!(m.pending, 0);
    assert_eq!(m.status_context(), STATUS_GH_AUTH);
}

#[tokio::test]
async fn test_pulls_loaded_selection_and_errors() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.list_seq = 4;
    m.list_loading = true;
    m.pending = 1;

    // Stale response is ignored.
    m.update(
        &Action::GitHub(GitHubAction::PullsLoaded {
            seq: 3,
            result: Ok(vec![sample_pr(9, "Stale")]),
        }),
        &tx,
    );
    assert!(m.pulls.is_empty());
    assert!(m.list_loading);
    assert_eq!(m.pending, 0);

    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullsLoaded {
            seq: 4,
            result: Ok(vec![
                sample_pr(1, PR_TITLE_LOGIN),
                sample_pr(2, PR_TITLE_TESTS),
            ]),
        }),
        &tx,
    );
    assert_eq!(m.pulls.len(), 2);
    assert_eq!(m.selected_index(), Some(0));
    assert!(!m.list_loading);
    assert!(m.detail_loading);
    assert_eq!(m.pending, 1);

    // A reload keeps the selected item even when its index moves.
    m.list_seq = 5;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullsLoaded {
            seq: 5,
            result: Ok(vec![
                sample_pr(2, PR_TITLE_TESTS),
                sample_pr(1, PR_TITLE_LOGIN),
            ]),
        }),
        &tx,
    );
    assert_eq!(m.selected_key(), Some(1));
    assert_eq!(m.selected_index(), Some(1));

    // Empty result clears the selection and the detail pane.
    m.list_seq = 6;
    m.update(
        &Action::GitHub(GitHubAction::PullsLoaded {
            seq: 6,
            result: Ok(Vec::new()),
        }),
        &tx,
    );
    assert!(m.pulls.is_empty());
    assert_eq!(m.selected_index(), None);
    assert!(m.detail.is_none());
    assert!(!m.detail_loading);

    // Non-environment failure: inline list error, list cleared.
    m.list_seq = 7;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullsLoaded {
            seq: 7,
            result: Err(GhError::Failed(ERROR_BOOM.to_string())),
        }),
        &tx,
    );
    assert_eq!(m.list_error.as_deref(), Some(ERROR_BOOM));
    assert!(m.fatal.is_none());
    assert!(m.pulls.is_empty());
    assert_eq!(m.selected_index(), None);

    // Environment failure switches the whole module to fatal.
    m.list_seq = 8;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullsLoaded {
            seq: 8,
            result: Err(GhError::MissingCli),
        }),
        &tx,
    );
    assert_eq!(m.fatal, Some(GhError::MissingCli));
    assert!(m.list_error.is_none());
    assert!(!m.list_loading);
}

#[tokio::test]
async fn test_issues_and_runs_loaded() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;
    m.list_seq = 1;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::IssuesLoaded {
            seq: 1,
            result: Ok(vec![sample_issue(5, ISSUE_TITLE_CRASH)]),
        }),
        &tx,
    );
    assert_eq!(m.issues.len(), 1);
    assert_eq!(m.selected_key(), Some(5));
    assert!(m.detail_loading);

    m.sub_tab = GitHubTab::Actions;
    m.list_seq = 2;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RunsLoaded {
            seq: 2,
            result: Ok(vec![
                sample_run(77, RUN_TITLE_BUILD),
                sample_run(78, RUN_TITLE_DEPLOY),
            ]),
        }),
        &tx,
    );
    assert_eq!(m.runs.len(), 2);
    assert_eq!(m.selected_key(), Some(77));
    assert_eq!(m.status_context(), format!("{REPO_NAME} · runs 2"));
}

#[tokio::test]
async fn test_detail_loaded_guards() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN)];
    m.pull_state.select(Some(0));
    m.detail_seq = 3;
    m.detail_loading = true;
    m.pending = 1;

    // Stale sequence number is ignored.
    m.update(
        &Action::GitHub(GitHubAction::PullDetailLoaded {
            seq: 2,
            number: 1,
            result: Ok(sample_pull_detail()),
        }),
        &tx,
    );
    assert!(m.detail.is_none());
    assert!(m.detail_loading);
    assert_eq!(m.pending, 0);

    // Mismatched selected item is ignored.
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullDetailLoaded {
            seq: 3,
            number: 99,
            result: Ok(sample_pull_detail()),
        }),
        &tx,
    );
    assert!(m.detail.is_none());
    assert!(m.detail_loading);

    // Matching response is applied.
    m.detail_seq = 4;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullDetailLoaded {
            seq: 4,
            number: 1,
            result: Ok(sample_pull_detail()),
        }),
        &tx,
    );
    assert!(matches!(m.detail, Some(GitHubDetail::Pull(_))));
    assert!(!m.detail_loading);
    assert_eq!(m.pending, 0);
    assert!(m.detail_error.is_none());

    // Plain error is shown in the detail pane.
    m.detail_seq = 5;
    m.detail_loading = true;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullDetailLoaded {
            seq: 5,
            number: 1,
            result: Err(GhError::Failed("detail failed".to_string())),
        }),
        &tx,
    );
    assert!(m.detail.is_none());
    assert_eq!(m.detail_error.as_deref(), Some("detail failed"));
    assert!(!m.detail_loading);
    assert!(m.fatal.is_none());

    // Environment error jumps to fatal.
    m.detail_seq = 6;
    m.detail_loading = true;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::PullDetailLoaded {
            seq: 6,
            number: 1,
            result: Err(GhError::NotAuthenticated("expired".to_string())),
        }),
        &tx,
    );
    assert!(m.fatal.is_some());
    assert!(m.detail_error.is_none());

    // Issue detail applies on the Issues tab only.
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Issues;
    m.issues = vec![sample_issue(5, ISSUE_TITLE_CRASH)];
    m.issue_state.select(Some(0));
    m.detail_seq = 1;
    m.detail_loading = true;
    m.pending = 2;
    m.update(
        &Action::GitHub(GitHubAction::IssueDetailLoaded {
            seq: 1,
            number: 5,
            result: Ok(sample_issue_detail()),
        }),
        &tx,
    );
    assert!(matches!(m.detail, Some(GitHubDetail::Issue(_))));
    assert_eq!(m.pending, 1);
    assert!(!m.detail_loading);

    // Run detail is ignored while viewing another tab.
    m.sub_tab = GitHubTab::Pulls;
    m.detail_seq = 2;
    m.detail_loading = true;
    m.update(
        &Action::GitHub(GitHubAction::RunDetailLoaded {
            seq: 2,
            run_id: 77,
            result: Ok(sample_run_detail()),
        }),
        &tx,
    );
    assert!(matches!(m.detail, Some(GitHubDetail::Issue(_))));
    assert!(m.detail_loading);

    // Run detail applies on the Actions tab.
    m.sub_tab = GitHubTab::Actions;
    m.runs = vec![sample_run(77, RUN_TITLE_BUILD)];
    m.run_state.select(Some(0));
    m.detail_seq = 3;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RunDetailLoaded {
            seq: 3,
            run_id: 77,
            result: Ok(sample_run_detail()),
        }),
        &tx,
    );
    assert!(matches!(m.detail, Some(GitHubDetail::Run(_))));
    assert!(!m.detail_loading);
    assert_eq!(m.pending, 0);
}

#[tokio::test]
async fn test_logs_loaded_applies_and_guards() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.sub_tab = GitHubTab::Actions;

    // Stale sequence number is ignored.
    let viewer = GitHubLogViewer::new(42, 7);
    m.log_viewer = Some(viewer);
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RunLogsLoaded {
            seq: 6,
            run_id: 42,
            result: Ok("stale".to_string()),
        }),
        &tx,
    );
    let viewer = m.log_viewer.as_ref().unwrap();
    assert!(viewer.loading);
    assert!(viewer.text.is_empty());
    assert_eq!(m.pending, 0);

    // Matching response fills the viewer.
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RunLogsLoaded {
            seq: 7,
            run_id: 42,
            result: Ok("log line one\nlog line two".to_string()),
        }),
        &tx,
    );
    let viewer = m.log_viewer.as_ref().unwrap();
    assert!(!viewer.loading);
    assert_eq!(viewer.text, "log line one\nlog line two");
    assert!(viewer.error.is_none());
    assert_eq!(m.pending, 0);

    // Plain error is displayed inside the viewer.
    let viewer = GitHubLogViewer::new(42, 8);
    m.log_viewer = Some(viewer);
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RunLogsLoaded {
            seq: 8,
            run_id: 42,
            result: Err(GhError::Failed("log failed".to_string())),
        }),
        &tx,
    );
    let viewer = m.log_viewer.as_ref().unwrap();
    assert!(!viewer.loading);
    assert_eq!(viewer.error.as_deref(), Some("log failed"));
    assert!(m.fatal.is_none());

    // Environment error closes the viewer and enters fatal.
    let viewer = GitHubLogViewer::new(42, 9);
    m.log_viewer = Some(viewer);
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RunLogsLoaded {
            seq: 9,
            run_id: 42,
            result: Err(GhError::MissingCli),
        }),
        &tx,
    );
    assert!(m.log_viewer.is_none());
    assert_eq!(m.fatal, Some(GhError::MissingCli));
    assert_eq!(m.pending, 0);
}

#[tokio::test]
async fn test_operation_finished_success_and_failure() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();
    m.pending = 2;

    m.update(
        &Action::GitHub(GitHubAction::OperationFinished {
            result: Ok(MSG_CLOSED_PR.replace(PH_NUMBER, "5")),
            refresh: true,
            refresh_git: true,
        }),
        &tx,
    );
    assert_eq!(m.pending, 1);
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, "Closed PR #5");
            assert!(!is_error);
        }
        other => panic!("expected notify, got {other:?}"),
    }
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Git(GitAction::RefreshRequested))
    ));
    assert!(m.error_modal.is_none());
    assert!(m.fatal.is_none());

    // Plain error opens the error modal.
    m.update(
        &Action::GitHub(GitHubAction::OperationFinished {
            result: Err(GhError::Failed(ERROR_BOOM.to_string())),
            refresh: false,
            refresh_git: false,
        }),
        &tx,
    );
    assert_eq!(m.pending, 0);
    assert_eq!(
        m.error_modal,
        Some(GitHubErrorModal::new(ERROR_BOOM.to_string()))
    );

    // Environment error enters fatal instead of the modal.
    m.error_modal = None;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::OperationFinished {
            result: Err(GhError::NotAuthenticated("expired".to_string())),
            refresh: false,
            refresh_git: false,
        }),
        &tx,
    );
    assert_eq!(m.pending, 0);
    assert!(m.error_modal.is_none());
    assert_eq!(
        m.fatal,
        Some(GhError::NotAuthenticated("expired".to_string()))
    );

    // Nothing left in the queue.
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn test_operation_success_triggers_list_reload() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.list_seq = 10;

    m.update(
        &Action::GitHub(GitHubAction::OperationFinished {
            result: Ok(MSG_REOPENED_PR.replace(PH_NUMBER, "3")),
            refresh: true,
            refresh_git: false,
        }),
        &tx,
    );
    assert!(m.list_loading);
    assert_eq!(m.list_seq, 11);
    assert_eq!(m.pending, 1);
}

// ── Tick, activation, commands, clicks ─────────────────────────────────────

#[test]
fn test_tick_advances_spinner_only_with_pending() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();

    m.update(&Action::Tick, &tx);
    assert_eq!(m.spinner_frame, 0);

    m.pending = 1;
    m.update(&Action::Tick, &tx);
    assert_eq!(m.spinner_frame, 1);
    m.update(&Action::Tick, &tx);
    assert_eq!(m.spinner_frame, 2);
}

#[tokio::test]
async fn test_switch_tab_action_activates_once() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();

    m.update(&Action::SwitchTab(TAB_INDEX - 1), &tx);
    assert!(!m.started);
    assert_eq!(m.pending, 0);

    m.update(&Action::SwitchTab(TAB_INDEX), &tx);
    assert!(m.started);
    assert_eq!(m.pending, 1);
    assert!(m.loaded_cwd.is_some());
    let seq = m.bootstrap_seq;

    // Re-activating on the same repository does not restart the bootstrap.
    m.update(&Action::SwitchTab(TAB_INDEX), &tx);
    assert_eq!(m.pending, 1);
    assert_eq!(m.bootstrap_seq, seq);
}

#[tokio::test]
async fn test_handle_command_views_and_refresh() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitHubModule::new();

    assert!(!m.handle_command("nope", &tx));
    assert!(m.handle_command(VIEW_COMMAND_ISSUES, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Issues);
    assert!(m.handle_command(VIEW_COMMAND_ACTIONS, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Actions);
    assert!(m.handle_command(VIEW_COMMAND_RUNS, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Actions);
    assert!(m.handle_command(VIEW_COMMAND_PRS, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Pulls);
    assert!(m.handle_command(VIEW_COMMAND_PULLS, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Pulls);

    assert!(m.handle_command(VIEW_COMMAND_REFRESH, &tx));
    assert!(m.started);
    assert!(m.loaded_cwd.is_some());
    assert_eq!(m.pending, 1);
}

#[tokio::test]
async fn test_handle_click_kinds() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN), sample_pr(2, PR_TITLE_TESTS)];
    m.pull_state.select(Some(0));

    m.handle_click(click_kind::SUB_TAB, 2, 0, false, &tx);
    assert_eq!(m.sub_tab, GitHubTab::Issues);
    m.handle_click(click_kind::SUB_TAB, 99, 0, false, &tx);
    assert_eq!(m.sub_tab, GitHubTab::Issues);
    m.handle_click(click_kind::SUB_TAB, 0, 0, false, &tx);
    assert_eq!(m.sub_tab, GitHubTab::Summary);
    assert_eq!(m.focus, GitHubFocus::List);
    m.handle_click(click_kind::SUB_TAB, 1, 0, false, &tx);
    assert_eq!(m.sub_tab, GitHubTab::Pulls);

    m.handle_click(click_kind::PANE, click_kind::PANE_DETAIL, 0, false, &tx);
    assert_eq!(m.focus, GitHubFocus::Detail);
    m.handle_click(click_kind::PANE, click_kind::PANE_LIST, 0, false, &tx);
    assert_eq!(m.focus, GitHubFocus::List);

    // Clicking the current row keeps the selection; clicking another selects it.
    m.handle_click(click_kind::ROW, 0, 0, false, &tx);
    assert_eq!(m.selected_index(), Some(0));
    m.handle_click(click_kind::ROW, 1, 0, false, &tx);
    assert_eq!(m.selected_index(), Some(1));

    // Out-of-range rows and unknown kinds are ignored.
    m.handle_click(click_kind::ROW, 50, 0, false, &tx);
    assert_eq!(m.selected_index(), Some(1));
    m.handle_click(999, 0, 0, false, &tx);
    assert_eq!(m.selected_index(), Some(1));
}

// ── Status & metadata ──────────────────────────────────────────────────────

#[test]
fn test_status_focus_context_title_and_keybindings() {
    let mut m = GitHubModule::new();
    assert_eq!(m.title(), MODULE_TITLE);
    assert_eq!(m.status_context(), STATUS_LOADING);
    assert_eq!(
        m.focus_context(),
        Some(format!("summary · {}", m.contrib_year))
    );
    assert_eq!(m.keybindings(), KEYBINDINGS_SUMMARY);

    m.repo = Some(sample_repo());
    m.pulls = vec![sample_pr(1, PR_TITLE_LOGIN), sample_pr(2, PR_TITLE_TESTS)];
    m.sub_tab = GitHubTab::Pulls;
    assert_eq!(m.focus_context().as_deref(), Some("pulls · list"));
    assert_eq!(m.keybindings(), KEYBINDINGS_PULLS);
    assert_eq!(m.status_context(), "octo/demo · pulls 2");

    m.sub_tab = GitHubTab::Issues;
    m.focus = GitHubFocus::Detail;
    assert_eq!(m.status_context(), "octo/demo · issues 0");
    assert_eq!(m.focus_context().as_deref(), Some("issues · detail"));
    assert_eq!(m.keybindings(), KEYBINDINGS_ISSUES);

    m.sub_tab = GitHubTab::Actions;
    assert_eq!(m.status_context(), "octo/demo · runs 0");
    assert_eq!(m.focus_context().as_deref(), Some("runs · detail"));
    assert_eq!(m.keybindings(), KEYBINDINGS_ACTIONS);

    m.fatal = Some(GhError::MissingCli);
    assert_eq!(m.status_context(), STATUS_GH_MISSING);
    m.fatal = Some(GhError::NotAuthenticated("expired".to_string()));
    assert_eq!(m.status_context(), STATUS_GH_AUTH);
    m.fatal = Some(GhError::Failed(ERROR_BOOM.to_string()));
    assert_eq!(m.status_context(), STATUS_GH_ERROR);
}

#[test]
fn test_vim_mode_and_capture_flags() {
    let mut m = GitHubModule::new();
    assert_eq!(m.vim_mode(), VimMode::Normal);
    assert!(!m.is_capturing_input());

    m.confirm = Some(GitHubConfirm::ClosePr {
        number: 1,
        title: PR_TITLE_LOGIN.to_string(),
    });
    assert_eq!(m.vim_mode(), VimMode::Command);
    assert!(m.is_capturing_input());

    m.confirm = None;
    m.input = Some(GitHubInput::comment(1));
    assert_eq!(m.vim_mode(), VimMode::Insert);
    assert!(m.is_capturing_input());

    m.input = None;
    m.log_viewer = Some(GitHubLogViewer::new(1, 1));
    assert_eq!(m.vim_mode(), VimMode::Command);
    assert!(m.is_capturing_input());
}

// ── Contributions view ─────────────────────────────────────────────────────

#[test]
fn test_contribution_cursor_keys() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = contrib_module();

    press(&mut m, KeyCode::Char('l'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-02"));
    press(&mut m, KeyCode::Right, &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-03"));
    press(&mut m, KeyCode::Char('l'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-04"));

    press(&mut m, KeyCode::Char('h'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-03"));
    press(&mut m, KeyCode::Char('h'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-02"));
    press(&mut m, KeyCode::Char('j'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-09"));
    press(&mut m, KeyCode::Down, &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-16"));
    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-09"));

    press(&mut m, KeyCode::Char('G'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-17"));
    press(&mut m, KeyCode::Char('g'), &tx);
    press(&mut m, KeyCode::Char('g'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-01"));
    press(&mut m, KeyCode::Char('h'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-01"));
    press(&mut m, KeyCode::Char('k'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-01"));

    // Movement without data is a no-op.
    m.contributions = None;
    press(&mut m, KeyCode::Char('l'), &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-01"));
}

#[tokio::test]
async fn test_contribution_year_switching() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = contrib_module();

    press(&mut m, KeyCode::Char('y'), &tx);
    assert_eq!(m.contrib_year, 2025);
    assert!(m.contrib_loading);
    assert!(m.contributions.is_none());
    assert!(m.contrib_selected.is_none());
    assert_eq!(m.pending, 1);
    let seq = m.contrib_seq;

    // Stale results for another year or sequence are ignored.
    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq,
            year: 2026,
            result: Ok(sample_contributions()),
        }),
        &tx,
    );
    assert!(m.contributions.is_none());
    assert!(m.contrib_loading);
    assert_eq!(m.pending, 0);

    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq: seq.wrapping_sub(1),
            year: 2025,
            result: Ok(old_sample_contributions()),
        }),
        &tx,
    );
    assert!(m.contributions.is_none());
    assert!(m.contrib_loading);

    // Matching result installs the calendar and defaults the selection.
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq,
            year: 2025,
            result: Ok(old_sample_contributions()),
        }),
        &tx,
    );
    assert!(!m.contrib_loading);
    assert!(m.contributions.is_some());
    assert_eq!(m.contrib_selected.as_deref(), Some("2020-01-17"));
    assert_eq!(m.pending, 0);

    // Newer/older stepping clamps at the ends of the year list.
    m.contrib_years = vec![2026, 2025];
    m.contrib_year = 2026;
    press(&mut m, KeyCode::Char('Y'), &tx);
    assert_eq!(m.contrib_year, 2026);
    m.contrib_year = 2025;
    press(&mut m, KeyCode::Char('y'), &tx);
    assert_eq!(m.contrib_year, 2025);
    m.contrib_year = 2026;
    press(&mut m, KeyCode::Char('y'), &tx);
    assert_eq!(m.contrib_year, 2025);
    let latest_seq = m.contrib_seq;
    press(&mut m, KeyCode::Char('Y'), &tx);
    assert_eq!(m.contrib_year, 2026);
    assert!(m.contrib_seq > latest_seq);

    // Refresh forces a reload even when the current year is loaded.
    m.pending = 0;
    m.contrib_loading = false;
    m.contributions = Some(sample_contributions());
    m.contrib_error = None;
    press(&mut m, KeyCode::Char('r'), &tx);
    assert!(m.contrib_loading);
    assert!(m.contributions.is_none());
    assert!(m.overview_loading);
    assert_eq!(m.pending, 2);
}

#[tokio::test]
async fn test_contribution_callbacks_and_errors() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = contrib_module();
    m.contributions = None;
    m.contrib_selected = Some("2026-01-05".to_string());
    m.contrib_loading = true;
    m.contrib_seq = 3;
    m.pending = 1;

    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq: 3,
            year: 2026,
            result: Ok(sample_contributions()),
        }),
        &tx,
    );
    assert!(m.contributions.is_some());
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-05"));
    assert!(!m.contrib_loading);

    // Non-environment failure is shown inline and clears the calendar.
    m.contrib_seq = 4;
    m.contrib_loading = true;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq: 4,
            year: 2026,
            result: Err(GhError::Failed(ERROR_BOOM.to_string())),
        }),
        &tx,
    );
    assert_eq!(m.contrib_error.as_deref(), Some(ERROR_BOOM));
    assert!(m.contributions.is_none());
    assert!(m.contrib_selected.is_none());
    assert!(m.fatal.is_none());

    // Environment failures switch the whole module into the fatal state.
    m.contrib_seq = 5;
    m.contrib_loading = true;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq: 5,
            year: 2026,
            result: Err(GhError::MissingCli),
        }),
        &tx,
    );
    assert_eq!(m.fatal, Some(GhError::MissingCli));
    assert!(!m.contrib_loading);
    assert!(m.contributions.is_none());
}

#[tokio::test]
async fn test_contribution_click_commands_and_metadata() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = contrib_module();

    m.handle_click(click_kind::CONTRIB_CELL, 1, 1, false, &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-05"));
    m.handle_click(click_kind::CONTRIB_CELL, 99, 1, false, &tx);
    m.handle_click(click_kind::CONTRIB_CELL, 1, 9, false, &tx);
    assert_eq!(m.contrib_selected.as_deref(), Some("2026-01-05"));

    assert_eq!(m.status_context(), format!("{REPO_NAME} · summary 6"));
    assert_eq!(m.focus_context().as_deref(), Some("summary · 2026"));
    assert_eq!(m.keybindings(), KEYBINDINGS_SUMMARY);
    assert!(m.handle_command(VIEW_COMMAND_SUMMARY, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Summary);

    m.handle_click(click_kind::CONTRIB_YEAR, 1, 0, false, &tx);
    assert_eq!(m.contrib_year, 2025);
    assert!(m.contrib_loading);
    m.contrib_year = 2026;
    m.contrib_selected = Some("2026-01-01".to_string());
    m.handle_click(click_kind::CONTRIB_YEAR, 99, 0, false, &tx);
    assert_eq!(m.contrib_year, 2026);

    assert!(m.handle_command(VIEW_COMMAND_CONTRIBUTIONS, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Summary);
    assert!(m.handle_command(VIEW_COMMAND_CONTRIB, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Summary);
    assert!(m.handle_command(VIEW_COMMAND_ISSUES, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Issues);
    assert!(m.handle_command(VIEW_COMMAND_CONTRIBUTIONS, &tx));
    assert_eq!(m.sub_tab, GitHubTab::Summary);

    // Session persistence covers the summary sub-tab key and legacy `contributions`.
    assert_eq!(
        GitHubTab::from_session(SESSION_TAB_SUMMARY),
        Some(GitHubTab::Summary)
    );
    assert_eq!(
        GitHubTab::from_session(SESSION_TAB_CONTRIBUTIONS_LEGACY),
        Some(GitHubTab::Summary)
    );
    assert_eq!(GitHubTab::Summary.session_key(), SESSION_TAB_SUMMARY);
}

#[tokio::test]
async fn test_contribution_switch_tab_and_refresh_guards() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = ready_module();

    // Switching to Summary starts both the calendar and repository overview loads.
    m.sub_tab = GitHubTab::Pulls;
    press(&mut m, KeyCode::Char('1'), &tx);
    assert_eq!(m.sub_tab, GitHubTab::Summary);
    assert!(m.contrib_loading);
    assert!(m.overview_loading);
    assert_eq!(m.pending, 2);

    // Re-entering the tab with the year already loaded does not reload.
    m.contrib_seq = 7;
    m.contrib_loading = true;
    m.pending = 1;
    let mut calendar = sample_contributions();
    calendar.year = m.contrib_year;
    m.update(
        &Action::GitHub(GitHubAction::ContributionsLoaded {
            seq: 7,
            year: m.contrib_year,
            result: Ok(calendar),
        }),
        &tx,
    );
    assert!(!m.contrib_loading);
    let seq_before = m.contrib_seq;
    assert!(m.handle_command(VIEW_COMMAND_PRS, &tx));
    assert!(m.handle_command(VIEW_COMMAND_CONTRIBUTIONS, &tx));
    assert_eq!(m.contrib_seq, seq_before);
    assert!(!m.contrib_loading);

    // reset_for_repo clears contributions state and invalidates in-flight loads.
    m.activate(&tx);
    assert!(m.contributions.is_none());
    assert!(m.contrib_selected.is_none());
    assert!(m.overview.is_none());
    assert!(!m.overview_loading);
}

#[tokio::test]
async fn test_repo_overview_load_callbacks_and_refresh() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = contrib_module();
    m.sub_tab = GitHubTab::Pulls;
    m.contributions = None;
    m.pending = 0;

    press(&mut m, KeyCode::Char('1'), &tx);
    assert!(m.contrib_loading);
    assert!(m.overview_loading);
    assert_eq!(m.pending, 2);
    let seq = m.overview_seq;

    // Stale overview responses are ignored.
    m.update(
        &Action::GitHub(GitHubAction::RepoOverviewLoaded {
            seq: seq.wrapping_sub(1),
            result: Ok(sample_overview()),
        }),
        &tx,
    );
    assert!(m.overview.is_none());
    assert!(m.overview_loading);

    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RepoOverviewLoaded {
            seq,
            result: Ok(sample_overview()),
        }),
        &tx,
    );
    assert!(m.overview.is_some());
    assert!(!m.overview_loading);
    assert!(m.overview_error.is_none());
    assert_eq!(m.pending, 0);

    // Re-entering Summary keeps the cached overview.
    assert!(m.handle_command(VIEW_COMMAND_PRS, &tx));
    let seq_before = m.overview_seq;
    assert!(m.handle_command(VIEW_COMMAND_SUMMARY, &tx));
    assert_eq!(m.overview_seq, seq_before);
    assert!(!m.overview_loading);

    // Refresh forces both overview and calendar reloads.
    m.pending = 0;
    press(&mut m, KeyCode::Char('r'), &tx);
    assert!(m.overview_loading);
    assert!(m.overview.is_none());
    assert!(m.contrib_loading);
    assert_eq!(m.pending, 2);

    // Non-environment failure is inline and clears the overview.
    let seq = m.overview_seq;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RepoOverviewLoaded {
            seq,
            result: Err(GhError::Failed(ERROR_BOOM.to_string())),
        }),
        &tx,
    );
    assert_eq!(m.overview_error.as_deref(), Some(ERROR_BOOM));
    assert!(m.overview.is_none());
    assert!(m.fatal.is_none());

    // Environment failures switch the whole module into the fatal state.
    m.overview_seq = m.overview_seq.wrapping_add(1);
    m.overview_loading = true;
    m.pending = 1;
    m.update(
        &Action::GitHub(GitHubAction::RepoOverviewLoaded {
            seq: m.overview_seq,
            result: Err(GhError::MissingCli),
        }),
        &tx,
    );
    assert_eq!(m.fatal, Some(GhError::MissingCli));
    assert!(!m.overview_loading);
    assert!(m.overview.is_none());
}
