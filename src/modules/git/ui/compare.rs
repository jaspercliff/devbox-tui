//! IDEA-style diff panes: two columns (before/after) for regular diffs and
//! three columns (ours/result/theirs) for conflicted files.
//!
//! Highlighted lines are cached per page so scrolling never repeats syntax or
//! word-level diff highlighting.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::super::{
    GitFocus, GitModule,
    compare::{CompareRow, CompareRowKind, parse_conflict_hunks, word_diff_segments},
    constants::*,
    state::{CompareRenderCache, RenderedComparePane},
};
use super::highlight::highlight_code;
use crate::theme;

#[cfg(test)]
use super::super::compare::ConflictSides;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Old,
    New,
}

/// Half-open `[start, end)` page bounds shared by all columns so they align.
fn page_bounds(module: &GitModule, len: usize) -> (usize, usize) {
    if module.detail_pages > 1 {
        let start = (module.detail_page * module.detail_page_size as usize).min(len);
        (start, (start + module.detail_page_size as usize).min(len))
    } else {
        (0, len)
    }
}

fn title_spans(icon: &str, label: &str, color: Color, extra: String) -> Line<'static> {
    let mut spans = vec![
        Span::styled(
            format!(" {icon} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{label} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ];
    if !extra.is_empty() {
        spans.push(Span::styled(extra, Style::default().fg(theme::fg_muted())));
    }
    Line::from(spans)
}

fn scroll_position_hint(module: &GitModule) -> String {
    let max = module.max_detail_horizontal_scroll();
    if max == 0 {
        return String::new();
    }
    let left = if module.detail_horizontal_scroll > 0 {
        CMP_HSCROLL_ARROW_LEFT
    } else {
        CMP_GUTTER_BLANK
    };
    let right = if module.detail_horizontal_scroll < max {
        CMP_HSCROLL_ARROW_RIGHT
    } else {
        CMP_GUTTER_BLANK
    };
    format!(
        " {CMP_TITLE_SEP} {left}{CMP_HSCROLL_COL_PREFIX}{}{CMP_HSCROLL_COL_SUFFIX}{right} ",
        module.detail_horizontal_scroll
    )
}

fn render_pane(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    color: Color,
    gutter: &[Line<'static>],
    code: &[Line<'static>],
    horizontal_scroll: u16,
) {
    let block = theme::panel_block(false).title(Line::from(vec![Span::styled(
        format!(" {label} "),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )]));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Keep line numbers pinned while code scrolls horizontally.
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(CMP_GUTTER_WIDTH), Constraint::Min(0)])
        .split(inner);
    frame.render_widget(Paragraph::new(gutter.to_vec()), columns[0]);
    frame.render_widget(
        Paragraph::new(code.to_vec()).scroll((0, horizontal_scroll)),
        columns[1],
    );
}

fn cache_valid(module: &GitModule, pane_count: usize) -> bool {
    let cache = &module.compare_render_cache;
    cache.panes.len() == pane_count
        && cache.page == Some(module.detail_page)
        && cache.page_size == module.detail_page_size
}

fn visible_page_slice<'a, T>(items: &'a [T], module: &GitModule) -> &'a [T] {
    let (start, end) = page_bounds(module, items.len());
    &items[start..end]
}

