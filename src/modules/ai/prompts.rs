//! Pure prompt builders and output sanitizers for AI-assisted git workflows.
//!
//! Nothing here spawns processes or touches the terminal, so every rule can be
//! unit-tested without a running OpenCode installation.

use super::constants::*;

/// Build the commit message prompt from a unified diff and recent subjects.
pub fn commit_message_prompt(diff: &str, recent_subjects: &[String]) -> String {
    let style = if recent_subjects.is_empty() {
        String::new()
    } else {
        let list = recent_subjects
            .iter()
            .map(|subject| format!("{STYLE_BULLET_PREFIX}{subject}"))
            .collect::<Vec<_>>()
            .join(TEXT_JOINER);
        COMMIT_STYLE_SECTION.replace(PH_STYLE, &list)
    };
    COMMIT_PROMPT
        .replace(PH_STYLE, &style)
        .replace(PH_DIFF, &truncate_diff(diff))
}

/// Build the branch name prompt from a todo title and allowed prefixes.
pub fn todo_branch_prompt(title: &str, prefixes: &[String]) -> String {
    [TODO_BRANCH_PROMPT, BRANCH_PROMPT_RULES]
        .concat()
        .replace(PH_TITLE, title.trim())
        .replace(PH_PREFIXES, &prefixes.join(LIST_ITEM_SEPARATOR))
}

/// Build the branch name prompt from current git changes and allowed prefixes.
pub fn diff_branch_prompt(diff: &str, prefixes: &[String]) -> String {
    [DIFF_BRANCH_PROMPT, BRANCH_PROMPT_RULES]
        .concat()
        .replace(PH_DIFF, &truncate_diff(diff))
        .replace(PH_PREFIXES, &prefixes.join(LIST_ITEM_SEPARATOR))
}

/// Build the diff explain prompt.
pub fn explain_prompt(diff: &str) -> String {
    EXPLAIN_PROMPT.replace(PH_DIFF, &truncate_diff(diff))
}

/// Build the code review prompt.
pub fn review_prompt(diff: &str) -> String {
    REVIEW_PROMPT.replace(PH_DIFF, &truncate_diff(diff))
}

/// Build the PR description prompt from commit list plus diff stat.
pub fn pr_prompt(context: &str) -> String {
    PR_PROMPT.replace(PH_DIFF, &truncate_diff(context))
}

/// Build the subtask-splitting prompt for one todo.
pub fn subtasks_prompt(title: &str, notes: Option<&str>, existing: &[String]) -> String {
    let notes = notes.map(str::trim).filter(|n| !n.is_empty()).unwrap_or("");
    let existing = if existing.is_empty() {
        EMPTY_LIST_MARKER.to_string()
    } else {
        existing.join(LIST_ITEM_SEPARATOR)
    };
    SUBTASKS_PROMPT
        .replace(PH_TITLE, title.trim())
        .replace(PH_NOTES, notes)
        .replace(PH_EXISTING, &existing)
}

/// Parse an AI reply into clean subtask titles (one per line).
pub fn parse_subtask_lines(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut text = line.trim();
        // Strip common Markdown list markers: "- ", "* ", "1. ", "1) ".
        loop {
            let before = text;
            if let Some(rest) = text
                .strip_prefix("- ")
                .or_else(|| text.strip_prefix("* "))
                .or_else(|| text.strip_prefix("• "))
            {
                text = rest.trim();
            }
            if let Some(rest) = strip_ordered_marker(text) {
                text = rest.trim();
            }
            // Strip `- [ ] ` / `[x] ` checkboxes.
            for prefix in ["[ ] ", "[x] ", "[X] "] {
                if let Some(rest) = text.strip_prefix(prefix) {
                    text = rest.trim();
                }
            }
            if text == before {
                break;
            }
        }
        if text.is_empty() || matches!(text, "-" | "*" | "•") || text.starts_with(CODE_FENCE) {
            continue;
        }
        if !out.iter().any(|existing| existing == text) {
            out.push(text.to_string());
        }
    }
    out
}

