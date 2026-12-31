//! `gh` CLI client for the GitHub module.
//!
//! Every call runs `gh` asynchronously in the active repository directory
//! (the same directory the Git module uses) with prompts disabled and a
//! non-interactive environment, then parses the `--json` output into plain
//! data structures.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::process::Command;

use super::constants::*;

const ANSI_ESCAPE: char = '\u{1b}';
const ANSI_CSI_INTRODUCER: char = '[';
const ANSI_CSI_FINAL_START: char = '@';
const ANSI_CSI_FINAL_END: char = '~';
const RUN_LOG_SHA_DISPLAY_CHARS: usize = 7;

// ── Filters ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PullFilter {
    #[default]
    Open,
    ReviewRequested,
    All,
}

impl PullFilter {
    pub fn label(self) -> &'static str {
        match self {
            PullFilter::Open => FILTER_PULLS_OPEN,
            PullFilter::ReviewRequested => FILTER_PULLS_REVIEW,
            PullFilter::All => FILTER_PULLS_ALL,
        }
    }

    pub fn next(self) -> Self {
        match self {
            PullFilter::Open => PullFilter::ReviewRequested,
            PullFilter::ReviewRequested => PullFilter::All,
            PullFilter::All => PullFilter::Open,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            PullFilter::Open => PullFilter::All,
            PullFilter::ReviewRequested => PullFilter::Open,
            PullFilter::All => PullFilter::ReviewRequested,
        }
    }

    pub fn session_key(self) -> &'static str {
        match self {
            PullFilter::Open => SESSION_FILTER_PULLS_OPEN,
            PullFilter::ReviewRequested => SESSION_FILTER_PULLS_REVIEW,
            PullFilter::All => SESSION_FILTER_PULLS_ALL,
        }
    }

    pub fn from_session(value: &str) -> Option<Self> {
        match value {
            SESSION_FILTER_PULLS_OPEN => Some(PullFilter::Open),
            SESSION_FILTER_PULLS_REVIEW => Some(PullFilter::ReviewRequested),
            SESSION_FILTER_PULLS_ALL => Some(PullFilter::All),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IssueFilter {
    #[default]
    Assigned,
    Created,
    All,
}

impl IssueFilter {
    pub fn label(self) -> &'static str {
        match self {
            IssueFilter::Assigned => FILTER_ISSUES_ASSIGNED,
            IssueFilter::Created => FILTER_ISSUES_CREATED,
            IssueFilter::All => FILTER_ISSUES_OPEN,
        }
    }

    pub fn next(self) -> Self {
        match self {
            IssueFilter::Assigned => IssueFilter::Created,
            IssueFilter::Created => IssueFilter::All,
            IssueFilter::All => IssueFilter::Assigned,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            IssueFilter::Assigned => IssueFilter::All,
            IssueFilter::Created => IssueFilter::Assigned,
            IssueFilter::All => IssueFilter::Created,
        }
    }

    pub fn session_key(self) -> &'static str {
        match self {
            IssueFilter::Assigned => SESSION_FILTER_ISSUES_ASSIGNED,
            IssueFilter::Created => SESSION_FILTER_ISSUES_CREATED,
            IssueFilter::All => SESSION_FILTER_ISSUES_OPEN,
        }
    }

    pub fn from_session(value: &str) -> Option<Self> {
        match value {
            SESSION_FILTER_ISSUES_ASSIGNED => Some(IssueFilter::Assigned),
            SESSION_FILTER_ISSUES_CREATED => Some(IssueFilter::Created),
            SESSION_FILTER_ISSUES_OPEN => Some(IssueFilter::All),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMethod {
    Merge,
    Squash,
    Rebase,
}

impl MergeMethod {
    fn flag(self) -> &'static str {
        match self {
            MergeMethod::Merge => FLAG_MERGE,
            MergeMethod::Squash => FLAG_SQUASH,
            MergeMethod::Rebase => FLAG_REBASE,
        }
    }
}

// ── Errors ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GhError {
    /// `gh` executable is not installed (or not on `PATH`).
    MissingCli,
    /// `gh` is installed but not authenticated.
    NotAuthenticated(String),
    /// Any other gh failure, with the cleaned stderr/stdout text.
    Failed(String),
}

impl GhError {
    pub fn message(&self) -> String {
        match self {
            GhError::MissingCli => ERR_GH_MISSING.to_string(),
            GhError::NotAuthenticated(detail) => {
                if detail.trim().is_empty() {
                    ERR_GH_AUTH_HINT.to_string()
                } else {
                    format!("{ERR_GH_AUTH_HINT}{ERR_GH_DETAIL_SEPARATOR}{detail}")
                }
            }
            GhError::Failed(detail) => detail.clone(),
        }
    }

    /// Missing CLI / unauthenticated errors block every gh call and should
    /// switch the whole page into its retryable error state.
    pub fn is_environment_error(&self) -> bool {
        matches!(self, GhError::MissingCli | GhError::NotAuthenticated(_))
    }
}

// ── Data structures ────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhRepo {
    pub name_with_owner: String,
    pub url: String,
    pub description: String,
    pub default_branch: String,
    pub is_private: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhPr {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub state: String,
    pub is_draft: bool,
    pub head_ref: String,
    pub base_ref: String,
    pub review_decision: String,
    pub updated_at: String,
    pub url: String,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Success,
    Failure,
    Pending,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhCheck {
    pub name: String,
    pub state: CheckState,
    /// Raw conclusion/state/status reported by gh, uppercased for display.
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhComment {
    pub author: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhPrDetail {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub author: String,
    pub state: String,
    pub is_draft: bool,
    pub head_ref: String,
    pub base_ref: String,
    pub review_decision: String,
    pub mergeable: String,
    pub merge_state_status: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub created_at: String,
    pub updated_at: String,
    pub url: String,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    pub checks: Vec<GhCheck>,
    pub comments: Vec<GhComment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhIssue {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub state: String,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    pub updated_at: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhIssueDetail {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub author: String,
    pub state: String,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub url: String,
    pub comments: Vec<GhComment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhRun {
    pub id: u64,
    pub name: String,
    pub display_title: String,
    pub status: String,
    pub conclusion: String,
    pub workflow_name: String,
    pub head_branch: String,
    pub event: String,
    pub created_at: String,
    pub updated_at: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhStep {
    pub name: String,
    pub status: String,
    pub conclusion: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhJob {
    pub name: String,
    pub status: String,
    pub conclusion: String,
    pub steps: Vec<GhStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhRunDetail {
    pub id: u64,
    pub name: String,
    pub display_title: String,
    pub status: String,
    pub conclusion: String,
    pub workflow_name: String,
    pub head_branch: String,
    pub head_sha: String,
    pub event: String,
    pub created_at: String,
    pub updated_at: String,
    pub url: String,
    pub jobs: Vec<GhJob>,
}

impl GhRunDetail {
    pub fn short_sha(&self) -> String {
        self.head_sha
            .chars()
            .take(RUN_LOG_SHA_DISPLAY_CHARS)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CheckSummary {
    pub passed: usize,
    pub failed: usize,
    pub pending: usize,
    pub skipped: usize,
}

impl CheckSummary {
    pub fn from_checks(checks: &[GhCheck]) -> Self {
        let mut summary = Self::default();
        for check in checks {
            match check.state {
                CheckState::Success => summary.passed += 1,
                CheckState::Failure => summary.failed += 1,
                CheckState::Pending => summary.pending += 1,
                CheckState::Skipped => summary.skipped += 1,
            }
        }
        summary
    }

    pub fn overall(&self) -> CheckState {
        if self.failed > 0 {
            CheckState::Failure
        } else if self.pending > 0 {
            CheckState::Pending
        } else if self.passed > 0 {
            CheckState::Success
        } else {
            CheckState::Skipped
        }
    }
}

// ── Contribution calendar ──────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhContributionDay {
    pub date: String,
    pub count: u32,
    pub level: u8,
    pub weekday: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhContributionWeek {
    pub days: Vec<GhContributionDay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhContributionCalendar {
    pub login: String,
    pub year: i32,
    pub total: u32,
    pub weeks: Vec<GhContributionWeek>,
}

impl GhContributionCalendar {
    pub fn day(&self, date: &str) -> Option<&GhContributionDay> {
        self.weeks
            .iter()
            .flat_map(|week| week.days.iter())
            .find(|day| day.date == date)
    }

    pub fn first_date(&self) -> Option<String> {
        self.weeks
            .iter()
            .flat_map(|week| week.days.iter())
            .find(|day| !day.date.is_empty())
            .map(|day| day.date.clone())
    }

    pub fn last_date(&self) -> Option<String> {
        self.weeks
            .iter()
            .rev()
            .flat_map(|week| week.days.iter().rev())
            .find(|day| !day.date.is_empty())
            .map(|day| day.date.clone())
    }

    /// Prefer today when this calendar contains it, otherwise its last day.
    pub fn default_selection(&self) -> Option<String> {
        let today = chrono::Local::now().format(CONTRIB_DATE_FMT).to_string();
        if self.day(&today).is_some() {
            Some(today)
        } else {
            self.last_date()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhMergeInfo {
    pub number: u64,
    pub title: String,
    pub merged_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GhRepoOverview {
    pub open_pulls: u64,
    pub open_issues: u64,
    pub last_merge: Option<GhMergeInfo>,
    pub actions_total: u32,
    pub actions_success: u32,
}

impl GhRepoOverview {
    /// Rounded success percentage over completed, non-skipped runs in the window.
    pub fn actions_success_rate(&self) -> Option<u32> {
        if self.actions_total == 0 {
            return None;
        }
        Some((self.actions_success * 100 + self.actions_total / 2) / self.actions_total)
    }
}

// ── JSON DTOs ──────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, Default)]
struct ActorDto {
    #[serde(default)]
    login: String,
}

impl ActorDto {
    fn login_or_unknown(&self) -> String {
        if self.login.is_empty() {
            FALLBACK_UNKNOWN_AUTHOR.to_string()
        } else {
            self.login.clone()
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct LabelDto {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CommentDto {
    #[serde(default)]
    author: Option<ActorDto>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    created_at: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RepoDto {
    name_with_owner: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    default_branch_ref: Option<RefDto>,
    #[serde(default)]
    is_private: bool,
}

#[derive(Debug, Deserialize, Default)]
struct RefDto {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PrDto {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author: Option<ActorDto>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    is_draft: bool,
    #[serde(default)]
    head_ref_name: String,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    review_decision: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    labels: Vec<LabelDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PrDetailDto {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    author: Option<ActorDto>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    is_draft: bool,
    #[serde(default)]
    head_ref_name: String,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    review_decision: String,
    #[serde(default)]
    mergeable: String,
    #[serde(default)]
    merge_state_status: String,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
    #[serde(default)]
    changed_files: u64,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    labels: Vec<LabelDto>,
    #[serde(default)]
    assignees: Vec<ActorDto>,
    #[serde(default)]
    status_check_rollup: Vec<CheckDto>,
    #[serde(default)]
    comments: Vec<CommentDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CheckDto {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    context: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    state: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IssueDto {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    author: Option<ActorDto>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    labels: Vec<LabelDto>,
    #[serde(default)]
    assignees: Vec<ActorDto>,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    url: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IssueDetailDto {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    author: Option<ActorDto>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    labels: Vec<LabelDto>,
    #[serde(default)]
    assignees: Vec<ActorDto>,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    comments: Vec<CommentDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RunDto {
    database_id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    display_title: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: String,
    #[serde(default)]
    workflow_name: String,
    #[serde(default)]
    head_branch: String,
    #[serde(default)]
    event: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    url: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RunDetailDto {
    database_id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    display_title: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: String,
    #[serde(default)]
    workflow_name: String,
    #[serde(default)]
    head_branch: String,
    #[serde(default)]
    head_sha: String,
    #[serde(default)]
    event: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    jobs: Vec<JobDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct JobDto {
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: String,
    #[serde(default)]
    steps: Vec<StepDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StepDto {
    #[serde(default)]
    name: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContributionsResponseDto {
    #[serde(default)]
    data: Option<ContributionsDataDto>,
    #[serde(default)]
    errors: Vec<GraphQlErrorDto>,
}

#[derive(Debug, Deserialize, Default)]
struct GraphQlErrorDto {
    #[serde(default)]
    message: String,
}

#[derive(Debug, Deserialize, Default)]
struct ContributionsDataDto {
    #[serde(default)]
    viewer: Option<ContributionsViewerDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContributionsViewerDto {
    #[serde(default)]
    login: String,
    #[serde(default)]
    contributions_collection: Option<ContributionsCollectionDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContributionsCollectionDto {
    #[serde(default)]
    contribution_calendar: Option<ContributionCalendarDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContributionCalendarDto {
    #[serde(default)]
    total_contributions: u32,
    #[serde(default)]
    weeks: Vec<ContributionWeekDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContributionWeekDto {
    #[serde(default)]
    contribution_days: Vec<ContributionDayDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContributionDayDto {
    #[serde(default)]
    contribution_count: u32,
    #[serde(default)]
    date: String,
    #[serde(default)]
    weekday: u8,
    #[serde(default)]
    contribution_level: String,
}

#[derive(Debug, Deserialize, Default)]
struct RepoOverviewResponseDto {
    #[serde(default)]
    data: Option<RepoOverviewDataDto>,
    #[serde(default)]
    errors: Vec<GraphQlErrorDto>,
}

#[derive(Debug, Deserialize, Default)]
struct RepoOverviewDataDto {
    #[serde(default)]
    repository: Option<RepoOverviewRepositoryDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RepoOverviewRepositoryDto {
    #[serde(default)]
    pull_requests: Option<TotalCountDto>,
    #[serde(default)]
    issues: Option<TotalCountDto>,
    #[serde(default)]
    merged: Option<MergedPullConnectionDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct TotalCountDto {
    #[serde(default)]
    total_count: u64,
}

#[derive(Debug, Deserialize, Default)]
struct MergedPullConnectionDto {
    #[serde(default)]
    nodes: Vec<MergedPullNodeDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct MergedPullNodeDto {
    #[serde(default)]
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    merged_at: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ActionsRunsResponseDto {
    #[serde(default)]
    workflow_runs: Vec<ActionRunDto>,
}

#[derive(Debug, Deserialize, Default)]
struct ActionRunDto {
    #[serde(default)]
    status: String,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    created_at: String,
}

// ── Argument builders ──────────────────────────────────────────────────────

fn cmd_args(cmd: &[&str]) -> Vec<String> {
    cmd.iter().map(|s| (*s).to_string()).collect()
}

fn query_args(cmd: &[&str], fields: &str, extras: &[(&str, &str)]) -> Vec<String> {
    let mut args = cmd_args(cmd);
    args.push(FLAG_LIMIT.to_string());
    args.push(GH_LIST_LIMIT.to_string());
    for (flag, value) in extras {
        args.push((*flag).to_string());
        args.push((*value).to_string());
    }
    args.push(FLAG_JSON.to_string());
    args.push(fields.to_string());
    args
}

fn view_args(cmd: &[&str], id: &str, fields: &str) -> Vec<String> {
    let mut args = cmd_args(cmd);
    args.push(id.to_string());
    args.push(FLAG_JSON.to_string());
    args.push(fields.to_string());
    args
}

fn id_args(cmd: &[&str], id: u64) -> Vec<String> {
    let mut args = cmd_args(cmd);
    args.push(id.to_string());
    args
}

fn repo_view_args() -> Vec<String> {
    let mut args = cmd_args(CMD_REPO_VIEW);
    args.push(FLAG_JSON.to_string());
    args.push(REPO_VIEW_FIELDS.to_string());
    args
}

fn pr_list_args(filter: PullFilter) -> Vec<String> {
    let extras: Vec<(&str, &str)> = match filter {
        PullFilter::Open => vec![(FLAG_STATE, GH_STATE_OPEN)],
        PullFilter::ReviewRequested => vec![
            (FLAG_STATE, GH_STATE_OPEN),
            (FLAG_SEARCH, GH_SEARCH_REVIEW_REQUESTED_ME),
        ],
        PullFilter::All => vec![(FLAG_STATE, GH_STATE_ALL)],
    };
    query_args(CMD_PR_LIST, PR_LIST_FIELDS, &extras)
}

fn issue_list_args(filter: IssueFilter) -> Vec<String> {
    let extras: Vec<(&str, &str)> = match filter {
        IssueFilter::Assigned => vec![(FLAG_STATE, GH_STATE_OPEN), (FLAG_ASSIGNEE, GH_ASSIGNEE_ME)],
        IssueFilter::Created => vec![(FLAG_STATE, GH_STATE_OPEN), (FLAG_AUTHOR, GH_ASSIGNEE_ME)],
        IssueFilter::All => vec![(FLAG_STATE, GH_STATE_OPEN)],
    };
    query_args(CMD_ISSUE_LIST, ISSUE_LIST_FIELDS, &extras)
}

fn pr_detail_args(number: u64) -> Vec<String> {
    view_args(CMD_PR_VIEW, &number.to_string(), PR_DETAIL_FIELDS)
}

fn issue_detail_args(number: u64) -> Vec<String> {
    view_args(CMD_ISSUE_VIEW, &number.to_string(), ISSUE_DETAIL_FIELDS)
}

fn run_detail_args(id: u64) -> Vec<String> {
    view_args(CMD_RUN_VIEW, &id.to_string(), RUN_DETAIL_FIELDS)
}

fn run_log_args(id: u64, flag: &str) -> Vec<String> {
    let mut args = id_args(CMD_RUN_VIEW, id);
    args.push(flag.to_string());
    args
}

fn web_args(cmd: &[&str], id: u64) -> Vec<String> {
    let mut args = id_args(cmd, id);
    args.push(FLAG_WEB.to_string());
    args
}

fn merge_pr_args(number: u64, method: MergeMethod) -> Vec<String> {
    let mut args = id_args(CMD_PR_MERGE, number);
    args.push(method.flag().to_string());
    args
}

fn comment_issue_args(number: u64, body: &str) -> Vec<String> {
    let mut args = id_args(CMD_ISSUE_COMMENT, number);
    args.push(FLAG_BODY.to_string());
    args.push(body.to_string());
    args
}

fn create_issue_args(title: &str, body: &str) -> Vec<String> {
    let mut args = cmd_args(CMD_ISSUE_CREATE);
    args.push(FLAG_TITLE.to_string());
    args.push(title.to_string());
    args.push(FLAG_BODY.to_string());
    args.push(body.to_string());
    args
}

fn contributions_args(year: i32) -> Vec<String> {
    let year_text = year.to_string();
    let from = CONTRIB_FROM_FORMAT.replace(PH_YEAR, &year_text);
    let to = CONTRIB_TO_FORMAT.replace(PH_YEAR, &year_text);
    let query = CONTRIBUTIONS_QUERY
        .replace(PH_FROM, &from)
        .replace(PH_TO, &to);
    let mut args = cmd_args(CMD_API_GRAPHQL);
    args.push(FLAG_RAW_FIELD.to_string());
    args.push(format!("{GRAPHQL_QUERY_PREFIX}{query}"));
    args
}

fn split_repo_name(name_with_owner: &str) -> Option<(&str, &str)> {
    let (owner, name) = name_with_owner.split_once(REPO_NAME_SEPARATOR)?;
    (!owner.is_empty() && !name.is_empty()).then_some((owner, name))
}

fn repo_overview_query(owner: &str, name: &str) -> String {
    REPO_OVERVIEW_QUERY
        .replace(PH_OWNER, owner)
        .replace(PH_NAME, name)
}

fn repo_overview_args(owner: &str, name: &str) -> Vec<String> {
    let query = repo_overview_query(owner, name);
    let mut args = cmd_args(CMD_API_GRAPHQL);
    args.push(FLAG_RAW_FIELD.to_string());
    args.push(format!("{GRAPHQL_QUERY_PREFIX}{query}"));
    args
}

fn actions_runs_args(name_with_owner: &str) -> Vec<String> {
    let endpoint = OVERVIEW_ACTIONS_ENDPOINT_FORMAT
        .replace(PH_REPO, name_with_owner)
        .replace(PH_PER_PAGE, &OVERVIEW_ACTIONS_PER_PAGE.to_string());
    let mut args = cmd_args(CMD_API);
    args.push(endpoint);
    args
}

// ── Process execution ──────────────────────────────────────────────────────

fn repo_cwd() -> PathBuf {
    crate::modules::git::client::repo_dir()
}

/// Remove ANSI CSI sequences and carriage returns, then trim.
fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ANSI_ESCAPE {
            if matches!(chars.peek(), Some(&next) if next == ANSI_CSI_INTRODUCER) {
                chars.next();
                for next in chars.by_ref() {
                    if (ANSI_CSI_FINAL_START..=ANSI_CSI_FINAL_END).contains(&next) {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out.trim().to_string()
}

fn extract_error_text(stderr: &str, stdout: &str) -> String {
    let err = strip_ansi(stderr);
    if !err.is_empty() {
        return err;
    }
    let out = strip_ansi(stdout);
    if out.is_empty() {
        ERR_GH_UNKNOWN.to_string()
    } else {
        out
    }
}

fn classify_failure(text: String) -> GhError {
    let lower = text.to_ascii_lowercase();
    if AUTH_ERROR_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        GhError::NotAuthenticated(text)
    } else {
        GhError::Failed(text)
    }
}

async fn run_gh_in(cwd: &Path, args: &[String]) -> Result<String, GhError> {
    let output = Command::new(GH_BIN)
        .current_dir(cwd)
        .args(args)
        .envs(GH_NON_INTERACTIVE_ENV.iter().copied())
        .stdin(Stdio::null())
        .output()
        .await;
    match output {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            Err(classify_failure(extract_error_text(&stderr, &stdout)))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(GhError::MissingCli),
        Err(err) => Err(GhError::Failed(format!("{ERR_GH_SPAWN}{err}"))),
    }
}

async fn run_gh(args: &[String]) -> Result<String, GhError> {
    run_gh_in(&repo_cwd(), args).await
}

// ── Parsers ────────────────────────────────────────────────────────────────

fn parse_json<T: DeserializeOwned>(out: &str) -> Result<T, GhError> {
    serde_json::from_str(out)
        .map_err(|err| GhError::Failed(format!("{ERR_PARSE_GITHUB_JSON}{err}")))
}

fn author_login(author: &Option<ActorDto>) -> String {
    author
        .as_ref()
        .map(ActorDto::login_or_unknown)
        .unwrap_or_else(|| FALLBACK_UNKNOWN_AUTHOR.to_string())
}

fn label_names(labels: Vec<LabelDto>) -> Vec<String> {
    labels
        .into_iter()
        .map(|label| label.name)
        .filter(|name| !name.is_empty())
        .collect()
}

fn assignee_logins(assignees: Vec<ActorDto>) -> Vec<String> {
    assignees
        .into_iter()
        .filter(|actor| !actor.login.is_empty())
        .map(|actor| actor.login)
        .collect()
}

fn comments(list: Vec<CommentDto>) -> Vec<GhComment> {
    list.into_iter()
        .map(|c| GhComment {
            author: author_login(&c.author),
            body: c.body,
            created_at: c.created_at,
        })
        .collect()
}

fn check_state_from(raw: &str) -> CheckState {
    let value = raw.to_ascii_lowercase();
    if CHECK_PASS_VALUES.contains(&value.as_str()) {
        CheckState::Success
    } else if CHECK_FAIL_VALUES.contains(&value.as_str()) {
        CheckState::Failure
    } else if CHECK_SKIP_VALUES.contains(&value.as_str()) {
        CheckState::Skipped
    } else {
        CheckState::Pending
    }
}

fn normalize_check(dto: CheckDto) -> GhCheck {
    let name = dto
        .name
        .filter(|name| !name.is_empty())
        .or_else(|| dto.context.filter(|context| !context.is_empty()))
        .unwrap_or_else(|| FALLBACK_EMPTY_NAME.to_string());
    let raw = dto
        .conclusion
        .filter(|value| !value.is_empty())
        .or_else(|| dto.state.filter(|value| !value.is_empty()))
        .or_else(|| dto.status.filter(|value| !value.is_empty()))
        .unwrap_or_default();
    let state = check_state_from(&raw);
    GhCheck {
        name,
        state,
        raw: raw.to_ascii_uppercase(),
    }
}

fn parse_repo(out: &str) -> Result<GhRepo, GhError> {
    let dto: RepoDto = parse_json(out)?;
    Ok(GhRepo {
        name_with_owner: dto.name_with_owner,
        url: dto.url,
        description: dto.description,
        default_branch: dto.default_branch_ref.map(|r| r.name).unwrap_or_default(),
        is_private: dto.is_private,
    })
}

fn pr_from_dto(dto: PrDto) -> GhPr {
    GhPr {
        number: dto.number,
        title: dto.title,
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        is_draft: dto.is_draft,
        head_ref: dto.head_ref_name,
        base_ref: dto.base_ref_name,
        review_decision: dto.review_decision.to_ascii_uppercase(),
        updated_at: dto.updated_at,
        url: dto.url,
        labels: label_names(dto.labels),
    }
}

fn parse_pulls(out: &str) -> Result<Vec<GhPr>, GhError> {
    let list: Vec<PrDto> = parse_json(out)?;
    Ok(list.into_iter().map(pr_from_dto).collect())
}

fn parse_pr_detail(out: &str) -> Result<GhPrDetail, GhError> {
    let dto: PrDetailDto = parse_json(out)?;
    Ok(GhPrDetail {
        number: dto.number,
        title: dto.title,
        body: dto.body.unwrap_or_default(),
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        is_draft: dto.is_draft,
        head_ref: dto.head_ref_name,
        base_ref: dto.base_ref_name,
        review_decision: dto.review_decision.to_ascii_uppercase(),
        mergeable: dto.mergeable.to_ascii_uppercase(),
        merge_state_status: dto.merge_state_status.to_ascii_uppercase(),
        additions: dto.additions,
        deletions: dto.deletions,
        changed_files: dto.changed_files,
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
        labels: label_names(dto.labels),
        assignees: assignee_logins(dto.assignees),
        checks: dto
            .status_check_rollup
            .into_iter()
            .map(normalize_check)
            .collect(),
        comments: comments(dto.comments),
    })
}

fn issue_from_dto(dto: IssueDto) -> GhIssue {
    GhIssue {
        number: dto.number,
        title: dto.title,
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        labels: label_names(dto.labels),
        assignees: assignee_logins(dto.assignees),
        updated_at: dto.updated_at,
        url: dto.url,
    }
}

fn parse_issues(out: &str) -> Result<Vec<GhIssue>, GhError> {
    let list: Vec<IssueDto> = parse_json(out)?;
    Ok(list.into_iter().map(issue_from_dto).collect())
}

fn parse_issue_detail(out: &str) -> Result<GhIssueDetail, GhError> {
    let dto: IssueDetailDto = parse_json(out)?;
    Ok(GhIssueDetail {
        number: dto.number,
        title: dto.title,
        body: dto.body.unwrap_or_default(),
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        labels: label_names(dto.labels),
        assignees: assignee_logins(dto.assignees),
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
        comments: comments(dto.comments),
    })
}

fn run_from_dto(dto: RunDto) -> GhRun {
    GhRun {
        id: dto.database_id,
        name: dto.name,
        display_title: dto.display_title,
        status: dto.status.to_ascii_lowercase(),
        conclusion: dto.conclusion.to_ascii_lowercase(),
        workflow_name: dto.workflow_name,
        head_branch: dto.head_branch,
        event: dto.event,
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
    }
}

fn parse_runs(out: &str) -> Result<Vec<GhRun>, GhError> {
    let list: Vec<RunDto> = parse_json(out)?;
    Ok(list.into_iter().map(run_from_dto).collect())
}

fn parse_run_detail(out: &str) -> Result<GhRunDetail, GhError> {
    let dto: RunDetailDto = parse_json(out)?;
    Ok(GhRunDetail {
        id: dto.database_id,
        name: dto.name,
        display_title: dto.display_title,
        status: dto.status.to_ascii_lowercase(),
        conclusion: dto.conclusion.to_ascii_lowercase(),
        workflow_name: dto.workflow_name,
        head_branch: dto.head_branch,
        head_sha: dto.head_sha.to_ascii_lowercase(),
        event: dto.event,
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
        jobs: dto
            .jobs
            .into_iter()
            .map(|job| GhJob {
                name: job.name,
                status: job.status.to_ascii_lowercase(),
                conclusion: job.conclusion.to_ascii_lowercase(),
                steps: job
                    .steps
                    .into_iter()
                    .map(|step| GhStep {
                        name: step.name,
                        status: step.status.to_ascii_lowercase(),
                        conclusion: step.conclusion.to_ascii_lowercase(),
                    })
                    .collect(),
            })
            .collect(),
    })
}

fn contribution_level_from(raw: &str, count: u32) -> u8 {
    match raw.to_ascii_uppercase().as_str() {
        CONTRIB_LEVEL_NONE => 0,
        CONTRIB_LEVEL_FIRST_QUARTILE => 1,
        CONTRIB_LEVEL_SECOND_QUARTILE => 2,
        CONTRIB_LEVEL_THIRD_QUARTILE => 3,
        CONTRIB_LEVEL_FOURTH_QUARTILE => 4,
        _ if count == 0 => 0,
        _ => 1,
    }
}

fn graphql_error(errors: &[GraphQlErrorDto]) -> Option<GhError> {
    if errors.is_empty() {
        return None;
    }
    let message = errors
        .iter()
        .map(|error| error.message.trim())
        .filter(|message| !message.is_empty())
        .collect::<Vec<_>>()
        .join(GRAPHQL_ERROR_JOIN);
    let message = if message.is_empty() {
        ERR_GH_UNKNOWN.to_string()
    } else {
        message
    };
    Some(classify_failure(message))
}

fn parse_repo_overview(out: &str) -> Result<GhRepoOverview, GhError> {
    let dto: RepoOverviewResponseDto = parse_json(out)?;
    if let Some(err) = graphql_error(&dto.errors) {
        return Err(err);
    }
    let Some(repo) = dto.data.and_then(|data| data.repository) else {
        return Err(GhError::Failed(ERR_OVERVIEW_MISSING_DATA.to_string()));
    };
    let open_pulls = repo
        .pull_requests
        .map(|counts| counts.total_count)
        .unwrap_or_default();
    let open_issues = repo
        .issues
        .map(|counts| counts.total_count)
        .unwrap_or_default();
    let last_merge = repo
        .merged
        .map(|connection| connection.nodes)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|node| {
            let merged_at = node.merged_at.filter(|value| !value.is_empty())?;
            Some(GhMergeInfo {
                number: node.number,
                title: node.title,
                merged_at,
            })
        })
        .max_by(|left, right| left.merged_at.cmp(&right.merged_at));
    Ok(GhRepoOverview {
        open_pulls,
        open_issues,
        last_merge,
        actions_total: 0,
        actions_success: 0,
    })
}

fn summarize_actions_runs(out: &str, now: DateTime<Utc>) -> Result<(u32, u32), GhError> {
    let dto: ActionsRunsResponseDto = parse_json(out)?;
    let cutoff = now - Duration::days(OVERVIEW_ACTIONS_WINDOW_DAYS);
    let mut total = 0u32;
    let mut success = 0u32;
    for run in dto.workflow_runs {
        let Ok(created) = DateTime::parse_from_rfc3339(&run.created_at) else {
            continue;
        };
        if created.with_timezone(&Utc) < cutoff {
            continue;
        }
        if run.status.to_ascii_lowercase() != RUN_STATUS_COMPLETED {
            continue;
        }
        let conclusion = run.conclusion.unwrap_or_default().to_ascii_lowercase();
        if conclusion == RUN_CONCLUSION_EMPTY
            || conclusion == RUN_CONCLUSION_SKIPPED
            || conclusion == RUN_CONCLUSION_NEUTRAL
        {
            continue;
        }
        total += 1;
        if conclusion == RUN_CONCLUSION_SUCCESS {
            success += 1;
        }
    }
    Ok((total, success))
}

fn parse_contributions(out: &str, year: i32) -> Result<GhContributionCalendar, GhError> {
    let dto: ContributionsResponseDto = parse_json(out)?;
    if let Some(err) = graphql_error(&dto.errors) {
        return Err(err);
    }
    let Some(viewer) = dto.data.and_then(|data| data.viewer) else {
        return Err(GhError::Failed(ERR_CONTRIB_MISSING_DATA.to_string()));
    };
    let Some(calendar) = viewer
        .contributions_collection
        .and_then(|collection| collection.contribution_calendar)
    else {
        return Err(GhError::Failed(ERR_CONTRIB_MISSING_DATA.to_string()));
    };
    let weeks = calendar
        .weeks
        .into_iter()
        .map(|week| GhContributionWeek {
            days: week
                .contribution_days
                .into_iter()
                .filter(|day| !day.date.is_empty())
                .map(|day| GhContributionDay {
                    date: day.date,
                    count: day.contribution_count,
                    level: contribution_level_from(&day.contribution_level, day.contribution_count),
                    weekday: day.weekday.min(6),
                })
                .collect(),
        })
        .collect();
    Ok(GhContributionCalendar {
        login: viewer.login,
        year,
        total: calendar.total_contributions,
        weeks,
    })
}

// ── High-level loaders ─────────────────────────────────────────────────────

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
