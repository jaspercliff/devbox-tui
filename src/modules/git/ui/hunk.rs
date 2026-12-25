use super::super::state::GitFileView;
use super::highlight::highlight_diff_line;
use crate::theme;
use ratatui::{
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
};

const SELECTED_MARKER: &str = "▶";
const EMPTY_MARKER: &str = " ";
const MODE_LINE: &str = "Line";
const MODE_HUNK: &str = "Hunk";
const SIDE_UNSTAGED: &str = "Unstaged → Index";
const SIDE_STAGED: &str = "Staged ← Index";
const HINT_TEXT: &str = "j/k:line J/K:hunk t:mode Space:stage/unstage d:side Esc:back";

pub(super) fn hunk_stage_lines(view: &GitFileView) -> Vec<Line<'static>> {
    let GitFileView::HunkStage {
        staged,
        files,
        hunk_idx,
        line_idx,
        line_mode,
    } = view
    else {
        return Vec::new();
    };

    let mode = if *line_mode { MODE_LINE } else { MODE_HUNK };
    let side = if *staged { SIDE_STAGED } else { SIDE_UNSTAGED };
    let mut out = vec![
        Line::from(vec![
            Span::styled(
                format!(" {mode} "),
                Style::default()
                    .bg(theme::bg_highlight())
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" {side} "), Style::default().fg(theme::fg_muted())),
            Span::styled(
                format!("  {HINT_TEXT}"),
                Style::default().fg(theme::fg_muted()),
            ),
        ]),
        Line::from(""),
    ];

    let Some(file) = files.first() else {
        out.push(Line::from(Span::styled(
            " Loading diff...",
            Style::default().fg(theme::fg_muted()),
        )));
        return out;
    };
    if file.hunks.is_empty() {
        out.push(Line::from(Span::styled(
            format!(" {}", super::super::constants::MSG_NO_DIFF),
            Style::default().fg(theme::fg_muted()),
        )));
        return out;
    }

    let mut global_idx = 0usize;
    let mut old_file = false;
    let mut new_file = false;
    for (hi, hunk) in file.hunks.iter().enumerate() {
        let marker = if hi == *hunk_idx {
            SELECTED_MARKER
        } else {
            EMPTY_MARKER
        };
        out.push(Line::from(vec![
            Span::styled(
                format!("{marker} "),
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("Hunk {}/{}  {}", hi + 1, file.hunks.len(), hunk.header),
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
        for line in &hunk.lines {
            let selected = global_idx == *line_idx;
            let prefix = if selected {
                Span::styled(
                    format!("{SELECTED_MARKER} "),
                    Style::default()
                        .bg(theme::bg_highlight())
                        .fg(theme::yellow())
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::raw("  ")
            };
            let nums = format!(
                "{:>4}/{:<4} ",
                line.old_line.map_or(0, |n| n),
                line.new_line.map_or(0, |n| n)
            );
            let mut rendered = highlight_diff_line(&line.text, &mut old_file, &mut new_file);
            if selected {
                rendered = Line::from(
                    rendered
                        .spans
                        .into_iter()
                        .map(|s| s.bg(theme::bg_highlight()))
                        .collect::<Vec<_>>(),
                );
            }
            let mut spans = vec![
                prefix,
                Span::styled(nums, Style::default().fg(theme::fg_muted())),
            ];
            spans.extend(rendered.spans);
            out.push(Line::from(spans));
            global_idx += 1;
        }
    }
    out
}