fn strip_ordered_marker(text: &str) -> Option<&str> {
    let digits = text.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = text.get(digits..)?;
    let rest = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')'))?;
    if !rest.starts_with(' ') {
        return None;
    }
    Some(rest)
}

/// Build the HTTP response analysis prompt from a readable context block.
pub fn http_response_prompt(context: &str) -> String {
    HTTP_RESPONSE_PROMPT.replace(
        PH_CONTEXT,
        &truncate_front_safe(context, AI_MAX_CONTEXT_CHARS),
    )
}

/// Build the Docker log summary prompt (keeps the most recent lines).
pub fn logs_prompt(source: &str, logs: &str) -> String {
    DOCKER_LOGS_PROMPT
        .replace(PH_TITLE, source)
        .replace(PH_CONTEXT, &truncate_tail_safe(logs, AI_MAX_CONTEXT_CHARS))
}

/// Build the GitHub issue / PR summary prompt.
pub fn github_summary_prompt(kind: &str, context: &str) -> String {
    GITHUB_SUMMARY_PROMPT.replace(PH_TITLE, kind).replace(
        PH_CONTEXT,
        &truncate_front_safe(context, AI_MAX_CONTEXT_CHARS),
    )
}

fn truncate_front_safe(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push_str(AI_TRUNCATED_MARKER);
    out
}

fn truncate_tail_safe(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let total = text.chars().count();
    let tail: String = text.chars().skip(total - max_chars).collect();
    format!("{AI_TRUNCATED_TAIL_MARKER}{tail}")
}

/// Keep diffs within a predictable size so prompts stay fast and cheap.
pub fn truncate_diff(diff: &str) -> String {
    if diff.chars().count() <= AI_MAX_DIFF_CHARS {
        return diff.to_string();
    }
    let mut out: String = diff.chars().take(AI_MAX_DIFF_CHARS).collect();
    out.push_str(AI_TRUNCATED_MARKER);
    out
}

/// Normalize a model reply into an editable commit message.
pub fn sanitize_commit_message(raw: &str) -> String {
    let mut lines: Vec<String> = raw
        .lines()
        .map(|line| line.trim_end().to_string())
        .collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    if lines
        .first()
        .is_some_and(|line| line.trim_start().starts_with(CODE_FENCE))
    {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    if lines
        .last()
        .is_some_and(|line| line.trim().starts_with(CODE_FENCE))
    {
        lines.pop();
    }
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }

    let mut text = lines.join(TEXT_JOINER).trim().to_string();
    loop {
        let before = text.clone();
        text = strip_wrapping_quotes(&text);
        for prefix in COMMIT_LABEL_PREFIXES {
            if let Some(rest) = text.strip_prefix(prefix) {
                text = rest.trim_start().to_string();
            }
        }
        text = text.trim().to_string();
        if text == before {
            break;
        }
    }
    // A draft is a single editable input line: drop any body the model added
    // and keep the subject within the modal's visible width.
    let subject = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    truncate_to_width(subject, AI_COMMIT_SUBJECT_MAX_WIDTH)
}

/// Terminal cell width used by the TUI (ASCII = 1, CJK / emoji = 2).
pub fn display_width(text: &str) -> usize {
    text.chars().map(char_cells).sum()
}

fn char_cells(c: char) -> usize {
    if c.is_ascii() { 1 } else { 2 }
}

/// Truncate to at most `max_width` cells without splitting a character.
pub fn truncate_to_width(text: &str, max_width: usize) -> String {
    if display_width(text) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut width = 0;
    for c in text.chars() {
        let cells = char_cells(c);
        if width + cells > max_width {
            break;
        }
        out.push(c);
        width += cells;
    }
    out.trim_end().to_string()
}

