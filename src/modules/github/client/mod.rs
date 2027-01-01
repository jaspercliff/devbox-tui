//! `gh` CLI client for the GitHub module.
//!
//! Every call runs `gh` asynchronously in the active repository directory
//! (the same directory the Git module uses) with prompts disabled and a
//! non-interactive environment, then parses the `--json` output into plain
//! data structures.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use chrono::{DateTime, Duration, Utc};
use serde::de::DeserializeOwned;
use tokio::process::Command;

use super::constants::*;

const ANSI_ESCAPE: char = '\u{1b}';
const ANSI_CSI_INTRODUCER: char = '[';
const ANSI_CSI_FINAL_START: char = '@';
const ANSI_CSI_FINAL_END: char = '~';
const RUN_LOG_SHA_DISPLAY_CHARS: usize = 7;

// ── Filters ────────────────────────────────────────────────────────────────
mod commands;
mod parse;
mod types;

use commands::*;
use parse::*;
pub use types::*;

/// Verify gh is installed + authenticated and resolve the repository the
/// current Git directory points at.
pub async fn load_bootstrap() -> Result<GhRepo, GhError> {
    let cwd = repo_cwd();
    run_gh_in(&cwd, &cmd_args(CMD_AUTH_STATUS)).await?;
    let out = run_gh_in(&cwd, &repo_view_args()).await?;
    parse_repo(&out)
}

pub async fn load_contributions(year: i32) -> Result<GhContributionCalendar, GhError> {
    let out = run_gh(&contributions_args(year)).await?;
    parse_contributions(&out, year)
}

/// Repository-scoped overview shown on the Summary home: open PRs / issues,
/// the most recent merge and the 7-day Actions success rate. Uses the same
/// working directory as the Git module through `run_gh`.
pub async fn load_repo_overview(name_with_owner: &str) -> Result<GhRepoOverview, GhError> {
    let Some((owner, name)) = split_repo_name(name_with_owner) else {
        return Err(GhError::Failed(ERR_OVERVIEW_BAD_REPO.to_string()));
    };
    let overview_args = repo_overview_args(owner, name);
    let runs_args = actions_runs_args(name_with_owner);
    let (overview_out, runs_out) = tokio::try_join!(run_gh(&overview_args), run_gh(&runs_args))?;
    let mut overview = parse_repo_overview(&overview_out)?;
    let (actions_total, actions_success) = summarize_actions_runs(&runs_out, Utc::now())?;
    overview.actions_total = actions_total;
    overview.actions_success = actions_success;
    Ok(overview)
}

pub async fn load_pulls(filter: PullFilter) -> Result<Vec<GhPr>, GhError> {
    let out = run_gh(&pr_list_args(filter)).await?;
    parse_pulls(&out)
}

pub async fn load_pr_detail(number: u64) -> Result<GhPrDetail, GhError> {
    let out = run_gh(&pr_detail_args(number)).await?;
    parse_pr_detail(&out)
}

pub async fn load_issues(filter: IssueFilter) -> Result<Vec<GhIssue>, GhError> {
    let out = run_gh(&issue_list_args(filter)).await?;
    parse_issues(&out)
}

pub async fn load_issue_detail(number: u64) -> Result<GhIssueDetail, GhError> {
    let out = run_gh(&issue_detail_args(number)).await?;
    parse_issue_detail(&out)
}

pub async fn load_runs() -> Result<Vec<GhRun>, GhError> {
    let out = run_gh(&query_args(CMD_RUN_LIST, RUN_LIST_FIELDS, &[])).await?;
    parse_runs(&out)
}

pub async fn load_run_detail(id: u64) -> Result<GhRunDetail, GhError> {
    let out = run_gh(&run_detail_args(id)).await?;
    parse_run_detail(&out)
}

/// Failed-step logs when available, falling back to the full run log.
pub async fn load_run_logs(id: u64) -> Result<String, GhError> {
    if let Ok(text) = run_gh(&run_log_args(id, FLAG_LOG_FAILED)).await
        && !text.trim().is_empty()
    {
        return Ok(text);
    }
    run_gh(&run_log_args(id, FLAG_LOG)).await
}

