use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use super::super::client::{
    CheckState, CheckSummary, GhCheck, GhComment, GhIssueDetail, GhJob, GhPrDetail, GhRunDetail,
};
use super::super::constants::*;
use super::super::state::{GitHubDetail, GitHubFocus, GitHubModule};
use super::text::{max_scroll_for, sanitize_block, sanitize_inline};
use crate::click::{self, Click};
use crate::theme;

fn dash(value: &str) -> String {
    let trimmed = sanitize_inline(value);
    if trimmed.is_empty() {
        DETAIL_EMPTY_VALUE.to_string()
    } else {
        trimmed
    }
}

fn field_line(text: String) -> Line<'static> {
    Line::from(Span::styled(text, Style::default().fg(theme::fg())))
}

fn muted_line(text: String) -> Line<'static> {
    Line::from(Span::styled(
        text,
        Style::default()
            .fg(theme::fg_muted())
            .add_modifier(Modifier::ITALIC),
    ))
}

fn section_title(text: String) -> Line<'static> {
    Line::from(Span::styled(
        text,
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    ))
}

fn divider_line() -> Line<'static> {
    Line::from(Span::styled(
        DETAIL_DIVIDER.to_string(),
        Style::default().fg(theme::border_inactive()),
    ))
}

/// (icon, label, color) for the combined status/conclusion of a job, step or run.
pub(super) fn run_state_visual(
    status: &str,
    conclusion: &str,
) -> (&'static str, &'static str, Color) {
    if status.eq_ignore_ascii_case(RUN_STATUS_COMPLETED) {
        if conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_SUCCESS) {
            (ICON_MERGED, STATE_LABEL_SUCCESS, theme::green())
        } else if conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_FAILURE)
            || conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_TIMED_OUT)
            || conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_STARTUP_FAILURE)
            || conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_ACTION_REQUIRED)
        {
            (ICON_FAILURE, STATE_LABEL_FAILURE, theme::red())
        } else if conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_SKIPPED)
            || conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_NEUTRAL)
        {
            (ICON_SKIPPED, STATE_LABEL_SKIPPED, theme::fg_muted())
        } else if conclusion.eq_ignore_ascii_case(RUN_CONCLUSION_CANCELLED) {
            (ICON_SKIPPED, STATE_LABEL_CANCELLED, theme::fg_muted())
        } else {
            (ICON_OPEN, STATE_LABEL_COMPLETED, theme::fg())
        }
    } else {
        (ICON_PENDING, STATE_LABEL_PENDING, theme::yellow())
    }
}

fn check_visual(state: CheckState) -> (&'static str, Color) {
    match state {
        CheckState::Success => (ICON_CHECK_PASS, theme::green()),
        CheckState::Failure => (ICON_CHECK_FAIL, theme::red()),
        CheckState::Pending => (ICON_PENDING, theme::yellow()),
        CheckState::Skipped => (ICON_SKIPPED, theme::fg_muted()),
    }
}

fn push_text_block(lines: &mut Vec<Line<'static>>, text: &str, empty_message: Option<&str>) {
    let block = sanitize_block(text);
    let has_content = block.iter().any(|line| !line.trim().is_empty());
    if !has_content {
        if let Some(message) = empty_message {
            lines.push(muted_line(message.to_string()));
        }
        return;
    }
    for line in block.iter().take(DETAIL_MAX_BODY_LINES) {
        lines.push(Line::from(Span::styled(
            line.clone(),
            Style::default().fg(theme::fg()),
        )));
    }
    if block.len() > DETAIL_MAX_BODY_LINES {
        lines.push(muted_line(DETAIL_TRUNCATED_SUFFIX.to_string()));
    }
}

