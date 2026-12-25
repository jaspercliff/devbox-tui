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

#[test]
fn test_file_browser_copy_targets_dedup_and_fallback() {
    let mut browser = crate::modules::docker::FileBrowserState {
        container_id: "c1".to_string(),
        container_name: "web".to_string(),
        current_dir: "/etc".to_string(),
        entries: vec![],
        selected: 0,
        marked: std::collections::HashSet::new(),
        status: None,
        loading: false,
        dest_dir: std::path::PathBuf::from("/tmp"),
        request_id: 1,
    };
    assert!(browser.copy_targets().is_empty());

    browser
        .entries
        .push(crate::modules::docker::client::ContainerFileEntry {
            name: "hosts".to_string(),
            path: "/etc/hosts".to_string(),
            is_dir: false,
            is_symlink: false,
            link_target: None,
            size: Some(10),
        });
    assert_eq!(browser.copy_targets(), vec!["/etc/hosts"]);

    browser.marked.insert("/etc".to_string());
    browser.marked.insert("/etc/hosts".to_string());
    browser.marked.insert("/var/log".to_string());
    assert_eq!(
        browser.copy_targets(),
        vec!["/etc".to_string(), "/var/log".to_string()]
    );
}
