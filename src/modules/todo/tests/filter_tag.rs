use super::*;
use crate::modules::todo::*;

#[test]
fn test_filter_live_case_insensitive_enter_and_esc() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "Fix Docker bug", TodoStatus::Todo),
        item(2, "fix CI", TodoStatus::InProgress),
        item(3, "Write docs", TodoStatus::Todo),
    ]);
    m.handle_key(key(KeyCode::Char('/')), &tx);
    assert!(matches!(m.modal, TodoModal::Filter { .. }));
    type_chars(&mut m, "FIX", &tx);
    // Filtering is live while typing and matches ASCII case-insensitively.
    assert_eq!(m.filter, "FIX");
    assert_eq!(m.visible_items().len(), 2);
    assert!(matches!(m.modal, TodoModal::Filter { .. }));
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.visible_items().len(), 2);
    assert!(m.status_context().ends_with(" · /FIX"));
    // Esc in normal mode clears the active filter.
    m.handle_key(key(KeyCode::Esc), &tx);
    assert!(m.filter.is_empty());
    assert_eq!(m.visible_items().len(), 3);
}

#[test]
fn test_filter_cancel_restores_previous_query() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "alpha task", TodoStatus::Todo),
        item(2, "beta task", TodoStatus::Todo),
    ]);
    m.handle_key(key(KeyCode::Char('/')), &tx);
    type_chars(&mut m, "alpha", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.visible_items().len(), 1);

    // Reopening `/` starts from the current filter; Esc restores it.
    m.handle_key(key(KeyCode::Char('/')), &tx);
    for _ in 0..5 {
        m.handle_key(key(KeyCode::Backspace), &tx);
    }
    assert_eq!(m.visible_items().len(), 2);
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.filter, "alpha");
    assert_eq!(m.visible_items().len(), 1);
}

#[test]
fn test_filter_in_archive_view() {
    let mut old_bug = item(1, "old bug", TodoStatus::Done);
    old_bug.archived_at = Some("2026-12-24 17:00".to_string());
    let mut old_docs = item(2, "old docs", TodoStatus::Done);
    old_docs.archived_at = Some("2026-12-24 17:01".to_string());
    let (mut m, tx, _rx) = module_with(vec![
        old_bug,
        old_docs,
        item(3, "new bug", TodoStatus::Todo),
    ]);
    m.toggle_archive_view();

    m.handle_key(key(KeyCode::Char('/')), &tx);
    type_chars(&mut m, "bug", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.visible_items().len(), 1);
    m.handle_key(key(KeyCode::Esc), &tx); // clear filter
    assert_eq!(m.visible_items().len(), 2);
}

#[test]
fn test_archive_time_and_collection_filters() {
    let today_stamp = format!("{} 10:00", format_due(today_date()));
    let old_stamp = "2020-01-01 10:00".to_string();

    let mut a = item_in(1, "today api", TodoStatus::Done, "work");
    a.archived_at = Some(today_stamp);
    let mut b = item_in(2, "old docs", TodoStatus::Done, "docs");
    b.archived_at = Some(old_stamp);
    let mut c = item(3, "uncat old", TodoStatus::Done);
    c.archived_at = Some("2020-01-02 10:00".to_string());

    let (mut m, tx, _rx) = module_with(vec![a, b, c]);
    m.toggle_archive_view();
    assert_eq!(m.visible_items().len(), 3);

    // Cycle time filter: All -> Today
    m.handle_key(key(KeyCode::Char('F')), &tx);
    assert_eq!(m.archive_time_filter, ArchiveTimeFilter::Today);
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 1);

    // Esc clears time filter
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.archive_time_filter, ArchiveTimeFilter::All);
    assert_eq!(m.visible_items().len(), 3);

    // Cycle collection filter: All -> @docs
    m.handle_key(key(KeyCode::Char('O')), &tx);
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 2);

    // Search token `archived:today` & `in:work`
    m.handle_key(key(KeyCode::Esc), &tx);
    m.apply_filter("archived:today in:work".to_string());
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 1);
}