fn push_checks(lines: &mut Vec<Line<'static>>, checks: &[GhCheck]) {
    if checks.is_empty() {
        return;
    }
    let summary = CheckSummary::from_checks(checks);
    let (_, color) = check_visual(summary.overall());
    lines.push(Line::from(Span::styled(
        DETAIL_CHECKS_SUMMARY_FORMAT
            .replace(PH_PASSED, &summary.passed.to_string())
            .replace(PH_FAILED, &summary.failed.to_string())
            .replace(PH_PENDING, &summary.pending.to_string())
            .replace(PH_SKIPPED, &summary.skipped.to_string()),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )));
    for check in checks.iter().take(DETAIL_MAX_CHECK_LINES) {
        let (icon, color) = check_visual(check.state);
        let mut spans = vec![
            Span::styled(
                format!("  {icon} "),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                sanitize_inline(&check.name),
                Style::default().fg(theme::fg()),
            ),
        ];
        if !check.raw.is_empty() {
            spans.push(Span::styled(
                format!("  {}", check.raw),
                Style::default().fg(theme::fg_muted()),
            ));
        }
        lines.push(Line::from(spans));
    }
    if checks.len() > DETAIL_MAX_CHECK_LINES {
        lines.push(muted_line(DETAIL_CHECK_MORE_FORMAT.replace(
            PH_COUNT,
            &(checks.len() - DETAIL_MAX_CHECK_LINES).to_string(),
        )));
    }
}

fn push_comments(lines: &mut Vec<Line<'static>>, comments: &[GhComment]) {
    lines.push(divider_line());
    lines.push(section_title(
        DETAIL_SECTION_COMMENTS.replace(PH_COUNT, &comments.len().to_string()),
    ));
    if comments.is_empty() {
        lines.push(muted_line(DETAIL_EMPTY_COMMENTS.to_string()));
        return;
    }
    let hidden = comments.len().saturating_sub(DETAIL_MAX_COMMENTS);
    if hidden > 0 {
        lines.push(muted_line(
            DETAIL_COMMENTS_MORE_FORMAT.replace(PH_COUNT, &hidden.to_string()),
        ));
    }
    for (index, comment) in comments[hidden..].iter().enumerate() {
        if index > 0 {
            lines.push(Line::from(""));
        }
        lines.push(Line::from(Span::styled(
            DETAIL_COMMENT_HEADER_FORMAT
                .replace(PH_AUTHOR, &sanitize_inline(&comment.author))
                .replace(PH_CREATED, &sanitize_inline(&comment.created_at)),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        )));
        push_text_block(lines, &comment.body, None);
    }
}

pub(super) fn pull_state_visual(
    state: &str,
    is_draft: bool,
) -> (&'static str, &'static str, Color) {
    if state.eq_ignore_ascii_case(PR_STATE_MERGED) {
        (ICON_MERGED, STATE_LABEL_MERGED, theme::magenta())
    } else if state.eq_ignore_ascii_case(PR_STATE_CLOSED) {
        (ICON_FAILURE, STATE_LABEL_CLOSED, theme::red())
    } else if is_draft {
        (ICON_DRAFT, STATE_LABEL_DRAFT, theme::yellow())
    } else {
        (ICON_OPEN, STATE_LABEL_OPEN, theme::green())
    }
}

pub(super) fn issue_state_visual(state: &str) -> (&'static str, &'static str, Color) {
    if state.eq_ignore_ascii_case(PR_STATE_CLOSED) {
        (ICON_MERGED, STATE_LABEL_CLOSED, theme::magenta())
    } else {
        (ICON_OPEN, STATE_LABEL_OPEN, theme::green())
    }
}

fn pull_lines(pr: &GhPrDetail) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        format!("{HASH_PREFIX} {} {}", pr.number, sanitize_inline(&pr.title)),
        Style::default()
            .fg(theme::fg())
            .add_modifier(Modifier::BOLD),
    )));
    let (icon, label, color) = pull_state_visual(&pr.state, pr.is_draft);
    lines.push(Line::from(vec![
        Span::styled(
            format!("{icon} {label}"),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  {}",
                DETAIL_AUTHOR_FORMAT.replace(PH_AUTHOR, &sanitize_inline(&pr.author))
            ),
            Style::default().fg(theme::fg_muted()),
        ),
    ]));
    lines.push(field_line(
        DETAIL_BRANCH_FORMAT
            .replace(PH_HEAD, &dash(&pr.head_ref))
            .replace(PH_BASE, &dash(&pr.base_ref)),
    ));
    lines.push(field_line(
        DETAIL_REVIEW_FORMAT
            .replace(PH_REVIEW, &dash(&pr.review_decision))
            .replace(PH_MERGEABLE, &dash(&pr.mergeable))
            .replace(PH_MERGE_STATE, &dash(&pr.merge_state_status)),
    ));
    lines.push(field_line(
        DETAIL_CHANGES_FORMAT
            .replace(PH_ADDITIONS, &pr.additions.to_string())
            .replace(PH_DELETIONS, &pr.deletions.to_string())
            .replace(PH_FILES, &pr.changed_files.to_string()),
    ));
    if !pr.labels.is_empty() {
        lines.push(field_line(
            DETAIL_LABELS_FORMAT.replace(PH_LABELS, &sanitize_inline(&pr.labels.join(", "))),
        ));
    }
    if !pr.assignees.is_empty() {
        lines.push(field_line(
            DETAIL_ASSIGNEES_FORMAT
                .replace(PH_ASSIGNEES, &sanitize_inline(&pr.assignees.join(", "))),
        ));
    }
    lines.push(field_line(
        DETAIL_DATES_FORMAT
            .replace(PH_UPDATED, &dash(&pr.updated_at))
            .replace(PH_CREATED, &dash(&pr.created_at)),
    ));
    lines.push(field_line(
        DETAIL_URL_FORMAT.replace(PH_URL, &dash(&pr.url)),
    ));
    push_checks(&mut lines, &pr.checks);
    lines.push(divider_line());
    lines.push(section_title(DETAIL_SECTION_BODY.to_string()));
    push_text_block(&mut lines, &pr.body, Some(DETAIL_EMPTY_BODY));
    push_comments(&mut lines, &pr.comments);
    lines
}

