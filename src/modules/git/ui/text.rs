//! Terminal-safe rendering for arbitrary Git text.
//!
//! Git blobs, commit messages and other external strings may contain tabs and
//! control characters. ratatui treats a tab as zero-width and passes it to the
//! terminal unchanged, where it advances to the next tab stop and shifts the
//! rest of the row over neighbouring cells. Normalizing the text before it
//! reaches a [`ratatui::text::Span`] keeps every character at a predictable
//! display width.

use ratatui::text::Span;
use unicode_width::UnicodeWidthChar;

use super::super::constants::{CMP_CONTROL_PLACEHOLDER, CMP_TAB_CHAR, CMP_TAB_WIDTH};

/// Expand tabs to spaces up to the next tab stop and replace every other
/// control character with a single-width placeholder.
pub(super) fn sanitize_line(text: &str) -> String {
    if !text.chars().any(char::is_control) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + CMP_TAB_WIDTH);
    let mut col = 0usize;
    for ch in text.chars() {
        if ch == CMP_TAB_CHAR {
            let spaces = CMP_TAB_WIDTH - (col % CMP_TAB_WIDTH);
            out.extend(std::iter::repeat_n(CMP_CONTROL_PLACEHOLDER, spaces));
            col += spaces;
        } else if ch.is_control() {
            out.push(CMP_CONTROL_PLACEHOLDER);
            col += 1;
        } else {
            out.push(ch);
            col += ch.width().unwrap_or(0);
        }
    }
    out
}

/// Drop the first `skip` display columns from a row of styled spans, used for
/// horizontal scrolling of narrow single-line lists.
pub(super) fn scroll_spans_left(spans: Vec<Span<'static>>, skip: usize) -> Vec<Span<'static>> {
    if skip == 0 {
        return spans;
    }
    let mut remaining = skip;
    let mut out = Vec::with_capacity(spans.len());
    for span in spans {
        if remaining == 0 {
            out.push(span);
            continue;
        }
        let text = span.content.into_owned();
        let mut acc = 0usize;
        let mut cut = text.len();
        for (idx, ch) in text.char_indices() {
            let width = ch.width().unwrap_or(0);
            if acc + width > remaining {
                cut = if acc < remaining {
                    idx + ch.len_utf8()
                } else {
                    idx
                };
                break;
            }
            acc += width;
        }
        remaining = remaining.saturating_sub(acc);
        let piece = &text[cut..];
        if !piece.is_empty() {
            out.push(Span::styled(piece.to_string(), span.style));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_line_leaves_plain_text_untouched() {
        assert_eq!(sanitize_line("let x = 1;"), "let x = 1;");
        assert_eq!(sanitize_line("中文 ok"), "中文 ok");
    }

    #[test]
    fn test_sanitize_line_expands_tabs_to_tab_stops() {
        assert_eq!(sanitize_line("\tx"), "    x");
        assert_eq!(sanitize_line("a\tb"), "a   b");
        assert_eq!(sanitize_line("1234\tx"), "1234    x");
        assert_eq!(sanitize_line("ab\t\tx"), "ab      x");
    }

    #[test]
    fn test_sanitize_line_uses_display_width_for_tab_stops() {
        // Two CJK cells advance the column by two, so two spaces reach the stop.
        assert_eq!(sanitize_line("中\tx"), "中  x");
    }

    #[test]
    fn test_scroll_spans_left_skips_across_spans_by_display_width() {
        use ratatui::style::{Color, Style};
        let spans = vec![
            Span::styled(" M ".to_string(), Style::default().fg(Color::Red)),
            Span::styled(" hi.txt".to_string(), Style::default().fg(Color::Green)),
        ];
        let out = scroll_spans_left(spans.clone(), 1);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].content, "M ");
        assert_eq!(out[1].content, " hi.txt");
        assert_eq!(out[0].style.fg, Some(Color::Red));

        let out = scroll_spans_left(spans.clone(), 4);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].content, "hi.txt");
        assert_eq!(out[0].style.fg, Some(Color::Green));

        let out = scroll_spans_left(spans, 100);
        assert!(out.is_empty());
    }

    #[test]
    fn test_scroll_spans_left_handles_wide_chars() {
        let spans = vec![Span::raw("中文字".to_string())];
        let out = scroll_spans_left(spans, 2);
        assert_eq!(out[0].content, "文字");
    }

    #[test]
    fn test_sanitize_line_replaces_other_control_chars() {
        let out = sanitize_line("a\r\x1b[31mb\u{7f}c");
        assert!(!out.chars().any(char::is_control));
        assert_eq!(out, format!("a{0}{0}[31mb{0}c", CMP_CONTROL_PLACEHOLDER));
    }
}
