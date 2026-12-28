use super::*;
use crate::click::{self, Click};

const SENDING_MESSAGE: &str = "Sending request...";
const NO_RESPONSE: &str = "No response yet.";

pub(crate) fn render_response_pane(module: &HttpModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 3, 0));
    let active = module.focus == HttpFocus::Response;

    // Response tabs sit in the top border: " Body " and " Headers ".
    let body_w = "Body".len() as u16 + 2;
    let headers_w = "Headers".len() as u16 + 2;
    click::add(
        Rect {
            x: area.x.saturating_add(2),
            y: area.y,
            width: body_w,
            height: 1,
        },
        Click::Module(RESPONSE_TAB, 0, 0),
    );
    click::add(
        Rect {
            x: area.x.saturating_add(2 + body_w + 1),
            y: area.y,
            width: headers_w,
            height: 1,
        },
        Click::Module(RESPONSE_TAB, 1, 0),
    );

    let mut title_spans = vec![
        Span::raw(" "),
        pill("Body".to_string(), module.response_tab == ResponseTab::Body),
        Span::raw(" "),
        pill(
            "Headers".to_string(),
            module.response_tab == ResponseTab::Headers,
        ),
    ];

    if let Some(resp) = &module.response {
        let status_color = match resp.status {
            200..=299 => theme::green(),
            300..=399 => theme::cyan(),
            400..=499 => theme::yellow(),
            _ => theme::red(),
        };
        title_spans.push(Span::raw(" "));
        title_spans.push(Span::styled(
            format!(" {} {} ", resp.status, resp.status_text),
            Style::default()
                .bg(status_color)
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
        title_spans.push(Span::styled(
            format!(
                " {} ms  {} ",
                resp.duration_ms,
                format_size(resp.size_bytes)
            ),
            Style::default().fg(theme::fg_muted()),
        ));
    }

    if module.input_mode == InputMode::SearchingResponse || !module.response_search.is_empty() {
        title_spans.push(Span::styled("│ /", Style::default().fg(theme::orange())));
        title_spans.push(Span::styled(
            format!(
                "{}{} ",
                module.response_search,
                if module.input_mode == InputMode::SearchingResponse {
                    "▏"
                } else {
                    ""
                }
            ),
            Style::default()
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ));
        let total = module.response_matches().len();
        if total > 0 {
            let pos = module
                .response_match_pos
                .map(|p| (p + 1).min(total))
                .unwrap_or(0);
            title_spans.push(Span::styled(
                format!("[{pos}/{total}] "),
                Style::default().fg(theme::orange()),
            ));
        } else if !module.response_search.trim().is_empty() {
            title_spans.push(Span::styled("[0/0] ", Style::default().fg(theme::red())));
        }
    }

    let block = theme::panel_block(active).title(Line::from(title_spans));

    if module.is_sending {
        let p = Paragraph::new(SENDING_MESSAGE)
            .style(Style::default().fg(theme::yellow()))
            .block(block);
        frame.render_widget(p, area);
        return;
    }

    if let Some(err) = &module.response_error {
        let p = Paragraph::new(format!("Error: {err}"))
            .style(Style::default().fg(theme::red()))
            .block(block)
            .wrap(Wrap { trim: false });
        frame.render_widget(p, area);
        return;
    }

    let Some(resp) = &module.response else {
        let p = Paragraph::new(NO_RESPONSE)
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        frame.render_widget(p, area);
        return;
    };

    match module.response_tab {
        ResponseTab::Body => {
            let content = resp.pretty_json.as_deref().unwrap_or(&resp.body);
            let q = module.response_search.trim().to_lowercase();
            let is_json = resp.pretty_json.is_some();
            let lines: Vec<Line> = content
                .lines()
                .map(|line| {
                    let base = if is_json {
                        highlight_json_line(line)
                    } else {
                        Line::from(line)
                    };
                    if q.is_empty() || !line.to_lowercase().contains(&q) {
                        base
                    } else {
                        let spans: Vec<Span> = base
                            .spans
                            .into_iter()
                            .flat_map(|sp| highlight_search_span(&sp, &q))
                            .collect();
                        Line::from(spans)
                    }
                })
                .collect();

            let p = Paragraph::new(lines)
                .block(block)
                .scroll((module.response_scroll, 0))
                .wrap(Wrap { trim: false });
            frame.render_widget(p, area);
        }
        ResponseTab::Headers => {
            let lines: Vec<Line> = resp
                .headers
                .iter()
                .map(|(k, v)| {
                    Line::from(vec![
                        Span::styled(
                            format!("{k}: "),
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(v.as_str()),
                    ])
                })
                .collect();
            let p = Paragraph::new(lines)
                .block(block)
                .scroll((module.response_scroll, 0))
                .wrap(Wrap { trim: false });
            frame.render_widget(p, area);
        }
    }
}

pub(crate) fn highlight_json_line(line: &str) -> Line<'_> {
    if let Some((left, right)) = line.split_once(':') {
        let trimmed_left = left.trim_start();
        if trimmed_left.starts_with('"') && trimmed_left.ends_with('"') {
            return Line::from(vec![
                Span::styled(left, Style::default().fg(Color::Cyan)),
                Span::raw(":"),
                Span::styled(right, Style::default().fg(json_val_color(right))),
            ]);
        }
    }
    Line::from(Span::styled(
        line,
        Style::default().fg(json_val_color(line)),
    ))
}

pub(crate) fn search_match_style() -> Style {
    Style::default()
        .bg(theme::orange())
        .fg(theme::bg())
        .add_modifier(Modifier::BOLD)
}

/// Splits a single styled span into pieces, highlighting every case-insensitive
/// occurrence of `q` while preserving the span's base style for the rest.
pub(crate) fn highlight_search_span(span: &Span<'_>, q: &str) -> Vec<Span<'static>> {
    let text = span.content.as_ref();
    let lower = text.to_lowercase();
    // Lowercasing can change byte lengths for a few unicode chars; fall back to
    // highlighting the whole span in that rare case.
    if lower.len() != text.len() {
        if lower.contains(q) {
            return vec![Span::styled(text.to_string(), search_match_style())];
        }
        return vec![Span::styled(text.to_string(), span.style)];
    }
    let mut out = Vec::new();
    let mut last = 0usize;
    for (idx, _) in lower.match_indices(q) {
        if idx > last {
            out.push(Span::styled(text[last..idx].to_string(), span.style));
        }
        let end = idx + q.len();
        out.push(Span::styled(
            text[idx..end].to_string(),
            search_match_style(),
        ));
        last = end;
    }
    if last < text.len() {
        out.push(Span::styled(text[last..].to_string(), span.style));
    }
    if out.is_empty() {
        out.push(Span::styled(text.to_string(), span.style));
    }
    out
}

pub(crate) fn json_val_color(s: &str) -> Color {
    let t = s.trim().trim_end_matches(',');
    if t.starts_with('"') {
        theme::green()
    } else if t == "true" || t == "false" {
        theme::yellow()
    } else if t == "null" {
        theme::magenta()
    } else if t
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        && !t.is_empty()
    {
        theme::blue()
    } else {
        theme::fg()
    }
}
