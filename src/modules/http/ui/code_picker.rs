use super::*;
use crate::modules::http::code_picker::CodePickerState;
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

// --- layout ---
const PICKER_MAX_WIDTH: u16 = 112;
const PICKER_MAX_HEIGHT: u16 = 28;
const HORIZONTAL_MARGIN: u16 = 8;
const VERTICAL_MARGIN: u16 = 4;
const LIST_PERCENT: u16 = 50;
const PREVIEW_PERCENT: u16 = 50;

// --- texts ---
const TITLE: &str = " 🔗 Link Code ";
const QUERY_PROMPT: &str = "> ";
const QUERY_CURSOR: &str = "▏";
const QUERY_PLACEHOLDER: &str = " fuzzy search symbol or file...";
const RULE_CHAR: &str = "─";
const LIST_TITLE: &str = " Matches ";
const LIST_EMPTY: &str = " No matches";
const SELECTED_MARKER: &str = "▸ ";
const UNSELECTED_MARKER: &str = "  ";
const PREVIEW_TITLE_PREFIX: &str = " ";
const PREVIEW_TITLE_EMPTY: &str = " Preview ";
const PREVIEW_EMPTY: &str = " No preview";
const PREVIEW_GUTTER: &str = "│ ";
const FOOTER_HINTS: &[(&str, &str)] = &[
    ("Enter", ":Bind "),
    ("↑↓", ":Move "),
    ("Ctrl-j/k", ":Move "),
    ("PgUp/PgDn", ":Preview "),
    ("Ctrl-u", ":Clear "),
    ("Ctrl-r", ":Reload "),
    ("Esc", ":Cancel"),
];

/// fzf-lua inspired modal: query line on top, fuzzy candidate list on the
/// left, live source preview on the right and key hints at the bottom.
pub(crate) fn render_code_picker(module: &HttpModule, frame: &mut Frame, area: Rect) {
    let picker = &module.code_picker;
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
    click::add(modal_area, Click::ModalOverlay);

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
    if inner.width == 0 || inner.height < 4 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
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
    let query_line = Line::from(vec![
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
    ]);
    frame.render_widget(Paragraph::new(query_line), chunks[0]);

    let rule = RULE_CHAR.repeat(inner.width as usize);
    frame.render_widget(
        Paragraph::new(Span::styled(
            rule,
            Style::default().fg(theme::border_inactive()),
        )),
        chunks[1],
    );

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(LIST_PERCENT),
            Constraint::Percentage(PREVIEW_PERCENT),
        ])
        .split(chunks[2]);
    render_candidates(picker, frame, columns[0]);
    render_preview(picker, frame, columns[1]);

    let mut footer_spans: Vec<Span<'static>> = Vec::new();
    for (key, label) in FOOTER_HINTS {
        footer_spans.push(Span::styled(
            *key,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
        footer_spans.push(Span::styled(*label, Style::default().fg(theme::fg_muted())));
    }
    frame.render_widget(Paragraph::new(Line::from(footer_spans)), chunks[3]);
}

fn render_candidates(picker: &CodePickerState, frame: &mut Frame, area: Rect) {
    let title = format!(
        "{LIST_TITLE}{}/{} ",
        picker.filtered.len(),
        picker.candidates.len()
    );
    let block = theme::panel_block(false).title(Span::styled(
        title,
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    if picker.filtered.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                LIST_EMPTY,
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::ITALIC),
            )),
            inner,
        );
        return;
    }
    let height = inner.height as usize;
    let len = picker.filtered.len();
    let start = picker
        .selected
        .saturating_sub(height / 2)
        .min(len.saturating_sub(height));
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (offset, &index) in picker.filtered.iter().enumerate().skip(start).take(height) {
        let Some(candidate) = picker.candidates.get(index) else {
            continue;
        };
        let selected = offset == picker.selected;
        let marker = if selected {
            SELECTED_MARKER
        } else {
            UNSELECTED_MARKER
        };
        let mut line = Line::from(vec![
            Span::styled(
                marker,
                Style::default()
                    .fg(theme::green())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                candidate.symbol.clone(),
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                format!("{}:{}", candidate.file, candidate.line),
                Style::default().fg(theme::fg_muted()),
            ),
        ]);
        if selected {
            line = line.style(theme::highlight_row_style());
        }
        lines.push(line);
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_preview(picker: &CodePickerState, frame: &mut Frame, area: Rect) {
    let (title, border_color) = match picker.selected_candidate() {
        Some(candidate) => (
            format!(
                "{PREVIEW_TITLE_PREFIX}{}:{} ",
                candidate.file, candidate.line
            ),
            theme::magenta(),
        ),
        None => (PREVIEW_TITLE_EMPTY.to_string(), theme::fg_muted()),
    };
    let block = theme::panel_block(false)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            title,
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    if picker.preview.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                PREVIEW_EMPTY,
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::ITALIC),
            )),
            inner,
        );
        return;
    }
    let height = inner.height as usize;
    let lines: Vec<Line<'static>> = picker
        .preview
        .iter()
        .enumerate()
        .skip(picker.preview_scroll)
        .take(height)
        .map(|(index, text)| {
            let target = index == picker.preview_target;
            let gutter_style = if target {
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::fg_muted())
            };
            let text_style = if target {
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::fg())
            };
            let mut line = Line::from(vec![
                Span::styled(format!("{:>4} ", index + 1), gutter_style),
                Span::styled(PREVIEW_GUTTER, gutter_style),
                Span::styled(text.clone(), text_style),
            ]);
            if target {
                line = line.style(Style::default().bg(theme::bg_highlight()));
            }
            line
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}
