//! IDEA-style Log detail: commit header (author, date, hash, full message)
//! above the changed-files list and the side-by-side diff of the selected file.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph},
};

use super::super::{
    GitFocus, GitLogMode, GitModule, click_kind, client::CommitFileItem, constants::*,
};
use super::compare::render_compare;
use super::text::{sanitize_line, scroll_spans_left};
use crate::click::{self, Click};
use crate::theme;
use unicode_width::UnicodeWidthChar;

fn status_color(status: char) -> Color {
    match status {
        COMMIT_STATUS_ADDED | COMMIT_STATUS_COPIED => theme::green(),
        COMMIT_STATUS_DELETED => theme::red(),
        COMMIT_STATUS_RENAMED => theme::cyan(),
        _ => theme::yellow(),
    }
}

fn commit_file_spans(file: &CommitFileItem) -> Vec<Span<'static>> {
    let color = status_color(file.status);
    vec![
        Span::styled(
            format!(" {} ", file.status),
            Style::default()
                .bg(color)
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {}", sanitize_line(&file.path)),
            Style::default().fg(theme::fg()),
        ),
    ]
}

fn commit_file_row_width(file: &CommitFileItem) -> u16 {
    commit_file_spans(file)
        .iter()
        .flat_map(|span| span.content.chars())
        .map(|ch| ch.width().unwrap_or(0) as u16)
        .sum()
}

fn file_item(file: &CommitFileItem, hscroll: u16) -> ListItem<'static> {
    ListItem::new(Line::from(scroll_spans_left(
        commit_file_spans(file),
        hscroll as usize,
    )))
}

fn commit_files_scroll_hint(module: &GitModule) -> Option<String> {
    let max = module.max_commit_files_hscroll();
    if max == 0 {
        return None;
    }
    let left = if module.commit_files_hscroll > 0 {
        CMP_HSCROLL_ARROW_LEFT
    } else {
        CMP_GUTTER_BLANK
    };
    let right = if module.commit_files_hscroll < max {
        CMP_HSCROLL_ARROW_RIGHT
    } else {
        CMP_GUTTER_BLANK
    };
    Some(format!(
        "{left}{CMP_HSCROLL_COL_PREFIX}{}{CMP_HSCROLL_COL_SUFFIX}{right}",
        module.commit_files_hscroll
    ))
}

/// Commit metadata shown in the Log detail header.
struct CommitHeader {
    hash: String,
    author: String,
    date: String,
    message: String,
    refs: String,
}

fn header_info(module: &GitModule) -> Option<CommitHeader> {
    let hash = module.selected_commit_hash()?;
    let (row_author, row_date, row_subject, refs) = match module.log_mode {
        GitLogMode::Graph => module
            .graph
            .iter()
            .find(|r| r.hash == hash)
            .map(|r| {
                (
                    r.author.clone(),
                    r.date.clone(),
                    r.subject.clone(),
                    r.refs.clone(),
                )
            })
            .unwrap_or_default(),
        GitLogMode::List => module
            .commits
            .iter()
            .find(|c| c.hash == hash)
            .map(|c| {
                (
                    c.author.clone(),
                    c.date.clone(),
                    c.subject.clone(),
                    String::new(),
                )
            })
            .unwrap_or_default(),
    };
    Some(match &module.commit_meta {
        Some(meta) if !meta.hash.is_empty() => CommitHeader {
            hash: meta.hash.clone(),
            author: meta.author.clone(),
            date: meta.date.clone(),
            message: meta.message.clone(),
            refs,
        },
        _ => CommitHeader {
            hash,
            author: row_author,
            date: row_date,
            message: row_subject,
            refs,
        },
    })
}

fn header_message_lines(info: &CommitHeader) -> Vec<String> {
    let text = info.message.trim();
    if text.is_empty() {
        return vec![COMMIT_HEADER_EMPTY_MESSAGE.to_string()];
    }
    let all: Vec<&str> = text.lines().collect();
    let mut lines: Vec<String> = all
        .iter()
        .take(COMMIT_HEADER_MAX_MESSAGE_LINES)
        .map(|line| sanitize_line(line))
        .collect();
    if all.len() > COMMIT_HEADER_MAX_MESSAGE_LINES
        && let Some(last) = lines.last_mut()
    {
        last.push_str(COMMIT_HEADER_MORE_MARKER);
    }
    lines
}

