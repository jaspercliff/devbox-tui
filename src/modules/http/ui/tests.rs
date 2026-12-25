use super::*;

#[test]
fn test_highlight_search_span() {
    let span = Span::styled("  \"note\": \"needle here\",".to_string(), Style::default());
    let out = highlight_search_span(&span, "needle");
    let texts: Vec<&str> = out.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(texts, vec!["  \"note\": \"", "needle", " here\","]);
    assert_eq!(out[1].style.bg, Some(theme::orange()));

    // Multiple occurrences within one span.
    let span = Span::raw("needle-needle");
    let out = highlight_search_span(&span, "needle");
    let texts: Vec<&str> = out.iter().map(|s| s.content.as_ref()).collect();
    assert_eq!(texts, vec!["needle", "-", "needle"]);
}