fn issue_lines(issue: &GhIssueDetail) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        format!(
            "{HASH_PREFIX} {} {}",
            issue.number,
            sanitize_inline(&issue.title)
        ),
        Style::default()
            .fg(theme::fg())
            .add_modifier(Modifier::BOLD),
    )));
    let (icon, label, color) = issue_state_visual(&issue.state);
    lines.push(Line::from(vec![
        Span::styled(
            format!("{icon} {label}"),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  {}",
                DETAIL_AUTHOR_FORMAT.replace(PH_AUTHOR, &sanitize_inline(&issue.author))
            ),
            Style::default().fg(theme::fg_muted()),
        ),
    ]));
    if !issue.assignees.is_empty() {
        lines.push(field_line(DETAIL_ASSIGNEES_FORMAT.replace(
            PH_ASSIGNEES,
            &sanitize_inline(&issue.assignees.join(", ")),
        )));
    }
    if !issue.labels.is_empty() {
        lines.push(field_line(
            DETAIL_LABELS_FORMAT.replace(PH_LABELS, &sanitize_inline(&issue.labels.join(", "))),
        ));
    }
    lines.push(field_line(
        DETAIL_DATES_FORMAT
            .replace(PH_UPDATED, &dash(&issue.updated_at))
            .replace(PH_CREATED, &dash(&issue.created_at)),
    ));
    lines.push(field_line(
        DETAIL_URL_FORMAT.replace(PH_URL, &dash(&issue.url)),
    ));
    lines.push(divider_line());
    lines.push(section_title(DETAIL_SECTION_BODY.to_string()));
    push_text_block(&mut lines, &issue.body, Some(DETAIL_EMPTY_BODY));
    push_comments(&mut lines, &issue.comments);
    lines
}

