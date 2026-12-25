use super::super::graph::{GraphRow, lane_color_index};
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

pub(super) fn graph_list_item(row: &GraphRow) -> ListItem<'static> {
    let mut spans = Vec::new();
    for (col, c) in row.graph.chars().enumerate() {
        let color = if c == super::super::constants::LINE_GRAPH_STAR {
            theme::yellow()
        } else if c == super::super::constants::LINE_GRAPH_SPACE {
            theme::fg()
        } else {
            lane_color(col)
        };
        spans.push(Span::styled(
            c.to_string(),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
    }
    spans.push(Span::raw(" "));
    spans.push(Span::styled(
        format!(" {} ", row.hash),
        Style::default()
            .bg(theme::bg_highlight())
            .fg(theme::yellow())
            .add_modifier(Modifier::BOLD),
    ));
    if !row.refs.is_empty() {
        spans.push(Span::styled(
            format!(" {} ", row.refs),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    }
    spans.push(Span::styled(
        format!(" {}", row.subject),
        Style::default().fg(theme::fg()),
    ));
    ListItem::new(Line::from(spans))
}
