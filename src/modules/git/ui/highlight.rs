use crate::theme;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// Highlight a single diff line with token-level colors.
/// Tracks whether we are inside the old/new side of a hunk so that
/// `---`/`+++` file headers aren't confused with deleted/added lines.
pub(super) fn highlight_diff_line(
    line: &str,
    old_file: &mut bool,
    new_file: &mut bool,
) -> Line<'static> {
    // Special metadata lines
    if line.starts_with("diff --git") {
        *old_file = false;
        *new_file = false;
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if line.starts_with("index ") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    if line.starts_with("@@") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if line.starts_with("--- ") {
        *old_file = true;
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if line.starts_with("+++ ") {
        *new_file = true;
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if line.starts_with("commit ") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if line.starts_with("Author:") || line.starts_with("Date:") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    if line.starts_with("Merge:") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    if line.starts_with("new file mode") || line.starts_with("deleted file mode") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    if line.starts_with("\\ No newline at end of file") {
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        ));
    }
    if line.starts_with("---") && line.len() > 3 {
        *old_file = true;
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if line.starts_with("+++") && line.len() > 3 {
        *new_file = true;
        return Line::from(Span::styled(
            line.to_string(),
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ));
    }

    // Added / removed lines
    let mut chars = line.chars();
    let first = chars.next();
    match first {
        Some('+') => {
            let rest: String = chars.collect();
            let mut spans = vec![Span::styled(
                "+",
                Style::default()
                    .fg(theme::green())
                    .add_modifier(Modifier::BOLD),
            )];
            spans.extend(highlight_code(&rest, theme::green()));
            Line::from(spans)
        }
        Some('-') => {
            let rest: String = chars.collect();
            let mut spans = vec![Span::styled(
                "-",
                Style::default()
                    .fg(theme::red())
                    .add_modifier(Modifier::BOLD),
            )];
            spans.extend(highlight_code(&rest, theme::red()));
            Line::from(spans)
        }
        Some(' ') => {
            let rest: String = chars.collect();
            let mut spans = vec![Span::styled(" ", Style::default())];
            spans.extend(highlight_code(&rest, theme::fg()));
            Line::from(spans)
        }
        _ => {
            let mut spans = Vec::new();
            spans.extend(highlight_code(line, theme::fg()));
            Line::from(spans)
        }
    }
}

/// Language-agnostic token highlighting for a single line of code.
/// Colors strings, numbers, comments and keywords while preserving the
/// caller-provided base color for everything else.
pub(super) fn highlight_code(line: &str, base: Color) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut i = 0;
    let mut buf = String::new();

    let flush = |buf: &mut String, spans: &mut Vec<Span<'static>>| {
        if !buf.is_empty() {
            spans.push(Span::styled(std::mem::take(buf), Style::default().fg(base)));
        }
    };

    while i < n {
        let c = chars[i];

        // Line comments (//, # at start or after whitespace, -- )
        let is_comment = (c == '/' && i + 1 < n && chars[i + 1] == '/')
            || (c == '#' && (i == 0 || chars[i - 1].is_whitespace()))
            || (c == '-'
                && i + 1 < n
                && chars[i + 1] == '-'
                && (i == 0 || chars[i - 1].is_whitespace()));
        if is_comment {
            flush(&mut buf, &mut spans);
            let rest: String = chars[i..].iter().collect();
            spans.push(Span::styled(
                rest,
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::ITALIC),
            ));
            break;
        }

        // Strings
        if c == '"' || c == '\'' || c == '`' {
            let quote = c;
            flush(&mut buf, &mut spans);
            let mut s = String::new();
            s.push(quote);
            i += 1;
            while i < n {
                let ch = chars[i];
                s.push(ch);
                i += 1;
                if ch == '\\' && i < n {
                    s.push(chars[i]);
                    i += 1;
                    continue;
                }
                if ch == quote {
                    break;
                }
            }
            spans.push(Span::styled(s, Style::default().fg(theme::orange())));
            continue;
        }

        // Numbers
        if c.is_ascii_digit()
            && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_'))
        {
            flush(&mut buf, &mut spans);
            let mut num = String::new();
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_')
            {
                num.push(chars[i]);
                i += 1;
            }
            spans.push(Span::styled(num, Style::default().fg(theme::magenta())));
            continue;
        }

        // Identifiers / keywords
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if is_keyword(&word) {
                flush(&mut buf, &mut spans);
                spans.push(Span::styled(
                    word,
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ));
            } else if word.chars().next().is_some_and(|c| c.is_uppercase()) && word.len() > 1 {
                // Likely a type name
                flush(&mut buf, &mut spans);
                spans.push(Span::styled(word, Style::default().fg(theme::yellow())));
            } else {
                buf.push_str(&word);
            }
            continue;
        }

        buf.push(c);
        i += 1;
    }
    flush(&mut buf, &mut spans);
    if spans.is_empty() {
        spans.push(Span::styled(line.to_string(), Style::default().fg(base)));
    }
    spans
}

pub(super) fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "fn" | "let"
            | "mut"
            | "pub"
            | "use"
            | "mod"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "for"
            | "while"
            | "loop"
            | "if"
            | "else"
            | "match"
            | "return"
            | "async"
            | "await"
            | "const"
            | "static"
            | "type"
            | "where"
            | "self"
            | "Self"
            | "super"
            | "crate"
            | "def"
            | "class"
            | "import"
            | "from"
            | "function"
            | "var"
            | "new"
            | "true"
            | "false"
            | "True"
            | "False"
            | "None"
            | "null"
            | "nil"
            | "export"
            | "default"
            | "interface"
            | "extends"
            | "package"
            | "func"
            | "go"
            | "defer"
            | "chan"
            | "range"
            | "select"
            | "case"
    )
}
