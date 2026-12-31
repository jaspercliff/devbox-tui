use ratatui::text::Line;

use super::super::constants::*;

/// Rendered cell width of a char (ASCII = 1, everything else = 2).
pub fn char_width(c: char) -> usize {
    if c.is_ascii() { 1 } else { 2 }
}

pub fn display_width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// Collapse a multi-line label into a single safe line for list rows.
pub fn sanitize_inline(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | '\r' | '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

/// Truncate to `max_chars` characters, appending an ellipsis when shortened.
pub fn truncate_inline(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push_str(ELLIPSIS);
    out
}

/// Sanitise a multi-line body (issue/PR description, comment, logs): expand
/// tabs, drop carriage returns / control characters and split lines.
pub fn sanitize_block(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        match c {
            '\n' => {
                lines.push(std::mem::take(&mut current));
            }
            '\r' => {}
            '\t' => current.push_str(TAB_REPLACEMENT),
            c if c.is_control() => {}
            c => current.push(c),
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    lines
}

/// Estimate how many wrapped rows a set of styled lines occupies at `width`.
/// Word wrapping can add a few rows, so this counts from cell widths assuming
/// character-boundary wrapping; it is only used to clamp `G` / scroll limits.
pub fn wrapped_line_count(lines: &[Line], width: u16) -> usize {
    let width = width.max(1) as usize;
    lines
        .iter()
        .map(|line| {
            let used: usize = line
                .spans
                .iter()
                .map(|span| display_width(&span.content))
                .sum();
            if used == 0 { 1 } else { used.div_ceil(width) }
        })
        .sum()
}

pub fn max_scroll_for(lines: &[Line], width: u16, viewport_rows: u16) -> u16 {
    let total = wrapped_line_count(lines, width);
    let max = total.saturating_sub(viewport_rows as usize);
    u16::try_from(max).unwrap_or(u16::MAX)
}
