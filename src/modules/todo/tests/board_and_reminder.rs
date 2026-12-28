use super::*;
use crate::modules::todo::*;

#[test]
fn test_s_key_no_longer_toggles_status_or_starts_flash() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "fix bug", TodoStatus::Todo),
        item(2, "feature", TodoStatus::InProgress),
        item(3, "fast", TodoStatus::Done),
    ]);
    m.board_column = TodoColumn::InProgress;
    m.board_selected = 0;

    // `s` used to toggle status / start flash; now it is a no-op in the board.
    m.handle_key(key(KeyCode::Char('s')), &tx);
    assert_eq!(m.store.items[1].status, TodoStatus::InProgress);
    assert_eq!(m.board_column, TodoColumn::InProgress);
    assert_eq!(m.board_selected, 0);

    // Same in the archive view.
    let mut archived = item(4, "archived note", TodoStatus::Done);
    archived.archived_at = Some("2026-12-24 17:00".to_string());
    let (mut a, tx, _rx) = module_with(vec![archived]);
    a.toggle_archive_view();
    a.handle_key(key(KeyCode::Char('s')), &tx);
    assert_eq!(a.store.items[0].status, TodoStatus::Done);
    assert!(a.store.items[0].is_archived());
    assert_eq!(a.list_selected, 0);

    // Space prefix + h/l still moves items between columns.
    m.handle_key(key(KeyCode::Char(' ')), &tx);
    m.handle_key(key(KeyCode::Char('l')), &tx);
    assert_eq!(m.store.items[1].status, TodoStatus::Done);
    assert_eq!(m.board_column, TodoColumn::Done);
}

#[test]
fn test_applescript_string_escapes() {
    assert_eq!(applescript_string("hi"), "\"hi\"");
    assert_eq!(applescript_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
    assert_eq!(applescript_string("a\nb"), "\"a b\"");
}
