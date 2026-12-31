use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

use super::super::constants::*;
use super::super::state::{GitHubConfirm, GitHubInput, GitHubModule, NewIssueField};
use super::text::{display_width, max_scroll_for, sanitize_block, sanitize_inline};
use crate::click::{self, Click};
use crate::theme;

fn modal_block(title: String, color: Color) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .style(Style::default().bg(theme::bg_float()))
        .title(Line::from(Span::styled(
            title,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )))
}

fn render_hint(frame: &mut Frame, area: Rect, text: &str) {
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            text.to_string(),
            Style::default().fg(theme::fg_muted()),
        ))),
        area,
    );
}

pub(super) fn render_modals(module: &mut GitHubModule, frame: &mut Frame, area: Rect) {
    let any_open = module.error_modal.is_some()
        || module.confirm.is_some()
        || module.input.is_some()
        || module.log_viewer.is_some();
    if !any_open {
        return;
    }
    // Swallow clicks on the whole screen while a modal is open.
    click::add(area, Click::ModalOverlay);
    if module.error_modal.is_some() {
        render_error_modal(module, frame, area);
    } else if module.confirm.is_some() {
        render_confirm_modal(module, frame, area);
    } else if module.input.is_some() {
        render_input_modal(module, frame, area);
    } else if module.log_viewer.is_some() {
        render_log_modal(module, frame, area);
    }
}

fn render_error_modal(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let Some(modal) = &module.error_modal else {
        return;
    };
    let modal_area = theme::centered_rect(area, ERROR_MODAL_WIDTH, ERROR_MODAL_HEIGHT);
    frame.render_widget(Clear, modal_area);
    let block = modal_block(modal.title.clone(), theme::red());
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);
    let chunks = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(inner);
    let body = Paragraph::new(Span::styled(
        modal.message.clone(),
        Style::default().fg(theme::fg()),
    ))
    .wrap(Wrap { trim: false });
    frame.render_widget(body, chunks[0]);
    render_hint(frame, chunks[1], ERROR_MODAL_HINT);
}

fn render_confirm_modal(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let Some(confirm) = &module.confirm else {
        return;
    };
    let (title, prompt, hint) = match confirm {
        GitHubConfirm::MergePr { number, title } => (
            CONFIRM_TITLE_MERGE.to_string(),
            CONFIRM_MSG_MERGE
                .replace(PH_NUMBER, &number.to_string())
                .replace(PH_TITLE, &sanitize_inline(title)),
            CONFIRM_HINT_MERGE.to_string(),
        ),
        GitHubConfirm::ClosePr { number, title } => (
            CONFIRM_TITLE_CLOSE_PR.to_string(),
            CONFIRM_MSG_CLOSE_PR
                .replace(PH_NUMBER, &number.to_string())
                .replace(PH_TITLE, &sanitize_inline(title)),
            CONFIRM_HINT_YES_NO.to_string(),
        ),
        GitHubConfirm::CloseIssue { number, title } => (
            CONFIRM_TITLE_CLOSE_ISSUE.to_string(),
            CONFIRM_MSG_CLOSE_ISSUE
                .replace(PH_NUMBER, &number.to_string())
                .replace(PH_TITLE, &sanitize_inline(title)),
            CONFIRM_HINT_YES_NO.to_string(),
        ),
        GitHubConfirm::RerunRun { run_id, title } => (
            CONFIRM_TITLE_RERUN.to_string(),
            CONFIRM_MSG_RERUN
                .replace(PH_ID, &run_id.to_string())
                .replace(PH_TITLE, &sanitize_inline(title)),
            CONFIRM_HINT_YES_NO.to_string(),
        ),
    };
    let width =
        (display_width(&prompt).max(display_width(&hint)) as u16 + 6).max(CONFIRM_MODAL_WIDTH);
    let modal_area = theme::centered_rect(area, width, CONFIRM_MODAL_HEIGHT);
    frame.render_widget(Clear, modal_area);
    let block = modal_block(title, theme::red());
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                prompt,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(hint, Style::default().fg(theme::fg_muted())),
        ]),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn render_input_modal(module: &mut GitHubModule, frame: &mut Frame, area: Rect) {
    let Some(input) = module.input.as_mut() else {
        return;
    };
    match input {
        GitHubInput::CommentIssue { number, editor } => {
            let modal_area = theme::centered_rect(area, COMMENT_MODAL_WIDTH, COMMENT_MODAL_HEIGHT);
            frame.render_widget(Clear, modal_area);
            let block = modal_block(
                TITLE_COMMENT_ISSUE.replace(PH_NUMBER, &number.to_string()),
                theme::blue(),
            );
            let inner = block.inner(modal_area);
            frame.render_widget(block, modal_area);
            let chunks = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(inner);
            editor.set_block(Block::default());
            editor.set_style(Style::default().bg(theme::bg_float()).fg(theme::fg()));
            editor.set_cursor_line_style(Style::default());
            frame.render_widget(&*editor, chunks[0]);
            render_hint(frame, chunks[1], COMMENT_HINT);
        }
        GitHubInput::NewIssue { title, body, focus } => {
            let modal_area =
                theme::centered_rect(area, NEW_ISSUE_MODAL_WIDTH, NEW_ISSUE_MODAL_HEIGHT);
            frame.render_widget(Clear, modal_area);
            let block = modal_block(TITLE_NEW_ISSUE.to_string(), theme::blue());
            let inner = block.inner(modal_area);
            frame.render_widget(block, modal_area);
            let chunks = Layout::vertical([
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(inner);

            let title_value = if title.is_empty() {
                Span::styled(
                    NEW_ISSUE_TITLE_PLACEHOLDER,
                    Style::default()
                        .fg(theme::fg_muted())
                        .add_modifier(Modifier::ITALIC),
                )
            } else {
                Span::styled(title.clone(), Style::default().fg(theme::fg()))
            };
            let mut title_spans = vec![
                Span::styled(
                    INPUT_PREFIX,
                    Style::default()
                        .fg(theme::yellow())
                        .add_modifier(Modifier::BOLD),
                ),
                title_value,
            ];
            if *focus == NewIssueField::Title {
                title_spans.push(Span::styled(
                    INPUT_CURSOR,
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ));
            }
            let title_lines = vec![
                Line::from(Span::styled(
                    NEW_ISSUE_TITLE_LABEL,
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(title_spans),
            ];
            frame.render_widget(Paragraph::new(title_lines), chunks[0]);

            let body_chunks =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(chunks[1]);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    NEW_ISSUE_BODY_LABEL,
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ))),
                body_chunks[0],
            );
            body.set_block(Block::default());
            body.set_style(Style::default().bg(theme::bg_float()).fg(theme::fg()));
            body.set_cursor_line_style(Style::default());
            body.set_cursor_style(if *focus == NewIssueField::Body {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            });
            frame.render_widget(&*body, body_chunks[1]);
            render_hint(frame, chunks[2], NEW_ISSUE_HINT);
        }
    }
}

