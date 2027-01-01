use std::path::PathBuf;

use chrono::Datelike;
use ratatui::widgets::ListState;
use tui_textarea::TextArea;

use crate::external_edit::ExternalEdit;

use super::client::{
    GhContributionCalendar, GhError, GhIssue, GhIssueDetail, GhPr, GhPrDetail, GhRepo,
    GhRepoOverview, GhRun, GhRunDetail, IssueFilter, PullFilter,
};
use super::constants::*;

/// Default height used before the detail pane has been rendered once.
pub const DEFAULT_DETAIL_VIEWPORT_ROWS: u16 = 10;

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(crate) mod click_kind {
    pub const SUB_TAB: u16 = 1; // a = view index
    pub const PANE: u16 = 2; // a = 0 list, 1 detail
    pub const ROW: u16 = 3; // a = row index in the active list
    pub const CONTRIB_YEAR: u16 = 4; // a = index in the year list
    pub const CONTRIB_CELL: u16 = 5; // a = week index, b = weekday (0 = Sunday)
    pub const PANE_LIST: u16 = 0;
    pub const PANE_DETAIL: u16 = 1;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitHubTab {
    #[default]
    Summary,
    Pulls,
    Issues,
    Actions,
}

impl GitHubTab {
    pub const ALL: [GitHubTab; 4] = [
        GitHubTab::Summary,
        GitHubTab::Pulls,
        GitHubTab::Issues,
        GitHubTab::Actions,
    ];

    pub fn index(self) -> u16 {
        match self {
            GitHubTab::Summary => 0,
            GitHubTab::Pulls => 1,
            GitHubTab::Issues => 2,
            GitHubTab::Actions => 3,
        }
    }

    pub fn from_index(index: u16) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() as usize + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let len = Self::ALL.len();
        Self::ALL[(self.index() as usize + len - 1) % len]
    }

    pub fn label(self) -> &'static str {
        match self {
            GitHubTab::Summary => TAB_LABEL_SUMMARY,
            GitHubTab::Pulls => TAB_LABEL_PULLS,
            GitHubTab::Issues => TAB_LABEL_ISSUES,
            GitHubTab::Actions => TAB_LABEL_ACTIONS,
        }
    }

    pub fn view_lower(self) -> &'static str {
        match self {
            GitHubTab::Summary => VIEW_SUMMARY_LOWER,
            GitHubTab::Pulls => VIEW_PULLS_LOWER,
            GitHubTab::Issues => VIEW_ISSUES_LOWER,
            GitHubTab::Actions => VIEW_RUNS_LOWER,
        }
    }

    pub fn session_key(self) -> &'static str {
        match self {
            GitHubTab::Summary => SESSION_TAB_SUMMARY,
            GitHubTab::Pulls => SESSION_TAB_PULLS,
            GitHubTab::Issues => SESSION_TAB_ISSUES,
            GitHubTab::Actions => SESSION_TAB_ACTIONS,
        }
    }

    pub fn from_session(value: &str) -> Option<Self> {
        match value {
            SESSION_TAB_SUMMARY | SESSION_TAB_CONTRIBUTIONS_LEGACY => Some(GitHubTab::Summary),
            SESSION_TAB_PULLS => Some(GitHubTab::Pulls),
            SESSION_TAB_ISSUES => Some(GitHubTab::Issues),
            SESSION_TAB_ACTIONS => Some(GitHubTab::Actions),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitHubFocus {
    #[default]
    List,
    Detail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubDetail {
    Pull(GhPrDetail),
    Issue(GhIssueDetail),
    Run(GhRunDetail),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewIssueField {
    Title,
    Body,
}

pub enum GitHubInput {
    CommentIssue {
        number: u64,
        editor: TextArea<'static>,
    },
    NewIssue {
        title: String,
        body: TextArea<'static>,
        focus: NewIssueField,
    },
}

/// Multi-line text area of the active input modal that can be handed off to
/// the external editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubEditTarget {
    CommentBody,
    IssueBody,
}

impl GitHubEditTarget {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::CommentBody => EDIT_FILE_COMMENT_BODY,
            Self::IssueBody => EDIT_FILE_ISSUE_BODY,
        }
    }

    pub fn updated_message(self) -> &'static str {
        match self {
            Self::CommentBody => MSG_COMMENT_UPDATED,
            Self::IssueBody => MSG_ISSUE_BODY_UPDATED,
        }
    }
}