fn scrolled_lines<'a>(lines: &'a [Line<'static>], module: &GitModule) -> &'a [Line<'static>] {
    let from = (module.detail_scroll as usize).min(lines.len());
    &lines[from..]
}

fn patch_span(span: Span<'static>, style: Style) -> Span<'static> {
    Span::styled(span.content, span.style.patch(style))
}

fn pane_width_for(area: Rect, columns: usize) -> u16 {
    let inner_width = area.width.saturating_sub(CMP_DETAIL_OUTER_BORDER_ROWS);
    inner_width / columns.max(1) as u16
}

fn code_width_for(pane_width: u16) -> u16 {
    pane_width
        .saturating_sub(CMP_GUTTER_WIDTH)
        .saturating_sub(CMP_DETAIL_OUTER_BORDER_ROWS)
}

/// Two-column side-by-side diff view.
pub(super) fn render_compare(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let columns_count = 2usize;
    let pane_width = pane_width_for(area, columns_count);
    module.set_detail_viewport(
        area,
        area.height.saturating_sub(CMP_DETAIL_PANE_BORDER_ROWS),
        code_width_for(pane_width),
    );

    if !cache_valid(module, columns_count) {
        let rows = visible_page_slice(&module.compare_rows, module);
        let old_pane = build_compare_pane(rows, Side::Old);
        let new_pane = build_compare_pane(rows, Side::New);
        module.compare_render_cache = CompareRenderCache {
            panes: vec![old_pane, new_pane],
            page: Some(module.detail_page),
            page_size: module.detail_page_size,
        };
    }
    let max_width = module
        .compare_render_cache
        .panes
        .iter()
        .map(|p| p.max_code_width)
        .max()
        .unwrap_or(0);
    module.set_detail_max_line_width(max_width);

    let active = module.focus == GitFocus::Detail;
    let outer = theme::panel_block(active).title(title_spans(
        ICON_COMPARE,
        CMP_TITLE_COMPARE,
        theme::green(),
        format!(
            " {CMP_TITLE_SEP} {} {CMP_ROWS_UNIT} {CMP_TITLE_SEP} {CMP_HINT}{}",
            module.compare_rows.len(),
            scroll_position_hint(module)
        ),
    ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
        .split(inner);
    let labels = [
        (CMP_TITLE_BEFORE, theme::red()),
        (CMP_TITLE_AFTER, theme::green()),
    ];
    for (idx, (label, color)) in labels.into_iter().enumerate() {
        let pane = &module.compare_render_cache.panes[idx];
        render_pane(
            frame,
            columns[idx],
            label,
            color,
            scrolled_lines(&pane.gutter, module),
            scrolled_lines(&pane.code, module),
            module.detail_horizontal_scroll,
        );
    }
}

fn build_compare_pane(rows: &[CompareRow], side: Side) -> RenderedComparePane {
    let mut gutter = Vec::with_capacity(rows.len());
    let mut code = Vec::with_capacity(rows.len());
    for row in rows {
        let (g, c) = compare_line(row, side);
        gutter.push(g);
        code.push(c);
    }
    let max_code_width = code.iter().map(Line::width).max().unwrap_or(0) as u16;
    RenderedComparePane {
        gutter,
        code,
        max_code_width,
    }
}

fn compare_line(row: &CompareRow, side: Side) -> (Line<'static>, Line<'static>) {
    if row.kind == CompareRowKind::Section {
        let text = row.section.as_deref().unwrap_or_default();
        let blank_gutter = Line::from(CMP_GUTTER_BLANK.repeat(CMP_GUTTER_WIDTH as usize));
        let code = Line::from(Span::styled(
            format!("{CMP_SECTION_INDENT}{text}"),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
        return (blank_gutter, code);
    }

    let no = match side {
        Side::Old => row.old_no,
        Side::New => row.new_no,
    };
    let (_, color, marker, emphasized): (Option<&str>, Color, &str, bool) = match (side, row.kind) {
        (Side::Old, CompareRowKind::Context) => (
            row.old_text.as_deref(),
            theme::fg(),
            CMP_GUTTER_CONTEXT,
            false,
        ),
        (Side::New, CompareRowKind::Context) => (
            row.new_text.as_deref(),
            theme::fg(),
            CMP_GUTTER_CONTEXT,
            false,
        ),
        (Side::Old, CompareRowKind::Modified) => (
            row.old_text.as_deref(),
            theme::orange(),
            CMP_GUTTER_MODIFIED,
            true,
        ),
        (Side::New, CompareRowKind::Modified) => (
            row.new_text.as_deref(),
            theme::orange(),
            CMP_GUTTER_MODIFIED,
            true,
        ),
        (Side::Old, CompareRowKind::Removed) => (
            row.old_text.as_deref(),
            theme::red(),
            CMP_GUTTER_REMOVED,
            true,
        ),
        (Side::New, CompareRowKind::Added) => (
            row.new_text.as_deref(),
            theme::green(),
            CMP_GUTTER_ADDED,
            true,
        ),
        _ => (None, theme::fg_muted(), CMP_GUTTER_FILLER, false),
    };

    let no_label = no.map(|n| n.to_string()).unwrap_or_default();
    let mut gutter = vec![
        Span::styled(
            format!("{marker} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{no_label:>width$} ", width = CMP_GUTTER_NO_WIDTH),
            Style::default().fg(theme::fg_muted()),
        ),
        Span::styled(
            CMP_GUTTER_SEPARATOR,
            Style::default().fg(theme::border_inactive()),
        ),
    ];
    let code_text = match side {
        Side::Old => row.old_text.as_deref(),
        Side::New => row.new_text.as_deref(),
    };
    let mut code = match (
        row.kind,
        code_text,
        row.old_text.as_deref(),
        row.new_text.as_deref(),
    ) {
        (CompareRowKind::Modified, Some(_), Some(old), Some(new)) => {
            modified_code_spans(old, new, side, color)
        }
        (_, Some(code), _, _) => highlight_code(code, color),
        _ => vec![Span::styled(
            CMP_GUTTER_FILLER,
            Style::default().fg(theme::fg_muted()),
        )],
    };
    if emphasized {
        let highlight = Style::default().bg(theme::bg_highlight());
        gutter = gutter
            .into_iter()
            .map(|s| patch_span(s, highlight))
            .collect();
        // Modified lines highlight only the changed word segments; the gutter
        // still marks the whole row so the change stays easy to spot.
        if row.kind != CompareRowKind::Modified {
            code = code.into_iter().map(|s| patch_span(s, highlight)).collect();
        }
    }
    (Line::from(gutter), Line::from(code))
}

fn modified_code_spans(old: &str, new: &str, side: Side, color: Color) -> Vec<Span<'static>> {
    let (old_segs, new_segs) = word_diff_segments(old, new);
    let segments = match side {
        Side::Old => &old_segs,
        Side::New => &new_segs,
    };
    let mut spans = Vec::new();
    for seg in segments {
        let fg = if seg.changed { color } else { theme::fg() };
        let mut piece = highlight_code(seg.text, fg);
        if seg.changed {
            let highlight = Style::default().bg(theme::bg_highlight());
            piece = piece
                .into_iter()
                .map(|s| patch_span(s, highlight))
                .collect();
        }
        spans.extend(piece);
    }
    spans
}

/// Three-column merge conflict view (ours / result / theirs).
pub(super) fn render_conflict(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    if module.conflict_sides.is_none() {
        return;
    }
    let columns_count = 3usize;
    let pane_width = pane_width_for(area, columns_count);
    module.set_detail_viewport(
        area,
        area.height.saturating_sub(CMP_DETAIL_PANE_BORDER_ROWS),
        code_width_for(pane_width),
    );

    if !cache_valid(module, columns_count) {
        let sides = module.conflict_sides.clone().unwrap_or_default();
        let from = page_bounds(module, sides.line_count());
        let panes: [(&[String], bool); 3] = [
            (&sides.ours, false),
            (&sides.result, true),
            (&sides.theirs, false),
        ];
        let cached = panes
            .into_iter()
            .map(|(lines, is_result)| {
                let slice = visible_page_slice(lines, module);
                build_conflict_pane(slice, from.0 + 1, is_result)
            })
            .collect();
        module.compare_render_cache = CompareRenderCache {
            panes: cached,
            page: Some(module.detail_page),
            page_size: module.detail_page_size,
        };
    }
    let max_width = module
        .compare_render_cache
        .panes
        .iter()
        .map(|p| p.max_code_width)
        .max()
        .unwrap_or(0);
    module.set_detail_max_line_width(max_width);

    let (path, line_count) = module
        .conflict_sides
        .as_ref()
        .map(|s| (s.path.clone(), s.line_count()))
        .unwrap_or_default();
    let active = module.focus == GitFocus::Detail;
    let hunk_info = module
        .conflict_sides
        .as_ref()
        .map(|sides| {
            let hunks = parse_conflict_hunks(&sides.result);
            if hunks.is_empty() {
                String::new()
            } else {
                format!(
                    " {CMP_TITLE_SEP}{HUNK_CONFLICT_PREFIX}{}/{}",
                    module.conflict_hunk.min(hunks.len() - 1) + 1,
                    hunks.len()
                )
            }
        })
        .unwrap_or_default();
    let outer = theme::panel_block(active).title(title_spans(
        ICON_CONFLICT,
        CMP_TITLE_CONFLICT,
        theme::orange(),
        format!(
            " {CMP_TITLE_SEP} {} {CMP_TITLE_SEP} {} {CMP_TITLE_SEP} {CONFLICT_HUNK_HINT}{hunk_info}{}",
            path,
            line_count,
            scroll_position_hint(module)
        ),
    ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
        ])
        .split(inner);
    let labels = [
        (CMP_TITLE_OURS, theme::cyan()),
        (CMP_TITLE_RESULT, theme::yellow()),
        (CMP_TITLE_THEIRS, theme::green()),
    ];
    for (idx, (label, color)) in labels.into_iter().enumerate() {
        let pane = &module.compare_render_cache.panes[idx];
        render_pane(
            frame,
            columns[idx],
            label,
            color,
            scrolled_lines(&pane.gutter, module),
            scrolled_lines(&pane.code, module),
            module.detail_horizontal_scroll,
        );
    }
}

fn build_conflict_pane(lines: &[String], first_no: usize, is_result: bool) -> RenderedComparePane {
    let mut gutter = Vec::with_capacity(lines.len());
    let mut code = Vec::with_capacity(lines.len());
    for (idx, text) in lines.iter().enumerate() {
        let (g, c) = conflict_line(text, first_no + idx, is_result);
        gutter.push(g);
        code.push(c);
    }
    let max_code_width = code.iter().map(Line::width).max().unwrap_or(0) as u16;
    RenderedComparePane {
        gutter,
        code,
        max_code_width,
    }
}

fn conflict_line(text: &str, no: usize, is_result: bool) -> (Line<'static>, Line<'static>) {
    let marker = is_result
        && (text.starts_with(CMP_CONFLICT_MARK_OURS)
            || text.starts_with(CMP_CONFLICT_MARK_SEP)
            || text.starts_with(CMP_CONFLICT_MARK_THEIRS));
    let color = if marker { theme::orange() } else { theme::fg() };
    let gutter = vec![
        Span::styled(
            format!("{CMP_GUTTER_CONTEXT} "),
            Style::default().fg(theme::fg_muted()),
        ),
        Span::styled(
            format!("{no:>width$} ", width = CMP_GUTTER_NO_WIDTH),
            Style::default().fg(theme::fg_muted()),
        ),
        Span::styled(
            CMP_GUTTER_SEPARATOR,
            Style::default().fg(theme::border_inactive()),
        ),
    ];
    let mut code = highlight_code(text, color);
    if marker {
        let highlight = Style::default()
            .fg(theme::orange())
            .bg(theme::bg_highlight());
        let gutter: Vec<Span<'static>> = gutter
            .into_iter()
            .map(|s| patch_span(s, highlight))
            .collect();
        code = code.into_iter().map(|s| patch_span(s, highlight)).collect();
        return (Line::from(gutter), Line::from(code));
    }
    (Line::from(gutter), Line::from(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compare_line_modified_is_emphasized() {
        let row = CompareRow {
            kind: CompareRowKind::Modified,
            old_no: Some(3),
            new_no: Some(3),
            old_text: Some("let a = 1;".to_string()),
            new_text: Some("let a = 2;".to_string()),
            section: None,
        };
        let (gutter, code) = compare_line(&row, Side::Old);
        assert!(
            gutter
                .spans
                .iter()
                .all(|s| s.style.bg == Some(theme::bg_highlight()))
        );
        assert_eq!(gutter.spans[0].content, format!("{} ", CMP_GUTTER_MODIFIED));
        let code_text: String = code.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(code_text, "let a = 1;");
        assert!(
            code.spans
                .iter()
                .any(|s| s.content == "1" && s.style.bg == Some(theme::bg_highlight()))
        );
        assert!(
            code.spans
                .iter()
                .any(|s| s.content == "let" && s.style.bg.is_none())
        );
    }

    #[test]
    fn test_compare_line_filler_has_no_code() {
        let row = CompareRow {
            kind: CompareRowKind::Added,
            old_no: None,
            new_no: Some(7),
            old_text: None,
            new_text: Some("new line".to_string()),
            section: None,
        };
        let (_, code) = compare_line(&row, Side::Old);
        assert!(code.spans.iter().any(|s| s.content == CMP_GUTTER_FILLER));
    }

    #[test]
    fn test_conflict_marker_is_highlighted() {
        let sides = ConflictSides {
            path: "a.txt".to_string(),
            ours: vec!["ours".to_string()],
            result: vec![CMP_CONFLICT_MARK_OURS.to_string()],
            theirs: vec!["theirs".to_string()],
        };
        assert_eq!(sides.line_count(), 1);
        let (gutter, code) = conflict_line(&sides.result[0], 1, true);
        assert!(
            gutter
                .spans
                .iter()
                .chain(code.spans.iter())
                .all(|s| s.style.bg == Some(theme::bg_highlight()))
        );
    }

    #[tokio::test]
    async fn test_scroll_position_hint_reflects_offset() {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let mut module = GitModule::new(&tx);
        assert_eq!(scroll_position_hint(&module), "");
        module.detail_max_line_width = 100;
        module.detail_code_width = 40;
        assert!(scroll_position_hint(&module).contains(CMP_HSCROLL_ARROW_RIGHT));
        module.scroll_detail_horizontal(60);
        assert!(scroll_position_hint(&module).contains(CMP_HSCROLL_ARROW_LEFT));
        assert!(!scroll_position_hint(&module).contains(CMP_HSCROLL_ARROW_RIGHT));
    }
}
