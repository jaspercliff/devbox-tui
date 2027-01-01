use serde::Deserialize;

use super::RUN_LOG_SHA_DISPLAY_CHARS;

use super::super::constants::*;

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
    pub(super) fn flag(self) -> &'static str {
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
pub(super) struct ActorDto {
    #[serde(default)]
    pub(super) login: String,
}

impl ActorDto {
    pub(super) fn login_or_unknown(&self) -> String {
        if self.login.is_empty() {
            FALLBACK_UNKNOWN_AUTHOR.to_string()
        } else {
            self.login.clone()
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct LabelDto {
    #[serde(default)]
    pub(super) name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommentDto {
    #[serde(default)]
    pub(super) author: Option<ActorDto>,
    #[serde(default)]
    pub(super) body: String,
    #[serde(default)]
    pub(super) created_at: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct RepoDto {
    pub(super) name_with_owner: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) description: String,
    #[serde(default)]
    pub(super) default_branch_ref: Option<RefDto>,
    #[serde(default)]
    pub(super) is_private: bool,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct RefDto {
    #[serde(default)]
    pub(super) name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct PrDto {
    pub(super) number: u64,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) author: Option<ActorDto>,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) is_draft: bool,
    #[serde(default)]
    pub(super) head_ref_name: String,
    #[serde(default)]
    pub(super) base_ref_name: String,
    #[serde(default)]
    pub(super) review_decision: String,
    #[serde(default)]
    pub(super) updated_at: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) labels: Vec<LabelDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct PrDetailDto {
    pub(super) number: u64,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) body: Option<String>,
    #[serde(default)]
    pub(super) author: Option<ActorDto>,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) is_draft: bool,
    #[serde(default)]
    pub(super) head_ref_name: String,
    #[serde(default)]
    pub(super) base_ref_name: String,
    #[serde(default)]
    pub(super) review_decision: String,
    #[serde(default)]
    pub(super) mergeable: String,
    #[serde(default)]
    pub(super) merge_state_status: String,
    #[serde(default)]
    pub(super) additions: u64,
    #[serde(default)]
    pub(super) deletions: u64,
    #[serde(default)]
    pub(super) changed_files: u64,
    #[serde(default)]
    pub(super) created_at: String,
    #[serde(default)]
    pub(super) updated_at: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) labels: Vec<LabelDto>,
    #[serde(default)]
    pub(super) assignees: Vec<ActorDto>,
    #[serde(default)]
    pub(super) status_check_rollup: Vec<CheckDto>,
    #[serde(default)]
    pub(super) comments: Vec<CommentDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct CheckDto {
    #[serde(default)]
    pub(super) name: Option<String>,
    #[serde(default)]
    pub(super) context: Option<String>,
    #[serde(default)]
    pub(super) status: Option<String>,
    #[serde(default)]
    pub(super) conclusion: Option<String>,
    #[serde(default)]
    pub(super) state: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueDto {
    pub(super) number: u64,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) author: Option<ActorDto>,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) labels: Vec<LabelDto>,
    #[serde(default)]
    pub(super) assignees: Vec<ActorDto>,
    #[serde(default)]
    pub(super) updated_at: String,
    #[serde(default)]
    pub(super) url: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct IssueDetailDto {
    pub(super) number: u64,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) body: Option<String>,
    #[serde(default)]
    pub(super) author: Option<ActorDto>,
    #[serde(default)]
    pub(super) state: String,
    #[serde(default)]
    pub(super) labels: Vec<LabelDto>,
    #[serde(default)]
    pub(super) assignees: Vec<ActorDto>,
    #[serde(default)]
    pub(super) created_at: String,
    #[serde(default)]
    pub(super) updated_at: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) comments: Vec<CommentDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct RunDto {
    pub(super) database_id: u64,
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) display_title: String,
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) conclusion: String,
    #[serde(default)]
    pub(super) workflow_name: String,
    #[serde(default)]
    pub(super) head_branch: String,
    #[serde(default)]
    pub(super) event: String,
    #[serde(default)]
    pub(super) created_at: String,
    #[serde(default)]
    pub(super) updated_at: String,
    #[serde(default)]
    pub(super) url: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct RunDetailDto {
    pub(super) database_id: u64,
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) display_title: String,
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) conclusion: String,
    #[serde(default)]
    pub(super) workflow_name: String,
    #[serde(default)]
    pub(super) head_branch: String,
    #[serde(default)]
    pub(super) head_sha: String,
    #[serde(default)]
    pub(super) event: String,
    #[serde(default)]
    pub(super) created_at: String,
    #[serde(default)]
    pub(super) updated_at: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) jobs: Vec<JobDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct JobDto {
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) conclusion: String,
    #[serde(default)]
    pub(super) steps: Vec<StepDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct StepDto {
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) conclusion: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContributionsResponseDto {
    #[serde(default)]
    pub(super) data: Option<ContributionsDataDto>,
    #[serde(default)]
    pub(super) errors: Vec<GraphQlErrorDto>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct GraphQlErrorDto {
    #[serde(default)]
    pub(super) message: String,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct ContributionsDataDto {
    #[serde(default)]
    pub(super) viewer: Option<ContributionsViewerDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContributionsViewerDto {
    #[serde(default)]
    pub(super) login: String,
    #[serde(default)]
    pub(super) contributions_collection: Option<ContributionsCollectionDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContributionsCollectionDto {
    #[serde(default)]
    pub(super) contribution_calendar: Option<ContributionCalendarDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContributionCalendarDto {
    #[serde(default)]
    pub(super) total_contributions: u32,
    #[serde(default)]
    pub(super) weeks: Vec<ContributionWeekDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContributionWeekDto {
    #[serde(default)]
    pub(super) contribution_days: Vec<ContributionDayDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct ContributionDayDto {
    #[serde(default)]
    pub(super) contribution_count: u32,
    #[serde(default)]
    pub(super) date: String,
    #[serde(default)]
    pub(super) weekday: u8,
    #[serde(default)]
    pub(super) contribution_level: String,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct RepoOverviewResponseDto {
    #[serde(default)]
    pub(super) data: Option<RepoOverviewDataDto>,
    #[serde(default)]
    pub(super) errors: Vec<GraphQlErrorDto>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct RepoOverviewDataDto {
    #[serde(default)]
    pub(super) repository: Option<RepoOverviewRepositoryDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct RepoOverviewRepositoryDto {
    #[serde(default)]
    pub(super) pull_requests: Option<TotalCountDto>,
    #[serde(default)]
    pub(super) issues: Option<TotalCountDto>,
    #[serde(default)]
    pub(super) merged: Option<MergedPullConnectionDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct TotalCountDto {
    #[serde(default)]
    pub(super) total_count: u64,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct MergedPullConnectionDto {
    #[serde(default)]
    pub(super) nodes: Vec<MergedPullNodeDto>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub(super) struct MergedPullNodeDto {
    #[serde(default)]
    pub(super) number: u64,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) merged_at: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct ActionsRunsResponseDto {
    #[serde(default)]
    pub(super) workflow_runs: Vec<ActionRunDto>,
}

#[derive(Debug, Deserialize, Default)]
pub(super) struct ActionRunDto {
    #[serde(default)]
    pub(super) status: String,
    #[serde(default)]
    pub(super) conclusion: Option<String>,
    #[serde(default)]
    pub(super) created_at: String,
}