pub struct GitHubExternalEdit {
    pub target: GitHubEditTarget,
    pub edit: ExternalEdit,
}

impl GitHubExternalEdit {
    pub fn new(target: GitHubEditTarget, edit: ExternalEdit) -> Self {
        Self { target, edit }
    }
}

fn text_area(placeholder: &str) -> TextArea<'static> {
    text_area_with(placeholder, "")
}

/// Build a text area prefilled with `content` (empty content keeps one empty
/// line so the placeholder stays visible).
pub(super) fn text_area_with(placeholder: &str, content: &str) -> TextArea<'static> {
    let lines: Vec<String> = if content.is_empty() {
        vec![String::new()]
    } else {
        content.split('\n').map(str::to_string).collect()
    };
    let mut area = TextArea::new(lines);
    area.set_placeholder_text(placeholder);
    area
}

impl GitHubInput {
    pub fn comment(number: u64) -> Self {
        GitHubInput::CommentIssue {
            number,
            editor: text_area(COMMENT_PLACEHOLDER),
        }
    }

    pub fn new_issue() -> Self {
        GitHubInput::NewIssue {
            title: String::new(),
            body: text_area(NEW_ISSUE_BODY_PLACEHOLDER),
            focus: NewIssueField::Title,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubConfirm {
    MergePr { number: u64, title: String },
    ClosePr { number: u64, title: String },
    CloseIssue { number: u64, title: String },
    RerunRun { run_id: u64, title: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubErrorModal {
    pub title: String,
    pub message: String,
}

impl GitHubErrorModal {
    pub fn new(message: String) -> Self {
        Self {
            title: ERROR_MODAL_TITLE.to_string(),
            message,
        }
    }
}

pub struct GitHubLogViewer {
    pub run_id: u64,
    pub title: String,
    pub text: String,
    pub error: Option<String>,
    pub loading: bool,
    pub scroll: u16,
    pub viewport_rows: u16,
    pub max_scroll: u16,
    pub seq: u64,
    pub pending_g: bool,
}

impl GitHubLogViewer {
    pub fn new(run_id: u64, seq: u64) -> Self {
        Self {
            run_id,
            title: LOG_VIEWER_TITLE.replace(PH_ID, &run_id.to_string()),
            text: String::new(),
            error: None,
            loading: true,
            scroll: 0,
            viewport_rows: DEFAULT_DETAIL_VIEWPORT_ROWS,
            max_scroll: 0,
            seq,
            pending_g: false,
        }
    }
}

pub struct GitHubModule {
    pub sub_tab: GitHubTab,
    pub focus: GitHubFocus,
    pub repo: Option<GhRepo>,
    pub fatal: Option<GhError>,
    pub started: bool,
    pub loaded_cwd: Option<PathBuf>,
    pub bootstrap_seq: u64,

    pub pull_filter: PullFilter,
    pub issue_filter: IssueFilter,
    pub pulls: Vec<GhPr>,
    pub issues: Vec<GhIssue>,
    pub runs: Vec<GhRun>,
    pub pull_state: ListState,
    pub issue_state: ListState,
    pub run_state: ListState,

    pub list_loading: bool,
    pub list_seq: u64,
    pub list_error: Option<String>,

    pub detail: Option<GitHubDetail>,
    pub detail_loading: bool,
    pub detail_seq: u64,
    pub detail_error: Option<String>,
    pub detail_scroll: u16,
    pub detail_viewport_rows: u16,
    pub detail_max_scroll: u16,

    pub confirm: Option<GitHubConfirm>,
    pub input: Option<GitHubInput>,
    /// Draft currently open in the external editor, if any.
    pub external_edit: Option<GitHubExternalEdit>,
    pub error_modal: Option<GitHubErrorModal>,
    pub log_viewer: Option<GitHubLogViewer>,
    /// Streaming AI issue / PR summary viewer (`a` / `:ai`).
    pub ai_viewer: Option<crate::modules::ai::AiViewer>,
    /// Monotonic AI request id; older chunks are discarded.
    pub ai_seq: u64,

    pub contrib_year: i32,
    pub contrib_years: Vec<i32>,
    pub contributions: Option<GhContributionCalendar>,
    pub contrib_loading: bool,
    pub contrib_error: Option<String>,
    pub contrib_seq: u64,
    pub contrib_selected: Option<String>,

    pub overview: Option<GhRepoOverview>,
    pub overview_loading: bool,
    pub overview_error: Option<String>,
    pub overview_seq: u64,

    pub pending: usize,
    pub spinner_frame: usize,
    pub pending_g: bool,
    pub log_seq: u64,
}

impl Default for GitHubModule {
    fn default() -> Self {
        Self::new()
    }
}

impl GitHubModule {
    pub fn new() -> Self {
        let current_year = chrono::Local::now().year();
        let contrib_years = (0..CONTRIB_YEAR_COUNT)
            .map(|offset| current_year - offset as i32)
            .collect();
        Self {
            sub_tab: GitHubTab::default(),
            focus: GitHubFocus::default(),
            repo: None,
            fatal: None,
            started: false,
            loaded_cwd: None,
            bootstrap_seq: 0,
            pull_filter: PullFilter::default(),
            issue_filter: IssueFilter::default(),
            pulls: Vec::new(),
            issues: Vec::new(),
            runs: Vec::new(),
            pull_state: ListState::default(),
            issue_state: ListState::default(),
            run_state: ListState::default(),
            list_loading: false,
            list_seq: 0,
            list_error: None,
            detail: None,
            detail_loading: false,
            detail_seq: 0,
            detail_error: None,
            detail_scroll: 0,
            detail_viewport_rows: DEFAULT_DETAIL_VIEWPORT_ROWS,
            detail_max_scroll: 0,
            confirm: None,
            input: None,
            external_edit: None,
            error_modal: None,
            log_viewer: None,
            ai_viewer: None,
            ai_seq: 0,
            contrib_year: current_year,
            contrib_years,
            contributions: None,
            contrib_loading: false,
            contrib_error: None,
            contrib_seq: 0,
            contrib_selected: None,
            overview: None,
            overview_loading: false,
            overview_error: None,
            overview_seq: 0,
            pending: 0,
            spinner_frame: 0,
            pending_g: false,
            log_seq: 0,
        }
    }

    pub fn restore_session(
        &mut self,
        sub_tab: Option<&str>,
        pull_filter: Option<&str>,
        issue_filter: Option<&str>,
    ) {
        if let Some(tab) = sub_tab.and_then(GitHubTab::from_session) {
            self.sub_tab = tab;
        }
        if let Some(filter) = pull_filter.and_then(PullFilter::from_session) {
            self.pull_filter = filter;
        }
        if let Some(filter) = issue_filter.and_then(IssueFilter::from_session) {
            self.issue_filter = filter;
        }
    }

    pub fn session_tab_key(&self) -> &'static str {
        self.sub_tab.session_key()
    }

    pub fn session_pull_filter_key(&self) -> &'static str {
        self.pull_filter.session_key()
    }

    pub fn session_issue_filter_key(&self) -> &'static str {
        self.issue_filter.session_key()
    }

    pub fn list_state(&self) -> &ListState {
        match self.sub_tab {
            GitHubTab::Pulls => &self.pull_state,
            GitHubTab::Issues => &self.issue_state,
            GitHubTab::Actions => &self.run_state,
            GitHubTab::Summary => &self.pull_state,
        }
    }

    pub fn list_state_mut(&mut self) -> &mut ListState {
        match self.sub_tab {
            GitHubTab::Pulls => &mut self.pull_state,
            GitHubTab::Issues => &mut self.issue_state,
            GitHubTab::Actions => &mut self.run_state,
            GitHubTab::Summary => &mut self.pull_state,
        }
    }

    pub fn list_len(&self) -> usize {
        match self.sub_tab {
            GitHubTab::Pulls => self.pulls.len(),
            GitHubTab::Issues => self.issues.len(),
            GitHubTab::Actions => self.runs.len(),
            GitHubTab::Summary => 0,
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        let idx = self.list_state().selected()?;
        (idx < self.list_len()).then_some(idx)
    }

    pub fn selected_key(&self) -> Option<u64> {
        let idx = self.selected_index()?;
        match self.sub_tab {
            GitHubTab::Pulls => self.pulls.get(idx).map(|pr| pr.number),
            GitHubTab::Issues => self.issues.get(idx).map(|issue| issue.number),
            GitHubTab::Actions => self.runs.get(idx).map(|run| run.id),
            GitHubTab::Summary => None,
        }
    }

    /// Number of items shown in the active view's list.
    pub fn active_count(&self) -> usize {
        match self.sub_tab {
            GitHubTab::Summary => self
                .contributions
                .as_ref()
                .map(|c| c.total as usize)
                .unwrap_or(0),
            _ => self.list_len(),
        }
    }
}