// ── New feature tests: tags, repeat reminders, drag ordering, markdown export ──

#[test]
fn test_add_todo_parses_inline_tags() {
    let (mut m, tx, _rx) = module_with(Vec::new());
    m.add_todo("修复登录 bug #紧急 #backend".to_string(), &tx);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].title, "修复登录 bug");
    assert_eq!(
        m.store.items[0].tags,
        vec!["紧急".to_string(), "backend".to_string()]
    );
}

#[test]
fn test_set_tags_and_filter_by_tag() {
    let mut a = item(1, "alpha", TodoStatus::Todo);
    a.tags = vec!["work".to_string()];
    let mut b = item(2, "beta", TodoStatus::Todo);
    b.tags = vec!["home".to_string()];
    let c = item(3, "gamma", TodoStatus::Todo);
    let (mut m, tx, _rx) = module_with(vec![a, b, c]);

    // `T` opens the tag picker; options are All + available tags.
    assert_eq!(
        m.available_tags(),
        vec!["home".to_string(), "work".to_string()]
    );
    m.apply_tag_filter(Some("work".to_string()));
    let vis = m.visible_items();
    assert_eq!(vis.len(), 1);
    assert_eq!(vis[0].id, 1);

    // `#tag` in the title filter also matches tags.
    m.apply_tag_filter(None);
    m.apply_filter("#home".to_string());
    let vis = m.visible_items();
    assert_eq!(vis.len(), 1);
    assert_eq!(vis[0].id, 2);

    // Editing tags updates the item and persists.
    m.apply_filter(String::new());
    m.set_tags(3, "#ops, ci", &tx);
    let gamma = m.store.items.iter().find(|i| i.id == 3).unwrap();
    assert_eq!(gamma.tags, vec!["ops".to_string(), "ci".to_string()]);
    // Clearing tags with empty input removes them.
    m.set_tags(3, "   ", &tx);
    assert!(
        m.store
            .items
            .iter()
            .find(|i| i.id == 3)
            .unwrap()
            .tags
            .is_empty()
    );
}

#[test]
fn test_recurring_reminder_advances_to_next_occurrence() {
    // Base two hours ago (within the reminder grace window) so the reminder fires.
    let now = chrono::Local::now().naive_local();
    let base_stamp = (now - chrono::Duration::hours(2))
        .format("%Y-%m-%d %H:%M")
        .to_string();
    let mut daily = item(1, "standup", TodoStatus::Todo);
    daily.remind_at = Some(base_stamp.clone());
    daily.remind_repeat = Some(ReminderRepeat::Daily);
    let mut weekly = item(2, "report", TodoStatus::Todo);
    weekly.remind_at = Some(base_stamp.clone());
    weekly.remind_repeat = Some(ReminderRepeat::Weekly);
    let (mut m, _tx, _rx) = module_with(vec![daily, weekly]);

    let fired = m.check_reminders(None);
    assert_eq!(fired, 2);

    // Daily advanced to a future day with same time-of-day.
    let d = m.store.items.iter().find(|i| i.id == 1).unwrap();
    let dt = parse_stamp(d.remind_at.as_deref().unwrap()).unwrap();
    assert!(dt > chrono::Local::now().naive_local());
    let base = parse_stamp(&base_stamp).unwrap();
    assert_eq!(dt.time(), base.time());
    assert!(!d.remind_fired);

    // Weekly advanced by a multiple of 7 days from the original stamp.
    let w = m.store.items.iter().find(|i| i.id == 2).unwrap();
    let wdt = parse_stamp(w.remind_at.as_deref().unwrap()).unwrap();
    assert!((wdt - base).num_days() % 7 == 0);
    assert!(wdt > chrono::Local::now().naive_local());
}