// ── Mutations & browser ────────────────────────────────────────────────────

pub async fn checkout_pr(number: u64) -> Result<String, GhError> {
    run_gh(&id_args(CMD_PR_CHECKOUT, number)).await?;
    Ok(MSG_CHECKED_OUT_PR.replace(PH_NUMBER, &number.to_string()))
}

pub async fn merge_pr(number: u64, method: MergeMethod) -> Result<String, GhError> {
    run_gh(&merge_pr_args(number, method)).await?;
    Ok(MSG_MERGED_PR.replace(PH_NUMBER, &number.to_string()))
}

pub async fn close_pr(number: u64) -> Result<String, GhError> {
    run_gh(&id_args(CMD_PR_CLOSE, number)).await?;
    Ok(MSG_CLOSED_PR.replace(PH_NUMBER, &number.to_string()))
}

pub async fn reopen_pr(number: u64) -> Result<String, GhError> {
    run_gh(&id_args(CMD_PR_REOPEN, number)).await?;
    Ok(MSG_REOPENED_PR.replace(PH_NUMBER, &number.to_string()))
}

pub async fn close_issue(number: u64) -> Result<String, GhError> {
    run_gh(&id_args(CMD_ISSUE_CLOSE, number)).await?;
    Ok(MSG_CLOSED_ISSUE.replace(PH_NUMBER, &number.to_string()))
}

pub async fn reopen_issue(number: u64) -> Result<String, GhError> {
    run_gh(&id_args(CMD_ISSUE_REOPEN, number)).await?;
    Ok(MSG_REOPENED_ISSUE.replace(PH_NUMBER, &number.to_string()))
}

pub async fn comment_issue(number: u64, body: &str) -> Result<String, GhError> {
    run_gh(&comment_issue_args(number, body)).await?;
    Ok(MSG_COMMENTED_ISSUE.replace(PH_NUMBER, &number.to_string()))
}

pub async fn create_issue(title: &str, body: &str) -> Result<String, GhError> {
    let out = run_gh(&create_issue_args(title, body)).await?;
    let url = out.trim();
    if url.is_empty() {
        Ok(MSG_CREATED_ISSUE.trim_end().to_string())
    } else {
        Ok(format!("{MSG_CREATED_ISSUE}{url}"))
    }
}

pub async fn rerun_run(id: u64) -> Result<String, GhError> {
    run_gh(&id_args(CMD_RUN_RERUN, id)).await?;
    Ok(MSG_RERUN_TRIGGERED.replace(PH_ID, &id.to_string()))
}

pub async fn open_pr_web(number: u64) -> Result<String, GhError> {
    run_gh(&web_args(CMD_PR_VIEW, number)).await?;
    Ok(MSG_OPENED_BROWSER.to_string())
}

pub async fn open_issue_web(number: u64) -> Result<String, GhError> {
    run_gh(&web_args(CMD_ISSUE_VIEW, number)).await?;
    Ok(MSG_OPENED_BROWSER.to_string())
}

