use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use super::super::click_kind::{WORKSPACE_PICKER_DISMISS, WORKSPACE_PICKER_ROW};
use super::*;
use crate::click::{self, Click};
use crate::modules::http::workspace::HttpWorkspace;

const PICKER_MAX_WIDTH: u16 = 92;
const PICKER_MAX_HEIGHT: u16 = 20;
const HORIZONTAL_MARGIN: u16 = 8;
const VERTICAL_MARGIN: u16 = 4;
const MIN_INNER_HEIGHT: u16 = 5;

const TITLE: &str = " 📁 Select HTTP Workspace ";
const QUERY_PROMPT: &str = "> ";
const QUERY_CURSOR: &str = "▏";
const QUERY_PLACEHOLDER: &str = " type to filter workspaces...";
const RULE_CHAR: &str = "─";
const SELECTED_MARKER: &str = "▸ ";
const UNSELECTED_MARKER: &str = "  ";
const USAGE_PREFIX: &str = " ×";
const PATH_GAP: &str = "  ";
const STATUS_SEPARATOR: &str = " · ";
const STATUS_SCROLL_UP: &str = "▲";
const STATUS_SCROLL_DOWN: &str = "▼";
const EMPTY_HINT: &str =
    " No favorite workspaces · set http_workspaces in config.json or use :workspace <dir>";
const FOOTER_HINTS: &[(&str, &str)] = &[
    ("Enter", ":Open "),
    ("↑↓/Ctrl-jk", ":Move "),
    ("Type", ":Filter "),
    ("Esc", ":Close"),
];

pub(crate) fn render_workspace_picker(module: &HttpModule, frame: &mut Frame, area: Rect) {
    let picker = &module.workspace_picker;
    let width = area
        .width
        .saturating_sub(HORIZONTAL_MARGIN)
        .min(PICKER_MAX_WIDTH);
    let height = area
        .height
        .saturating_sub(VERTICAL_MARGIN)
        .min(PICKER_MAX_HEIGHT);
    let modal_area = theme::centered_rect(area, width, height);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::Module(WORKSPACE_PICKER_DISMISS, 0, 0));

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            TITLE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);
    if inner.width == 0 || inner.height < MIN_INNER_HEIGHT {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

    let placeholder = if picker.query.is_empty() {
        Span::styled(
            QUERY_PLACEHOLDER,
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::raw("")
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                QUERY_PROMPT,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                picker.query.clone(),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                QUERY_CURSOR,
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
            placeholder,
        ])),
        chunks[0],
    );

    let list_area = chunks[3];
    let visible = list_area.height as usize;
    let total = picker.filtered.len();
    let start = if picker.selected >= visible {
        picker.selected - visible + 1
    } else {
        0
    };
    let end = total.min(start + visible);

    let mut status = vec![Span::styled(
        if total == picker.entries.len() {
            format!("{total} workspaces")
        } else {
            format!("{total}/{} workspaces", picker.entries.len())
        },
        Style::default().fg(theme::fg_muted()),
    )];
    if total > 0 {
        status.push(Span::styled(
            STATUS_SEPARATOR,
            Style::default().fg(theme::border_inactive()),
        ));
        status.push(Span::styled(
            format!("{}-{end}/{total}", start + 1),
            Style::default().fg(theme::fg_muted()),
        ));
        if start > 0 {
            status.push(Span::styled(
                format!(" {STATUS_SCROLL_UP}"),
                Style::default().fg(theme::cyan()),
            ));
        }
        if end < total {
            status.push(Span::styled(
                format!(" {STATUS_SCROLL_DOWN}"),
                Style::default().fg(theme::cyan()),
            ));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(status)), chunks[1]);
    frame.render_widget(
        Paragraph::new(Span::styled(
            RULE_CHAR.repeat(inner.width as usize),
            Style::default().fg(theme::border_inactive()),
        )),
        chunks[2],
    );

    if total == 0 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                EMPTY_HINT,
                Style::default().fg(theme::fg_muted()),
            )),
            list_area,
        );
    } else {
        for (offset, &entry_idx) in picker.filtered.iter().enumerate().skip(start).take(visible) {
            let Some(entry) = picker.entries.get(entry_idx) else {
                continue;
            };
            let is_selected = start + offset == picker.selected;
            let marker = if is_selected {
                SELECTED_MARKER
            } else {
                UNSELECTED_MARKER
            };
            let mut spans = vec![
                Span::styled(
                    marker,
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    entry.name.clone(),
                    Style::default()
                        .fg(if is_selected {
                            theme::fg()
                        } else {
                            theme::fg_muted()
                        })
                        .add_modifier(if is_selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ),
            ];
            let source = entry.source_label();
            if !source.is_empty() {
                spans.push(Span::styled(
                    source,
                    Style::default().fg(if entry.is_current {
                        theme::cyan()
                    } else {
                        theme::yellow()
                    }),
                ));
            }
            if !entry.configured && !entry.last_session && entry.uses > 0 {
                spans.push(Span::styled(
                    format!("{USAGE_PREFIX}{}", entry.uses),
                    Style::default().fg(theme::fg_muted()),
                ));
            }
            spans.push(Span::styled(
                format!(
                    "{PATH_GAP}{}",
                    HttpWorkspace::display_dir(&None, &entry.path)
                ),
                Style::default().fg(theme::fg_muted()),
            ));
            let row_area = Rect {
                x: list_area.x,
                y: list_area.y + offset as u16,
                width: list_area.width,
                height: 1,
            };
            frame.render_widget(Paragraph::new(Line::from(spans)), row_area);
            click::add(
                row_area,
                Click::Module(WORKSPACE_PICKER_ROW, (start + offset) as u16, 0),
            );
        }
    }

    let footer: Vec<Span<'static>> = FOOTER_HINTS
        .iter()
        .flat_map(|(key, label)| {
            [
                Span::styled(
                    (*key).to_string(),
                    Style::default()
                        .fg(theme::yellow())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled((*label).to_string(), Style::default().fg(theme::fg_muted())),
            ]
        })
        .collect();
    frame.render_widget(Paragraph::new(Line::from(footer)), chunks[4]);
}
