use super::*;

#[test]
fn test_highlight_log_line_splits_matches() {
    let spans = highlight_log_line("GET /api GET", "get", false);
    let texts: Vec<String> = spans.iter().map(|s| s.content.to_string()).collect();
    assert_eq!(texts, vec!["GET", " /api ", "GET"]);
    assert!(spans[0].style.bg.is_some());

    let current = highlight_log_line("GET /api GET", "get", true);
    assert_eq!(current[0].style.bg, Some(theme::yellow()));

    let plain = highlight_log_line("no match", "zzz", false);
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].content, "no match");
}

#[test]
fn test_truncate_chars() {
    assert_eq!(truncate_chars("hello", 10), "hello");
    assert_eq!(truncate_chars("hello world", 6), "hello…");
}
