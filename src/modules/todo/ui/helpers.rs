use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
};

use super::super::{TodoItem, TodoStatus};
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

pub(super) fn pad_right(s: &str, width: usize) -> String {
    let w = display_width(s);
    if w >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - w))
    }
}
