use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span},
};

use super::super::constants::*;
use super::super::{Priority, TodoItem, TodoStatus, today_date};
use crate::theme;

pub(super) fn selected_row_style(focused: bool) -> Style {
    let style = Style::default().bg(theme::selected_bg());
    if focused {
        style.add_modifier(Modifier::BOLD)
    } else {
        style
    }
}

pub(super) fn status_color(status: TodoStatus) -> Color {
    match status {
        TodoStatus::Todo => theme::blue(),
        TodoStatus::InProgress => theme::yellow(),
        TodoStatus::Done => theme::green(),
    }
}

pub(super) fn tag_style() -> Style {
    Style::default().fg(theme::cyan())
}

/// Spans for inline `#tag` badges, e.g. ` #work #urgent`.
pub(super) fn tag_spans(tags: &[String], max: usize) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut used = 0usize;
    for tag in tags.iter().take(max) {
        let label = format!(" #{tag}");
        let w = display_width(&label);
        if used + w > 24 && !spans.is_empty() {
            break;
        }
        used += w;
        spans.push(Span::styled(label, tag_style()));
    }
    if tags.len() > max {
        spans.push(Span::styled(
            format!(" +{}", tags.len() - max),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    spans
}

/// Spans for the reminder badge, including a `↻每天` / `↻每周` suffix when recurring.
pub(super) fn reminder_badge(item: &TodoItem, short: bool) -> Vec<Span<'static>> {
    let Some(at) = &item.remind_at else {
        return Vec::new();
    };
    let color = if item.remind_fired {
        theme::fg_muted()
    } else {
        theme::yellow()
    };
    let shown = if short {
        at.get(5..).unwrap_or(at)
    } else {
        at.as_str()
    };
    let mut spans = vec![Span::styled(
        format!("  ⏰ {shown}"),
        Style::default().fg(color),
    )];
    if let Some(repeat) = item.remind_repeat {
        let repeat_color = if item.remind_fired {
            theme::fg_muted()
        } else {
            theme::orange()
        };
        spans.push(Span::styled(
            format!(" {}", repeat.badge()),
            Style::default()
                .fg(repeat_color)
                .add_modifier(Modifier::BOLD),
        ));
    }
    spans
}

fn priority_color(priority: Priority) -> ratatui::style::Color {
    match priority {
        Priority::High => theme::red(),
        Priority::Medium => theme::orange(),
        Priority::Low => theme::blue(),
    }
}

/// Priority badge, e.g. ` !高`.
pub(super) fn priority_badge(item: &TodoItem) -> Option<Span<'static>> {
    item.priority.map(|priority| {
        Span::styled(
            format!("  {}", priority.badge()),
            Style::default()
                .fg(priority_color(priority))
                .add_modifier(Modifier::BOLD),
        )
    })
}

/// Due-date badge with overdue / today highlighting.
pub(super) fn due_badge(item: &TodoItem, short: bool) -> Option<Span<'static>> {
    let raw = item.due_at.as_deref()?;
    let date = chrono::NaiveDate::parse_from_str(raw, DATE_FMT).ok();
    let today = today_date();
    let overdue =
        date.is_some_and(|d| d < today && item.status != TodoStatus::Done && !item.is_archived());
    let is_today = date.is_some_and(|d| d == today);
    let shown = if is_today {
        DUE_TODAY_LABEL.to_string()
    } else if short && raw.len() >= 10 {
        raw[5..].to_string()
    } else {
        raw.to_string()
    };
    let suffix = if overdue { DUE_OVERDUE_SUFFIX } else { "" };
    let color = if overdue {
        theme::red()
    } else if is_today {
        theme::yellow()
    } else if item.status == TodoStatus::Done {
        theme::fg_muted()
    } else {
        theme::cyan()
    };
    Some(Span::styled(
        format!("{DUE_BADGE_PREFIX}{shown}{suffix}"),
        Style::default().fg(color).add_modifier(if overdue {
            Modifier::BOLD
        } else {
            Modifier::empty()
        }),
    ))
}