#[test]
fn test_cycle_reminder_repeat_with_c_key() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "task", TodoStatus::Todo)]);
    action(&mut m, 'C', &tx);
    assert_eq!(m.store.items[0].remind_repeat, Some(ReminderRepeat::Daily));
    // Setting a repeat with no prior reminder seeds a future reminder time.
    assert!(m.store.items[0].remind_at.is_some());
    action(&mut m, 'C', &tx);
    assert_eq!(
        m.store.items[0].remind_repeat,
        Some(ReminderRepeat::Weekdays)
    );
    action(&mut m, 'C', &tx);
    assert_eq!(m.store.items[0].remind_repeat, Some(ReminderRepeat::Weekly));
    action(&mut m, 'C', &tx);
    assert_eq!(
        m.store.items[0].remind_repeat,
        Some(ReminderRepeat::Monthly)
    );
    action(&mut m, 'C', &tx);
    assert_eq!(m.store.items[0].remind_repeat, None);
}

#[test]
fn test_reorder_within_and_across_columns() {
    let (mut m, _tx, _rx) = module_with(vec![
        item(1, "one", TodoStatus::Todo),
        item(2, "two", TodoStatus::Todo),
        item(3, "three", TodoStatus::Todo),
    ]);
    m.board_column = TodoColumn::Todo;
    // Move item 1 down one slot within the same column.
    let ok = m.reorder_item(1, TodoColumn::Todo, 1);
    assert!(ok);
    let order: Vec<u64> = m
        .column_items(TodoColumn::Todo)
        .iter()
        .map(|i| i.id)
        .collect();
    assert_eq!(order, vec![2, 1, 3]);

    // Move item 1 to the InProgress column at row 0.
    let ok = m.reorder_item(1, TodoColumn::InProgress, 0);
    assert!(ok);
    let moved = m.store.items.iter().find(|i| i.id == 1).unwrap();
    assert_eq!(moved.status, TodoStatus::InProgress);
    assert!(moved.completed_at.is_none());
    let ip: Vec<u64> = m
        .column_items(TodoColumn::InProgress)
        .iter()
        .map(|i| i.id)
        .collect();
    assert_eq!(ip, vec![1]);

    // Move item 2 to Done sets completed_at.
    m.reorder_item(2, TodoColumn::Done, 0);
    let done = m.store.items.iter().find(|i| i.id == 2).unwrap();
    assert_eq!(done.status, TodoStatus::Done);
    assert!(done.completed_at.is_some());

    // Keyboard vertical reordering via direct `J` (needs >= 2 items in the column).
    let (mut m, tx, _rx) = module_with(vec![
        item(10, "k1", TodoStatus::Todo),
        item(11, "k2", TodoStatus::Todo),
    ]);
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;
    let first_before = m.column_items(TodoColumn::Todo)[0].id;
    m.handle_key(key(KeyCode::Char('J')), &tx);
    let second_after = m.column_items(TodoColumn::Todo)[1].id;
    assert_eq!(first_before, second_after);
}

#[test]
fn test_export_markdown_writes_checklist() {
    let mut a = item(1, "write docs", TodoStatus::Todo);
    a.tags = vec!["docs".to_string()];
    a.remind_at = Some("2026-12-26 09:00".to_string());
    a.remind_repeat = Some(ReminderRepeat::Daily);
    let mut b = item(2, "ship it", TodoStatus::Done);
    b.completed_at = Some("2026-12-24 10:00".to_string());
    b.collection = Some("release".to_string());
    let (m, tx, _rx) = module_with(vec![a, b]);

    let path = std::env::temp_dir().join(format!("xdeck_todo_test_{}.md", std::process::id()));
    let _ = std::fs::remove_file(&path);
    m.export_markdown(path.to_str().unwrap(), &tx);
    let content = std::fs::read_to_string(&path).expect("markdown file written");
    assert!(content.contains("# Todo"));
    assert!(content.contains("## ○ 未开始"));
    assert!(content.contains("- [ ] write docs"));
    assert!(content.contains("`#docs`"));
    assert!(content.contains("↻每天"));
    assert!(content.contains("- [x] ship it"));
    assert!(content.contains("集合: release"));
    let _ = std::fs::remove_file(&path);
}