pub async fn open_run_web(id: u64) -> Result<String, GhError> {
    run_gh(&web_args(CMD_RUN_VIEW, id)).await?;
    Ok(MSG_OPENED_BROWSER.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pr_list_args_for_filters() {
        let open = pr_list_args(PullFilter::Open);
        assert_eq!(&open[0..4], ["pr", "list", "--limit", "30"]);
        assert!(open.windows(2).any(|w| w == ["--state", "open"]));
        assert_eq!(open.last().map(String::as_str), Some(PR_LIST_FIELDS));

        let review = pr_list_args(PullFilter::ReviewRequested);
        assert!(review.windows(2).any(|w| w == ["--state", "open"]));
        assert!(
            review
                .windows(2)
                .any(|w| w == ["--search", "review-requested:@me"])
        );

        let all = pr_list_args(PullFilter::All);
        assert!(all.windows(2).any(|w| w == ["--state", "all"]));
        assert!(!all.windows(2).any(|w| w[0] == "--search"));
    }

    #[test]
    fn test_issue_list_args_for_filters() {
        let assigned = issue_list_args(IssueFilter::Assigned);
        assert_eq!(&assigned[0..4], ["issue", "list", "--limit", "30"]);
        assert!(assigned.windows(2).any(|w| w == ["--assignee", "@me"]));

        let created = issue_list_args(IssueFilter::Created);
        assert!(created.windows(2).any(|w| w == ["--author", "@me"]));

        let all = issue_list_args(IssueFilter::All);
        assert!(!all.windows(2).any(|w| w[0] == "--assignee"));
        assert!(!all.windows(2).any(|w| w[0] == "--author"));
    }

    #[test]
    fn test_detail_and_log_args() {
        assert_eq!(
            pr_detail_args(42),
            vec!["pr", "view", "42", "--json", PR_DETAIL_FIELDS]
        );
        assert_eq!(
            issue_detail_args(7),
            vec!["issue", "view", "7", "--json", ISSUE_DETAIL_FIELDS]
        );
        assert_eq!(
            run_detail_args(99),
            vec!["run", "view", "99", "--json", RUN_DETAIL_FIELDS]
        );
        assert_eq!(
            run_log_args(99, FLAG_LOG_FAILED),
            ["run", "view", "99", "--log-failed"]
        );
        assert_eq!(run_log_args(99, FLAG_LOG), ["run", "view", "99", "--log"]);
        assert_eq!(web_args(CMD_PR_VIEW, 3), ["pr", "view", "3", "--web"]);
    }

    #[test]
    fn test_mutation_args() {
        assert_eq!(
            merge_pr_args(5, MergeMethod::Squash),
            ["pr", "merge", "5", "--squash"]
        );
        assert_eq!(
            merge_pr_args(5, MergeMethod::Rebase),
            ["pr", "merge", "5", "--rebase"]
        );
        assert_eq!(
            merge_pr_args(5, MergeMethod::Merge),
            ["pr", "merge", "5", "--merge"]
        );
        assert_eq!(
            comment_issue_args(8, "hello"),
            ["issue", "comment", "8", "--body", "hello"]
        );
        assert_eq!(
            create_issue_args("Title", "Body"),
            ["issue", "create", "--title", "Title", "--body", "Body"]
        );
        assert_eq!(id_args(CMD_PR_CHECKOUT, 12), ["pr", "checkout", "12"]);
        assert_eq!(id_args(CMD_RUN_RERUN, 77), ["run", "rerun", "77"]);
    }

    #[test]
    fn test_parse_repo() {
        let json = r#"{"defaultBranchRef":{"name":"main"},"description":"demo","isPrivate":true,"nameWithOwner":"acme/app","url":"https://github.com/acme/app"}"#;
        let repo = parse_repo(json).unwrap();
        assert_eq!(repo.name_with_owner, "acme/app");
        assert_eq!(repo.default_branch, "main");
        assert!(repo.is_private);
        assert_eq!(repo.description, "demo");
    }

    #[test]
    fn test_parse_pulls() {
        let json = r#"[
            {
                "author":{"login":"alice"},
                "baseRefName":"main",
                "headRefName":"feat/x",
                "isDraft":true,
                "labels":[{"name":"bug"},{"name":""}],
                "number":12,
                "reviewDecision":"REVIEW_REQUIRED",
                "state":"open",
                "title":"Fix crash",
                "updatedAt":"2026-12-30T10:00:00Z",
                "url":"https://github.com/acme/app/pull/12"
            }
        ]"#;
        let pulls = parse_pulls(json).unwrap();
        assert_eq!(pulls.len(), 1);
        let pr = &pulls[0];
        assert_eq!(pr.number, 12);
        assert_eq!(pr.author, "alice");
        assert_eq!(pr.state, "OPEN");
        assert!(pr.is_draft);
        assert_eq!(pr.head_ref, "feat/x");
        assert_eq!(pr.base_ref, "main");
        assert_eq!(pr.review_decision, "REVIEW_REQUIRED");
        assert_eq!(pr.labels, vec!["bug"]);
    }

    #[test]
    fn test_parse_pr_detail_checks_and_comments() {
        let json = r#"{
            "number":12,
            "title":"Fix crash",
            "body":"Details here",
            "author":{"login":"alice"},
            "state":"OPEN",
            "isDraft":false,
            "headRefName":"feat/x",
            "baseRefName":"main",
            "reviewDecision":"APPROVED",
            "mergeable":"MERGEABLE",
            "mergeStateStatus":"CLEAN",
            "additions":10,
            "deletions":3,
            "changedFiles":2,
            "createdAt":"2026-12-29T00:00:00Z",
            "updatedAt":"2026-12-30T00:00:00Z",
            "url":"https://github.com/acme/app/pull/12",
            "labels":[],
            "assignees":[{"login":"bob"}],
            "statusCheckRollup":[
                {"__typename":"CheckRun","name":"CI","status":"COMPLETED","conclusion":"SUCCESS"},
                {"__typename":"StatusContext","context":"lint","state":"FAILURE"},
                {"__typename":"CheckRun","name":"deploy","status":"IN_PROGRESS","conclusion":""}
            ],
            "comments":[
                {"author":{"login":"bob"},"body":"LGTM","createdAt":"2026-12-30T01:00:00Z"}
            ]
        }"#;
        let pr = parse_pr_detail(json).unwrap();
        assert_eq!(pr.additions, 10);
        assert_eq!(pr.deletions, 3);
        assert_eq!(pr.changed_files, 2);
        assert_eq!(pr.assignees, vec!["bob"]);
        assert_eq!(pr.mergeable, "MERGEABLE");
        assert_eq!(pr.merge_state_status, "CLEAN");
        assert_eq!(pr.checks.len(), 3);
        assert_eq!(pr.checks[0].name, "CI");
        assert_eq!(pr.checks[0].state, CheckState::Success);
        assert_eq!(pr.checks[1].name, "lint");
        assert_eq!(pr.checks[1].state, CheckState::Failure);
        assert_eq!(pr.checks[2].state, CheckState::Pending);
        assert_eq!(pr.comments.len(), 1);
        assert_eq!(pr.comments[0].author, "bob");
        assert_eq!(pr.comments[0].body, "LGTM");
        let summary = CheckSummary::from_checks(&pr.checks);
        assert_eq!(summary.passed, 1);
        assert_eq!(summary.failed, 1);
        assert_eq!(summary.pending, 1);
        assert_eq!(summary.overall(), CheckState::Failure);
    }

    #[test]
    fn test_parse_issue_detail() {
        let json = r#"{
            "number":3,
            "title":"Bug report",
            "body":null,
            "author":null,
            "state":"closed",
            "labels":[{"name":"question"}],
            "assignees":[],
            "createdAt":"2026-12-01T00:00:00Z",
            "updatedAt":"2026-12-02T00:00:00Z",
            "url":"https://github.com/acme/app/issues/3",
            "comments":[{"author":{"login":"a"},"body":"hi","createdAt":"2026-12-02T00:00:00Z"}]
        }"#;
        let issue = parse_issue_detail(json).unwrap();
        assert_eq!(issue.number, 3);
        assert_eq!(issue.body, "");
        assert_eq!(issue.author, FALLBACK_UNKNOWN_AUTHOR);
        assert_eq!(issue.state, "CLOSED");
        assert_eq!(issue.labels, vec!["question"]);
        assert_eq!(issue.comments.len(), 1);
    }

    #[test]
    fn test_parse_runs_and_run_detail() {
        let runs_json = r#"[{
            "databaseId":55,
            "name":"CI",
            "displayTitle":"Fix crash",
            "status":"completed",
            "conclusion":"failure",
            "workflowName":"CI",
            "headBranch":"main",
            "event":"push",
            "createdAt":"2026-12-30T00:00:00Z",
            "updatedAt":"2026-12-30T00:01:00Z",
            "url":"https://github.com/acme/app/actions/runs/55"
        }]"#;
        let runs = parse_runs(runs_json).unwrap();
        assert_eq!(runs[0].id, 55);
        assert_eq!(runs[0].conclusion, "failure");
        assert_eq!(runs[0].display_title, "Fix crash");

        let detail_json = r#"{
            "databaseId":55,
            "name":"CI",
            "displayTitle":"Fix crash",
            "status":"completed",
            "conclusion":"failure",
            "workflowName":"CI",
            "headBranch":"main",
            "headSha":"abcdef1234567890",
            "event":"push",
            "createdAt":"2026-12-30T00:00:00Z",
            "updatedAt":"2026-12-30T00:01:00Z",
            "url":"https://github.com/acme/app/actions/runs/55",
            "jobs":[{
                "name":"check",
                "status":"completed",
                "conclusion":"failure",
                "steps":[
                    {"name":"Set up","status":"completed","conclusion":"success"},
                    {"name":"Clippy","status":"completed","conclusion":"failure"}
                ]
            }]
        }"#;
        let detail = parse_run_detail(detail_json).unwrap();
        assert_eq!(detail.id, 55);
        assert_eq!(detail.short_sha(), "abcdef1");
        assert_eq!(detail.jobs.len(), 1);
        assert_eq!(detail.jobs[0].steps.len(), 2);
        assert_eq!(detail.jobs[0].steps[1].conclusion, "failure");
    }

    #[test]
    fn test_check_state_classification() {
        assert_eq!(check_state_from("SUCCESS"), CheckState::Success);
        assert_eq!(check_state_from("failure"), CheckState::Failure);
        assert_eq!(check_state_from("timed_out"), CheckState::Failure);
        assert_eq!(check_state_from("skipped"), CheckState::Skipped);
        assert_eq!(check_state_from("IN_PROGRESS"), CheckState::Pending);
        assert_eq!(check_state_from(""), CheckState::Pending);
    }

    #[test]
    fn test_error_classification() {
        let not_auth = classify_failure(
            "To get started with GitHub CLI, please run:  gh auth login".to_string(),
        );
        assert!(matches!(not_auth, GhError::NotAuthenticated(_)));
        assert!(not_auth.is_environment_error());

        let other = classify_failure("GraphQL: Resource not accessible".to_string());
        assert_eq!(
            other,
            GhError::Failed("GraphQL: Resource not accessible".into())
        );
        assert!(!other.is_environment_error());

        let missing = GhError::MissingCli;
        assert!(missing.is_environment_error());
        assert!(missing.message().contains("gh CLI is not installed"));
    }

    #[test]
    fn test_extract_error_text_strips_ansi_and_falls_back() {
        let text = extract_error_text("\u{1b}[31merror:\u{1b}[0m bad\r\n", "ignored");
        assert_eq!(text, "error: bad");
        let text = extract_error_text("  ", "stdout message\n");
        assert_eq!(text, "stdout message");
        assert_eq!(extract_error_text("", ""), ERR_GH_UNKNOWN);
    }

    #[test]
    fn test_filter_round_trip() {
        for filter in [
            PullFilter::Open,
            PullFilter::ReviewRequested,
            PullFilter::All,
        ] {
            assert_eq!(PullFilter::from_session(filter.session_key()), Some(filter));
            assert_eq!(filter.next().prev(), filter);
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
            assert_eq!(filter.next().prev(), filter);
        }
        assert_eq!(PullFilter::from_session("bogus"), None);
        assert_eq!(IssueFilter::from_session("bogus"), None);
    }

    const SAMPLE_CONTRIB_JSON: &str = r#"{"data":{"viewer":{"login":"octocat","contributionsCollection":{"contributionCalendar":{"totalContributions":5,"weeks":[{"contributionDays":[{"contributionCount":3,"date":"2026-01-01","weekday":4,"contributionLevel":"FIRST_QUARTILE"},{"contributionCount":0,"date":"2026-01-02","weekday":5,"contributionLevel":"NONE"},{"contributionCount":2,"date":"2026-01-03","weekday":6,"contributionLevel":"FOURTH_QUARTILE"}]},{"contributionDays":[{"contributionCount":0,"date":"2026-01-04","weekday":0,"contributionLevel":"SECOND_QUARTILE"}]}]}}}}}"#;

    #[test]
    fn test_contributions_args() {
        let args = contributions_args(2026);
        assert_eq!(&args[0..2], ["api", "graphql"]);
        assert_eq!(args[2], "-f");
        let query = &args[3];
        assert!(query.starts_with("query=query {"));
        assert!(query.contains("from: \"2026-01-01T00:00:00Z\""));
        assert!(query.contains("to: \"2026-12-31T23:59:59Z\""));
        assert!(query.contains("contributionsCollection"));

        let leap = contributions_args(2024);
        assert!(leap[3].contains("from: \"2024-01-01T00:00:00Z\""));
        assert!(leap[3].contains("to: \"2024-12-31T23:59:59Z\""));
    }

    #[test]
    fn test_parse_contributions() {
        let calendar = parse_contributions(SAMPLE_CONTRIB_JSON, 2026).unwrap();
        assert_eq!(calendar.login, "octocat");
        assert_eq!(calendar.year, 2026);
        assert_eq!(calendar.total, 5);
        assert_eq!(calendar.weeks.len(), 2);
        assert_eq!(calendar.weeks[0].days.len(), 3);
        assert_eq!(calendar.weeks[1].days.len(), 1);

        let first = calendar.day("2026-01-01").unwrap();
        assert_eq!(first.count, 3);
        assert_eq!(first.level, 1);
        assert_eq!(first.weekday, 4);
        assert_eq!(calendar.day("2026-01-02").unwrap().level, 0);
        assert_eq!(calendar.day("2026-01-03").unwrap().level, 4);
        assert_eq!(calendar.day("2026-01-04").unwrap().level, 2);
        assert!(calendar.day("2026-02-01").is_none());

        assert_eq!(calendar.first_date().as_deref(), Some("2026-01-01"));
        assert_eq!(calendar.last_date().as_deref(), Some("2026-01-04"));
    }

    #[test]
    fn test_parse_contributions_errors() {
        let failed = parse_contributions(
            r#"{"errors":[{"message":"Resource not accessible"}]}"#,
            2026,
        )
        .unwrap_err();
        assert!(matches!(failed, GhError::Failed(msg) if msg.contains("Resource not accessible")));

        let auth =
            parse_contributions(r#"{"errors":[{"message":"Bad credentials"}]}"#, 2026).unwrap_err();
        assert!(matches!(auth, GhError::NotAuthenticated(_)));

        let missing =
            parse_contributions(r#"{"data":{"viewer":{"login":"x"}}}"#, 2026).unwrap_err();
        assert!(matches!(missing, GhError::Failed(msg) if msg.contains("contribution data")));

        assert!(matches!(
            parse_contributions("{}", 2026).unwrap_err(),
            GhError::Failed(_)
        ));
        assert!(matches!(
            parse_contributions("not json", 2026).unwrap_err(),
            GhError::Failed(_)
        ));
    }

    #[test]
    fn test_repo_overview_args_and_parse() {
        let args = repo_overview_args("octo", "demo");
        assert_eq!(&args[0..2], ["api", "graphql"]);
        assert_eq!(args[2], "-f");
        assert!(args[3].starts_with("query=query {"));
        assert!(args[3].contains("repository(owner: \"octo\", name: \"demo\")"));
        assert!(args[3].contains("pullRequests(states: OPEN)"));
        assert!(args[3].contains("issues(states: OPEN)"));
        assert!(args[3].contains("pullRequests(states: MERGED"));
        assert_eq!(split_repo_name("octo/demo"), Some(("octo", "demo")));
        assert_eq!(split_repo_name("demo"), None);
        assert_eq!(split_repo_name("/demo"), None);

        assert_eq!(
            actions_runs_args("octo/demo"),
            ["api", "repos/octo/demo/actions/runs?per_page=100"]
        );

        let json = r#"{
            "data": {
                "repository": {
                    "pullRequests": {"totalCount": 3},
                    "issues": {"totalCount": 1},
                    "merged": {"nodes": [
                        {"number": 8, "title": "Old", "mergedAt": "2026-12-01T00:00:00Z"},
                        {"number": 12, "title": "New", "mergedAt": "2026-12-30T10:00:00Z"},
                        {"number": 13, "title": "Open", "mergedAt": null}
                    ]}
                }
            }
        }"#;
        let overview = parse_repo_overview(json).unwrap();
        assert_eq!(overview.open_pulls, 3);
        assert_eq!(overview.open_issues, 1);
        let merge = overview.last_merge.unwrap();
        assert_eq!(merge.number, 12);
        assert_eq!(merge.title, "New");
        assert_eq!(merge.merged_at, "2026-12-30T10:00:00Z");

        let empty = parse_repo_overview(
            r#"{"data":{"repository":{"pullRequests":{"totalCount":0},"issues":{"totalCount":0},"merged":{"nodes":[]}}}}"#,
        )
        .unwrap();
        assert_eq!(empty.open_pulls, 0);
        assert!(empty.last_merge.is_none());

        assert!(matches!(
            parse_repo_overview(r#"{"errors":[{"message":"Bad credentials"}]}"#).unwrap_err(),
            GhError::NotAuthenticated(_)
        ));
        assert!(matches!(
            parse_repo_overview(r#"{"data":{}}"#).unwrap_err(),
            GhError::Failed(msg) if msg.contains("repository overview")
        ));
    }

    #[test]
    fn test_summarize_actions_runs_and_success_rate() {
        let now = DateTime::parse_from_rfc3339("2026-12-31T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let json = r#"{"workflow_runs":[
            {"status":"completed","conclusion":"success","created_at":"2026-12-30T00:00:00Z"},
            {"status":"completed","conclusion":"failure","created_at":"2026-12-29T00:00:00Z"},
            {"status":"completed","conclusion":"success","created_at":"2026-12-28T00:00:00Z"},
            {"status":"completed","conclusion":"skipped","created_at":"2026-12-28T00:00:00Z"},
            {"status":"completed","conclusion":"neutral","created_at":"2026-12-28T00:00:00Z"},
            {"status":"completed","conclusion":"cancelled","created_at":"2026-12-27T00:00:00Z"},
            {"status":"in_progress","conclusion":null,"created_at":"2026-12-30T00:00:00Z"},
            {"status":"completed","conclusion":"success","created_at":"2026-12-01T00:00:00Z"},
            {"status":"completed","conclusion":"success","created_at":"bad-date"}
        ]}"#;
        let (total, success) = summarize_actions_runs(json, now).unwrap();
        assert_eq!(total, 4);
        assert_eq!(success, 2);

        let overview = GhRepoOverview {
            actions_total: total,
            actions_success: success,
            ..GhRepoOverview::default()
        };
        assert_eq!(overview.actions_success_rate(), Some(50));

        assert_eq!(
            GhRepoOverview {
                actions_total: 3,
                actions_success: 2,
                ..GhRepoOverview::default()
            }
            .actions_success_rate(),
            Some(67)
        );
        assert_eq!(GhRepoOverview::default().actions_success_rate(), None);
        assert!(matches!(
            summarize_actions_runs("not json", now).unwrap_err(),
            GhError::Failed(_)
        ));
    }

    #[test]
    fn test_contribution_level_mapping() {
        assert_eq!(contribution_level_from("NONE", 0), 0);
        assert_eq!(contribution_level_from("FIRST_QUARTILE", 1), 1);
        assert_eq!(contribution_level_from("SECOND_QUARTILE", 4), 2);
        assert_eq!(contribution_level_from("THIRD_QUARTILE", 8), 3);
        assert_eq!(contribution_level_from("FOURTH_QUARTILE", 12), 4);
        assert_eq!(contribution_level_from("UNKNOWN", 0), 0);
        assert_eq!(contribution_level_from("UNKNOWN", 2), 1);
    }
}