/// Inline subtask rows shown under a todo in board / list / archive views.
/// They are indented and rendered in the same shape as the parent row
/// (status icon + title), e.g. `   ✓ 第一步` / `   ○ 第二步`. Titles are
/// clipped to `width`. When `selected` points at a row it uses `selected_indent`
/// (focus marker) and gets `selected_style` painted over its spans.
pub(super) fn subtask_lines(
    item: &TodoItem,
    indent: &str,
    selected_indent: &str,
    width: usize,
    selected: Option<usize>,
    selected_style: Style,
) -> Vec<Line<'static>> {
    if item.subtasks.is_empty() {
        return Vec::new();
    }
    let icon_width = display_width(TodoStatus::Done.icon()) + 1;
    let content_width = width
        .saturating_sub(display_width(indent).max(display_width(selected_indent)) + icon_width);
    item.subtasks
        .iter()
        .enumerate()
        .map(|(idx, subtask)| {
            let is_selected = selected == Some(idx);
            let row_indent = if is_selected { selected_indent } else { indent };
            let status = if subtask.done {
                TodoStatus::Done
            } else {
                TodoStatus::Todo
            };
            let icon_style = Style::default()
                .fg(status_color(status))
                .add_modifier(Modifier::BOLD);
            let title_style = if subtask.done {
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::CROSSED_OUT)
            } else {
                Style::default().fg(theme::fg())
            };
            let mut spans = vec![
                Span::styled(row_indent.to_string(), Style::default()),
                Span::styled(format!("{} ", status.icon()), icon_style),
                Span::styled(truncate_width(&subtask.title, content_width), title_style),
            ];
            if is_selected {
                for span in &mut spans {
                    span.style = span.style.patch(selected_style);
                }
            }
            Line::from(spans)
        })
        .collect()
}

/// Linked Git branch badge; highlighted when it matches the current branch.
pub(super) fn branch_badge(item: &TodoItem, current_branch: Option<&str>) -> Option<Span<'static>> {
    let branch = item.branch.as_deref()?;
    let active = current_branch == Some(branch);
    let mark = if active { BRANCH_BADGE_ACTIVE_MARK } else { "" };
    let style = if active {
        Style::default()
            .fg(theme::orange())
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::fg_muted())
    };
    Some(Span::styled(
        format!("{BRANCH_BADGE_PREFIX}{mark}{}", truncate_chars(branch, 24)),
        style,
    ))
}

/// Task-repeat badge, e.g. `  ↻任务 ↻每天`.
pub(super) fn task_repeat_badge(item: &TodoItem) -> Option<Span<'static>> {
    item.task_repeat.map(|repeat| {
        Span::styled(
            format!("{TASK_REPEAT_BADGE_PREFIX}{}", repeat.badge()),
            Style::default()
                .fg(theme::orange())
                .add_modifier(Modifier::BOLD),
        )
    })
}

/// Compact meta badges shared by board items and archive rows.
pub(super) fn item_meta_badges(
    item: &TodoItem,
    current_branch: Option<&str>,
    short_time: bool,
) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    if let Some(badge) = priority_badge(item) {
        spans.push(badge);
    }
    if let Some(badge) = due_badge(item, short_time) {
        spans.push(badge);
    }
    spans.extend(reminder_badge(item, short_time));
    if let Some(badge) = task_repeat_badge(item) {
        spans.push(badge);
    }
    if let Some(badge) = branch_badge(item, current_branch) {
        spans.push(badge);
    }
    spans
}

pub(super) fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else if max == 0 {
        String::new()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Terminal cell width of a single char (CJK / emoji take two cells).
pub(super) fn char_width(c: char) -> usize {
    let cp = c as u32;
    if cp == 0
        || (0x0300..=0x036F).contains(&cp)
        || (0x200B..=0x200F).contains(&cp)
        || (0xFE00..=0xFE0F).contains(&cp)
    {
        return 0;
    }
    if (0x1100..=0x115F).contains(&cp)
        || (0x2E80..=0xA4CF).contains(&cp)
        || (0xAC00..=0xD7A3).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFE30..=0xFE4F).contains(&cp)
        || (0xFF00..=0xFF60).contains(&cp)
        || (0xFFE0..=0xFFE6).contains(&cp)
        || (0x1F300..=0x1FAFF).contains(&cp)
        || (0x20000..=0x3FFFD).contains(&cp)
    {
        2
    } else {
        1
    }
}

pub(super) fn display_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

pub(super) fn truncate_width(s: &str, max: usize) -> String {
    if display_width(s) <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0;
    for c in s.chars() {
        let cw = char_width(c);
        if width + cw > max.saturating_sub(1) {
            break;
        }
        out.push(c);
        width += cw;
    }
    out.push('…');
    out
}

/// Visible slice of a single-line input with the cursor at the end: keeps the
/// tail on screen and hides leading overflow behind `…`.
pub(super) fn fit_tail(text: &str, max: usize) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    if display_width(&flat) <= max {
        return flat;
    }
    let marker_width = display_width(INPUT_OVERFLOW_MARKER);
    if max <= marker_width {
        return String::new();
    }
    let mut kept: Vec<char> = Vec::new();
    let mut width = marker_width;
    for c in flat.chars().rev() {
        let cw = char_width(c);
        if width + cw > max {
            break;
        }
        kept.push(c);
        width += cw;
    }
    let mut out = String::from(INPUT_OVERFLOW_MARKER);
    out.extend(kept.into_iter().rev());
    out
}

pub(super) fn pad_right(s: &str, width: usize) -> String {
    let w = display_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - w))
    }
}