/// Normalize a model reply into a lowercase, `prefix/kebab-slug` friendly name.
pub fn sanitize_branch_name(raw: &str) -> String {
    let line = raw
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let line = strip_wrapping_quotes(line);

    let mut out = String::new();
    let mut prev_dash = false;
    for c in line.chars().flat_map(char::to_lowercase) {
        let mapped = if c.is_ascii_alphanumeric() || BRANCH_ALLOWED_EXTRA.contains(&c) {
            c
        } else {
            DASH_CHAR
        };
        if mapped == DASH_CHAR {
            if prev_dash {
                continue;
            }
            prev_dash = true;
        } else {
            prev_dash = false;
        }
        out.push(mapped);
    }
    // Trim separators around `/` and collapse empty path segments.
    let mut normalized = out;
    loop {
        let next = normalized
            .replace(DASH_SLASH, SLASH_STR)
            .replace(SLASH_DASH, SLASH_STR);
        if next == normalized {
            break;
        }
        normalized = next;
    }
    normalized
        .split(SLASH_CHAR)
        .map(|segment| truncate_branch_segment(segment.trim_matches(DASH_CHAR)))
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join(SLASH_STR)
}

/// Keep a kebab-case segment short enough to stay editable, cutting on a word
/// boundary when possible. Segments are lowercase ASCII at this point.
fn truncate_branch_segment(segment: &str) -> String {
    if segment.len() <= AI_BRANCH_SEGMENT_MAX_CHARS {
        return segment.to_string();
    }
    let head = &segment[..AI_BRANCH_SEGMENT_MAX_CHARS];
    let cut = head
        .rfind(DASH_CHAR)
        .filter(|idx| *idx > 0)
        .unwrap_or(head.len());
    head[..cut].trim_matches(DASH_CHAR).to_string()
}

