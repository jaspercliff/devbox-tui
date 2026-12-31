use super::super::blame::{BlameLine, blame_color_index};
use super::text::sanitize_line;
use crate::theme;
use ratatui::{
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
};

const HASH_SHORT_LEN: usize = 8;
const AUTHOR_MAX_LEN: usize = 12;

fn band_color(idx: usize) -> ratatui::style::Color {
    match idx % 6 {
        0 => theme::cyan(),
        1 => theme::green(),
        2 => theme::yellow(),
        3 => theme::magenta(),
        4 => theme::blue(),
        _ => theme::orange(),
    }
}

fn truncate(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        s.to_string()
    } else {
        let mut out: String = chars[..max.saturating_sub(1)].iter().collect();
        out.push('…');
        out
    }
}

pub(super) fn blame_lines(
    lines: &[BlameLine],
    scroll: usize,
    selected: usize,
) -> Vec<Line<'static>> {
    let mut out = vec![
        Line::from(vec![
            Span::styled(
                " Line  Commit    Author        Date        ",
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("Content", Style::default().fg(theme::fg_muted())),
        ]),
        Line::from(""),
    ];
    if lines.is_empty() {
        out.push(Line::from(Span::styled(
            " Loading blame...",
            Style::default().fg(theme::fg_muted()),
        )));
        return out;
    }
    for (i, bl) in lines.iter().enumerate().skip(scroll) {
        let color = band_color(blame_color_index(&bl.hash));
        let is_selected = i == selected;
        let mut spans = vec![
            Span::styled(
                format!("{:>4}  ", bl.line_no),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                format!("{:<8}  ", truncate(&bl.hash, HASH_SHORT_LEN)),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "{:<12}  ",
                    truncate(&sanitize_line(&bl.author), AUTHOR_MAX_LEN)
                ),
                Style::default().fg(theme::fg()),
            ),
            Span::styled(
                format!("{:<10}  ", bl.date),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(sanitize_line(&bl.content), Style::default().fg(theme::fg())),
        ];
        if is_selected {
            spans = spans
                .into_iter()
                .map(|s| s.bg(theme::bg_highlight()))
                .collect();
        }
        out.push(Line::from(spans));
    }
    out
}
