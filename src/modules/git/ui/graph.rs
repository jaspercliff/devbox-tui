use super::super::constants::{
    COMMIT_HEADER_META_SEP, GRAPH_HEAD_LABEL, GRAPH_REF_HEAD_PREFIX, GRAPH_REF_SEPARATOR,
    GRAPH_REF_TAG_PREFIX, LINE_GRAPH_SPACE, LINE_GRAPH_STAR,
};
use super::super::graph::{GraphRow, lane_color_index};
use super::text::sanitize_line;
use crate::theme;
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::ListItem,
};

const LANE_COUNT: usize = 6;

fn lane_color(col: usize) -> ratatui::style::Color {
    match lane_color_index(col) % LANE_COUNT {
        0 => theme::cyan(),
        1 => theme::green(),
        2 => theme::yellow(),
        3 => theme::magenta(),
        4 => theme::blue(),
        _ => theme::orange(),
    }
}

/// Render the branch / tag decorations of a commit as IDEA-style pills.
fn ref_pills(refs: &str) -> Vec<Span<'static>> {
    let inner = refs
        .trim()
        .strip_prefix('(')
        .unwrap_or(refs.trim())
        .strip_suffix(')')
        .unwrap_or(refs.trim());
    let mut pills = Vec::new();
    for raw in inner.split(GRAPH_REF_SEPARATOR) {
        let r = raw.trim();
        if r.is_empty() {
            continue;
        }
        let (label, color) = if let Some(branch) = r.strip_prefix(GRAPH_REF_HEAD_PREFIX) {
            (branch, theme::green())
        } else if let Some(tag) = r.strip_prefix(GRAPH_REF_TAG_PREFIX) {
            (tag, theme::yellow())
        } else if r == GRAPH_HEAD_LABEL {
            (r, theme::green())
        } else if r.contains('/') {
            (r, theme::cyan())
        } else {
            (r, theme::magenta())
        };
        pills.push(Span::styled(
            format!(" {} ", sanitize_line(label)),
            Style::default()
                .bg(color)
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }
    pills
}

/// One graph commit row (two lines, IDEA log layout): graph lane + refs pill
/// + subject, then hash and author · date aligned under the subject column.
pub(super) fn graph_list_item(row: &GraphRow, graph_width: usize) -> ListItem<'static> {
    let graph_chars: Vec<char> = row.graph.chars().collect();
    let mut first: Vec<Span<'static>> = Vec::new();
    for (col, c) in graph_chars.iter().enumerate() {
        let color = if *c == LINE_GRAPH_STAR {
            theme::yellow()
        } else if *c == LINE_GRAPH_SPACE {
            theme::fg()
        } else {
            lane_color(col)
        };
        first.push(Span::styled(
            c.to_string(),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
    }
    for _ in graph_chars.len()..graph_width {
        first.push(Span::raw(" "));
    }
    first.push(Span::raw(" "));
    for pill in ref_pills(&row.refs) {
        first.push(pill);
        first.push(Span::raw(" "));
    }
    first.push(Span::styled(
        sanitize_line(&row.subject),
        Style::default().fg(theme::fg()),
    ));

    let mut second: Vec<Span<'static>> = vec![Span::raw(" ".repeat(graph_width + 1))];
    second.push(Span::styled(
        format!(" {} ", row.hash),
        Style::default()
            .fg(theme::yellow())
            .add_modifier(Modifier::BOLD),
    ));
    if !row.author.is_empty() {
        second.push(Span::styled(
            format!(
                "{COMMIT_HEADER_META_SEP}{} · {} ",
                sanitize_line(&row.author),
                row.date
            ),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    ListItem::new(vec![Line::from(first), Line::from(second)])
}
