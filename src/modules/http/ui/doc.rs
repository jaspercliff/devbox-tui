use super::*;
use crate::modules::http::code_link::{CodeLink, display_target, parse_doc_link, strip_doc_marker};

const DOC_TITLE: &str = " doc ";
const DOC_TITLE_EDIT: &str = " doc · Esc:Apply ";
const LINK_BOX_TITLE: &str = " code ";
const CODE_ICON: &str = "⚡ ";
const CODE_HINT: &str = "  gd:jump  gl:relink";
const LINK_HINT: &str = "gl: link backend source";
const TEXT_PAD: &str = " ";
const MIN_DOCS_HEIGHT: u16 = 1;
const LINK_BOX_BORDER_COLS: u16 = 2;
const LINK_BOX_BORDER_ROWS: u16 = 2;
const LINK_HINT_ROWS: u16 = 1;

/// Request documentation pane (right side of the request builder).
///
/// The backend source binding is rendered in its own compact box above the
/// `doc` panel (`⚡ SysUserController.java:31 · getById` + shortcuts), while
/// the `doc` panel shows only the request's visible Markdown docs (hidden
/// `x-code` marker stripped). `R` or a double-click edits the docs in place.
pub(crate) fn render_doc_pane(module: &mut HttpModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == HttpFocus::Request;
    click::add(area, Click::Module(DOC_PANE, 0, 0));

    if module.input_mode == InputMode::EditingDoc {
        let block = theme::panel_block(active).title(Line::from(Span::styled(
            DOC_TITLE_EDIT.to_string(),
            Style::default()
                .fg(theme::orange())
                .add_modifier(Modifier::BOLD),
        )));
        module
            .doc_editor
            .set_block(block.style(Style::default().bg(theme::bg())));
        module.doc_editor.set_cursor_line_style(Style::default());
        frame.render_widget(&module.doc_editor, area);
        return;
    }

    let link = parse_doc_link(&module.current.docs);
    let clean_docs = strip_doc_marker(&module.current.docs);

    let Some(link) = link else {
        render_docs_panel(frame, area, &clean_docs, active, true);
        return;
    };

    let box_height = link_box_height(&link, area.width).min(area.height);
    let link_area = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: box_height,
    };
    render_link_box(frame, link_area, &link, active);

    let remaining = area.height.saturating_sub(box_height);
    if remaining >= MIN_DOCS_HEIGHT {
        let docs_area = Rect {
            x: area.x,
            y: area.y + box_height,
            width: area.width,
            height: remaining,
        };
        render_docs_panel(frame, docs_area, &clean_docs, active, false);
    }
}

fn link_target_line(link: &CodeLink) -> Line<'static> {
    Line::from(vec![
        Span::raw(TEXT_PAD),
        Span::styled(
            CODE_ICON,
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            display_target(link),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
    ])
}

/// Total height (borders + wrapped target rows + hint row) of the compact
/// source-link box above the doc panel.
fn link_box_height(link: &CodeLink, area_width: u16) -> u16 {
    let inner_width = area_width.saturating_sub(LINK_BOX_BORDER_COLS);
    if inner_width == 0 {
        return LINK_BOX_BORDER_ROWS + LINK_HINT_ROWS + 1;
    }
    let target_rows = (link_target_line(link).width() as u16)
        .div_ceil(inner_width)
        .max(1);
    LINK_BOX_BORDER_ROWS + LINK_HINT_ROWS + target_rows
}

fn render_link_box(frame: &mut Frame, area: Rect, link: &CodeLink, active: bool) {
    let block = theme::rounded_block()
        .border_style(theme::border_style(active))
        .title(Line::from(Span::styled(
            LINK_BOX_TITLE.to_string(),
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        )));
    let lines = vec![
        link_target_line(link),
        Line::from(vec![
            Span::raw(TEXT_PAD),
            Span::styled(CODE_HINT, Style::default().fg(theme::fg_muted())),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn render_docs_panel(
    frame: &mut Frame,
    area: Rect,
    clean_docs: &str,
    active: bool,
    show_link_hint: bool,
) {
    let mut lines: Vec<Line<'static>> = clean_docs
        .lines()
        .map(|line| {
            Line::from(Span::styled(
                line.to_string(),
                Style::default().fg(theme::fg()),
            ))
        })
        .collect();
    if show_link_hint && lines.is_empty() {
        lines.push(Line::from(Span::styled(
            LINK_HINT.to_string(),
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )));
    }
    let block = theme::panel_block(active).title(Line::from(Span::styled(
        DOC_TITLE.to_string(),
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    )));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}