fn strip_wrapping_quotes(text: &str) -> String {
    let mut current = text.trim();
    loop {
        let mut chars = current.chars();
        let (Some(first), Some(last)) = (chars.next(), chars.next_back()) else {
            break;
        };
        if first == last && WRAPPING_QUOTES.contains(&first) && current.chars().count() >= 2 {
            current = current[first.len_utf8()..current.len() - last.len_utf8()].trim();
        } else {
            break;
        }
    }
    current.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subjects() -> Vec<String> {
        vec!["feat: 旧的提交".to_string(), "fix: 修复问题".to_string()]
    }

    #[test]
    fn commit_prompt_contains_diff_and_style() {
        let prompt = commit_message_prompt("diff --git a/x b/x", &subjects());
        assert!(prompt.contains("diff --git a/x b/x"));
        assert!(prompt.contains("- feat: 旧的提交"));
        assert!(prompt.contains("提交信息"));
    }

    #[test]
    fn commit_prompt_skips_style_when_no_history() {
        let prompt = commit_message_prompt("diff", &[]);
        assert!(!prompt.contains("仅作风格参考"));
        assert!(prompt.contains("diff"));
    }

    #[test]
    fn diff_is_truncated_with_marker() {
        let big = "a".repeat(AI_MAX_DIFF_CHARS + 10);
        let truncated = truncate_diff(&big);
        assert!(truncated.ends_with(AI_TRUNCATED_MARKER));
        assert_eq!(
            truncated.chars().count(),
            AI_MAX_DIFF_CHARS + AI_TRUNCATED_MARKER.chars().count()
        );
    }

    #[test]
    fn branch_prompts_include_title_and_prefixes() {
        let prefixes = vec!["feat".to_string(), "fix".to_string()];
        let todo = todo_branch_prompt(" 支持登录 ", &prefixes);
        assert!(todo.contains("支持登录"));
        assert!(todo.contains("feat, fix"));
        let diff = diff_branch_prompt("+hello", &prefixes);
        assert!(diff.contains("+hello"));
        assert!(diff.contains("feat, fix"));
    }

    #[test]
    fn sanitize_commit_strips_fences_quotes_and_labels() {
        let raw = "```\n提交信息：\"feat: 新增 AI 提交信息\"\n```";
        assert_eq!(sanitize_commit_message(raw), "feat: 新增 AI 提交信息");
        let multi = "feat: 标题\n\n正文第一行\n正文第二行\n";
        assert_eq!(sanitize_commit_message(multi), "feat: 标题");
    }

    #[test]
    fn sanitize_commit_keeps_subject_within_visible_width() {
        let long_ascii = format!("feat: {}", "a".repeat(120));
        let out = sanitize_commit_message(&long_ascii);
        assert!(!out.contains('\n'));
        assert_eq!(display_width(&out), AI_COMMIT_SUBJECT_MAX_WIDTH);

        let long_cjk = format!("feat: {}", "改".repeat(60));
        let out = sanitize_commit_message(&long_cjk);
        assert!(display_width(&out) <= AI_COMMIT_SUBJECT_MAX_WIDTH);
        assert!(out.starts_with("feat: "));
    }

    #[test]
    fn sanitize_branch_truncates_long_segment_on_word_boundary() {
        let long_word = format!("feat/{}", "a".repeat(80));
        let out = sanitize_branch_name(&long_word);
        assert_eq!(
            out,
            format!("feat/{}", "a".repeat(AI_BRANCH_SEGMENT_MAX_CHARS))
        );

        let long_phrase = format!("feat/{}", "add-user-login-page-".repeat(5));
        let out = sanitize_branch_name(&long_phrase);
        let slug = out.strip_prefix("feat/").expect("prefix kept");
        assert!(slug.len() <= AI_BRANCH_SEGMENT_MAX_CHARS);
        assert!(!slug.ends_with('-'));
        assert!(!slug.contains("--"));
    }

    #[test]
    fn parse_subtask_lines_strips_markers_dedups_and_skips_fences() {
        let raw = "```\n- 写测试\n* 写测试\n1. 改文档\n2) 检查编译\n- [ ] 提交 PR\n```\n\n- \n";
        assert_eq!(
            parse_subtask_lines(raw),
            vec![
                "写测试".to_string(),
                "改文档".to_string(),
                "检查编译".to_string(),
                "提交 PR".to_string(),
            ]
        );
    }

    #[test]
    fn subtasks_prompt_embeds_title_notes_and_existing() {
        let prompt = subtasks_prompt("支持登录", Some("用 OAuth"), &["写测试".to_string()]);
        assert!(prompt.contains("支持登录"));
        assert!(prompt.contains("用 OAuth"));
        assert!(prompt.contains("写测试"));
        let empty = subtasks_prompt("t", None, &[]);
        assert!(empty.contains(EMPTY_LIST_MARKER));
    }

    #[test]
    fn logs_prompt_keeps_the_tail_when_truncated() {
        let logs = format!(
            "OLD-MARKER\n{}TAIL-MARKER",
            "x".repeat(AI_MAX_CONTEXT_CHARS)
        );
        let prompt = logs_prompt("web", &logs);
        assert!(prompt.contains("web"));
        assert!(prompt.contains("TAIL-MARKER"));
        assert!(!prompt.contains("OLD-MARKER"));
        assert!(prompt.contains(AI_TRUNCATED_TAIL_MARKER.trim()));
    }

    #[test]
    fn http_and_github_prompts_embed_context() {
        let http = http_response_prompt("\"status\": 500");
        assert!(http.contains("\"status\": 500"));
        let gh = github_summary_prompt("GitHub Issue", "issue body");
        assert!(gh.contains("GitHub Issue"));
        assert!(gh.contains("issue body"));
    }

    #[test]
    fn sanitize_branch_takes_first_line_and_normalizes() {
        assert_eq!(
            sanitize_branch_name("`feat/Add User Login`\n说明文字"),
            "feat/add-user-login"
        );
        assert_eq!(
            sanitize_branch_name("  FEAT / Add__Login "),
            "feat/add-login"
        );
        assert_eq!(sanitize_branch_name("/fix//crash/"), "fix/crash");
    }
}
