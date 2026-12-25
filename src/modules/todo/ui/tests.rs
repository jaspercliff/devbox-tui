use super::super::{TodoItem, TodoStatus};
use super::board::item_line;
use super::helpers::truncate_chars;

fn test_item(status: TodoStatus, collection: Option<&str>) -> TodoItem {
    TodoItem {
        id: 1,
        title: "任务".to_string(),
        status,
        tags: vec![],
        created_at: String::new(),
        completed_at: Some("2026-12-24 16:00".to_string()),
        archived_at: None,
        collection: collection.map(|s| s.to_string()),
        remind_at: None,
        remind_fired: false,
        remind_repeat: None,
    }
}

#[test]
fn test_item_line_shows_status_and_collection_without_priority() {
    let item = test_item(TodoStatus::Done, Some("工作"));
    let line = item_line(&item, true, true);
    assert!(line.spans.iter().any(|s| s.content.contains("任务")));
    assert!(line.spans.iter().any(|s| s.content.contains("✓")));
    assert!(line.spans.iter().any(|s| s.content.contains("▌")));
    assert!(line.spans.iter().any(|s| s.content.contains("@工作")));
    assert!(!line.spans.iter().any(|s| s.content.trim() == "高"));

    // Collection badge is hidden when already inside a collection view.
    let line = item_line(&item, false, false);
    assert!(!line.spans.iter().any(|s| s.content.contains("@工作")));
}

#[test]
fn test_truncate_chars() {
    assert_eq!(truncate_chars("abcdef", 4), "abc…");
    assert_eq!(truncate_chars("abc", 4), "abc");
    assert_eq!(truncate_chars("abc", 0), "");
}