fn render_log_modal(module: &mut GitHubModule, frame: &mut Frame, area: Rect) {
    let spinner = SPINNER_FRAMES[module.spinner_frame % SPINNER_FRAMES.len()];
    let Some(viewer) = module.log_viewer.as_mut() else {
        return;
    };
    let modal_area = theme::centered_rect(area, LOG_MODAL_WIDTH, LOG_MODAL_HEIGHT);
    frame.render_widget(Clear, modal_area);
    let title = if viewer.loading {
        format!("{} {spinner}", viewer.title.trim_end())
    } else {
        viewer.title.clone()
    };
    let block = modal_block(title, theme::yellow());
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);
    let chunks = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(inner);
    viewer.viewport_rows = chunks[0].height.max(1);

    if viewer.loading {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {spinner}{LOG_VIEWER_LOADING}"),
                Style::default().fg(theme::yellow()),
            ))),
            chunks[0],
        );
    } else if let Some(err) = &viewer.error {
        let body = Paragraph::new(Span::styled(err.clone(), Style::default().fg(theme::red())))
            .wrap(Wrap { trim: false });
        frame.render_widget(body, chunks[0]);
        viewer.max_scroll = 0;
    } else {
        let lines: Vec<Line<'static>> = sanitize_block(&viewer.text)
            .into_iter()
            .map(|line| Line::from(Span::styled(line, Style::default().fg(theme::fg()))))
            .collect();
        let empty = lines
            .iter()
            .all(|line| line.spans.iter().all(|span| span.content.trim().is_empty()));
        if empty {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    LOG_VIEWER_EMPTY.to_string(),
                    Style::default()
                        .fg(theme::fg_muted())
                        .add_modifier(Modifier::ITALIC),
                )),
                chunks[0],
            );
            viewer.max_scroll = 0;
            viewer.scroll = 0;
        } else {
            let max_scroll = max_scroll_for(&lines, chunks[0].width, chunks[0].height);
            viewer.max_scroll = max_scroll;
            if viewer.scroll > max_scroll {
                viewer.scroll = max_scroll;
            }
            let paragraph = Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((viewer.scroll, 0));
            frame.render_widget(paragraph, chunks[0]);
        }
    }
    render_hint(frame, chunks[1], LOG_VIEWER_HINT);
}