fn header_height(info: Option<&CommitHeader>) -> u16 {
    let Some(info) = info else {
        return 0;
    };
    (COMMIT_HEADER_BORDER_ROWS + COMMIT_HEADER_META_ROWS + header_message_lines(info).len() as u16)
        .min(COMMIT_HEADER_MAX_ROWS)
}

fn render_commit_header(info: &CommitHeader, frame: &mut Frame, area: Rect) {
    let mut title = vec![
        Span::styled(
            format!(" {ICON_COMMIT_HEADER} "),
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{LABEL_COMMIT_HEADER} "),
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            info.hash.clone(),
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if !info.refs.is_empty() {
        title.push(Span::styled(
            format!("  {}", sanitize_line(&info.refs)),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    }
    let block = theme::panel_block(false).title(Line::from(title));
    let mut lines = vec![Line::from(Span::styled(
        format!(
            " {}{COMMIT_HEADER_META_SEP}{} ",
            sanitize_line(&info.author),
            info.date
        ),
        Style::default().fg(theme::fg_muted()),
    ))];
    for message_line in header_message_lines(info) {
        lines.push(Line::from(Span::styled(
            format!(" {message_line}"),
            Style::default().fg(theme::fg()),
        )));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

pub(super) fn render_log_detail(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let info = header_info(module);
    let header_rows = header_height(info.as_ref());
    let body_area = if header_rows > 0 {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(header_rows), Constraint::Min(0)])
            .split(area);
        if let Some(info) = info.as_ref() {
            render_commit_header(info, frame, rows[0]);
        }
        rows[1]
    } else {
        area
    };
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(CMP_LOG_FILES_PERCENT),
            Constraint::Percentage(CMP_LOG_DIFF_PERCENT),
        ])
        .split(body_area);
    render_commit_files(module, frame, chunks[0]);
    render_commit_diff(module, frame, chunks[1]);
}

fn render_commit_files(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitFocus::Detail;
    let inner = theme::panel_block(active).inner(area);
    let max_width = module
        .commit_files
        .iter()
        .map(commit_file_row_width)
        .max()
        .unwrap_or(0);
    module.set_commit_files_geometry(inner, max_width);
    let scroll_hint = commit_files_scroll_hint(module);
    let title = super::main::list_title(
        ICON_LOG_FILES,
        LABEL_LOG_FILES,
        module.commit_files.len(),
        theme::cyan(),
        scroll_hint.as_deref(),
    );
    let hscroll = module.commit_files_hscroll;
    let items: Vec<ListItem> = if module.commit_files.is_empty() {
        let hint = if module.commit_loading {
            LABEL_LOG_LOADING
        } else {
            LOG_FILES_EMPTY_HINT
        };
        vec![super::main::empty_hint(hint)]
    } else {
        module
            .commit_files
            .iter()
            .map(|file| file_item(file, hscroll))
            .collect()
    };
    let block = theme::panel_block(active).title(title);
    let inner = block.inner(area);
    let list = List::new(items)
        .block(block)
        .highlight_style(theme::highlight_row_style());
    frame.render_stateful_widget(list, area, &mut module.commit_file_state);
    module.commit_files_area = inner;

    let offset = module.commit_file_state.offset();
    let rows = module.commit_files.len();
    for visible in 0..(inner.height as usize) {
        let idx = offset + visible;
        if idx >= rows {
            break;
        }
        let Ok(row) = u16::try_from(idx) else {
            break;
        };
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(visible as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(click_kind::COMMIT_FILE, row, 0),
        );
    }
}

fn render_commit_diff(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    if !module.compare_rows.is_empty() {
        render_compare(module, frame, area);
        return;
    }
    let active = module.focus == GitFocus::Detail;
    let title = Line::from(vec![
        Span::styled(
            format!(" {ICON_COMMIT} "),
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{TITLE_COMMIT_SHOW} "),
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    let block = theme::panel_block(active).title(title);
    let empty = module.detail_text.is_empty();
    if empty {
        frame.render_widget(
            Paragraph::new(LABEL_LOG_DIFF_HINT)
                .style(Style::default().fg(theme::fg_muted()))
                .block(block),
            area,
        );
        return;
    }
    let lines: Vec<Line> = module
        .detail_text
        .lines()
        .map(|l| Line::raw(sanitize_line(l)))
        .collect();
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().fg(theme::fg()))
            .block(block),
        area,
    );
}