fn push_jobs(lines: &mut Vec<Line<'static>>, jobs: &[GhJob]) {
    lines.push(divider_line());
    lines.push(section_title(
        DETAIL_SECTION_JOBS.replace(PH_COUNT, &jobs.len().to_string()),
    ));
    if jobs.is_empty() {
        lines.push(muted_line(DETAIL_EMPTY_JOBS.to_string()));
        return;
    }
    for job in jobs.iter().take(DETAIL_MAX_JOBS) {
        let (icon, state_label, color) = run_state_visual(&job.status, &job.conclusion);
        lines.push(Line::from(vec![
            Span::styled(format!("{icon} "), Style::default().fg(color)),
            Span::styled(
                sanitize_inline(&job.name),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {state_label}"), Style::default().fg(color)),
        ]));
        for step in &job.steps {
            let (step_icon, step_state, step_color) =
                run_state_visual(&step.status, &step.conclusion);
            lines.push(Line::from(vec![
                Span::styled(format!("    {step_icon} "), Style::default().fg(step_color)),
                Span::styled(
                    sanitize_inline(&step.name),
                    Style::default().fg(theme::fg_muted()),
                ),
                Span::styled(format!("  {step_state}"), Style::default().fg(step_color)),
            ]));
        }
    }
    if jobs.len() > DETAIL_MAX_JOBS {
        lines.push(muted_line(
            DETAIL_JOBS_MORE_FORMAT.replace(PH_COUNT, &(jobs.len() - DETAIL_MAX_JOBS).to_string()),
        ));
    }
}

fn run_lines(run: &GhRunDetail) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let title_text = if run.display_title.trim().is_empty() {
        sanitize_inline(&run.name)
    } else {
        sanitize_inline(&run.display_title)
    };
    lines.push(Line::from(Span::styled(
        format!("{HASH_PREFIX}{} {title_text}", run.id),
        Style::default()
            .fg(theme::fg())
            .add_modifier(Modifier::BOLD),
    )));
    let (icon, state_label, color) = run_state_visual(&run.status, &run.conclusion);
    let mut state_spans = vec![Span::styled(
        format!("{icon} {state_label}"),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )];
    if !run.workflow_name.trim().is_empty() {
        state_spans.push(Span::styled(
            format!(
                "  {}",
                DETAIL_WORKFLOW_FORMAT.replace(PH_WORKFLOW, &sanitize_inline(&run.workflow_name))
            ),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    lines.push(Line::from(state_spans));
    lines.push(field_line(
        DETAIL_RUN_META_FORMAT
            .replace(PH_BRANCH, &dash(&run.head_branch))
            .replace(PH_EVENT, &dash(&run.event))
            .replace(PH_SHA, &dash(&run.short_sha())),
    ));
    lines.push(field_line(
        DETAIL_DATES_FORMAT
            .replace(PH_UPDATED, &dash(&run.updated_at))
            .replace(PH_CREATED, &dash(&run.created_at)),
    ));
    lines.push(field_line(
        DETAIL_URL_FORMAT.replace(PH_URL, &dash(&run.url)),
    ));
    push_jobs(&mut lines, &run.jobs);
    lines.push(Line::from(""));
    lines.push(muted_line(DETAIL_HINT_LOGS.to_string()));
    lines
}

fn status_lines(module: &GitHubModule) -> Vec<Line<'static>> {
    if module.detail_loading {
        let spinner = SPINNER_FRAMES[module.spinner_frame % SPINNER_FRAMES.len()];
        return vec![Line::from(Span::styled(
            format!(" {spinner} {}", MSG_DETAIL_LOADING.trim_start()),
            Style::default().fg(theme::yellow()),
        ))];
    }
    if let Some(err) = &module.detail_error {
        return vec![Line::from(Span::styled(
            format!(" {err}"),
            Style::default().fg(theme::red()),
        ))];
    }
    vec![muted_line(format!(" {MSG_SELECT_ITEM}"))]
}

fn build_detail_lines(module: &GitHubModule) -> Vec<Line<'static>> {
    match &module.detail {
        Some(GitHubDetail::Pull(pr)) => pull_lines(pr),
        Some(GitHubDetail::Issue(issue)) => issue_lines(issue),
        Some(GitHubDetail::Run(run)) => run_lines(run),
        None => status_lines(module),
    }
}

fn detail_title(module: &GitHubModule) -> String {
    match &module.detail {
        Some(GitHubDetail::Pull(pr)) => {
            DETAIL_TITLE_PULL.replace(PH_NUMBER, &pr.number.to_string())
        }
        Some(GitHubDetail::Issue(issue)) => {
            DETAIL_TITLE_ISSUE.replace(PH_NUMBER, &issue.number.to_string())
        }
        Some(GitHubDetail::Run(run)) => DETAIL_TITLE_RUN.replace(PH_ID, &run.id.to_string()),
        None => PANE_TITLE_DETAIL.to_string(),
    }
}

pub(super) fn render_detail_pane(module: &mut GitHubModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitHubFocus::Detail;
    let block = theme::panel_block(active).title(Line::from(Span::styled(
        detail_title(module),
        Style::default()
            .fg(theme::magenta())
            .add_modifier(Modifier::BOLD),
    )));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    click::add(
        area,
        Click::Module(
            super::super::state::click_kind::PANE,
            super::super::state::click_kind::PANE_DETAIL,
            0,
        ),
    );

    let lines = build_detail_lines(module);
    module.detail_viewport_rows = inner.height.max(1);
    let max_scroll = max_scroll_for(&lines, inner.width, inner.height);
    module.detail_max_scroll = max_scroll;
    if module.detail_scroll > max_scroll {
        module.detail_scroll = max_scroll;
    }
    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((module.detail_scroll, 0));
    frame.render_widget(paragraph, inner);
}
