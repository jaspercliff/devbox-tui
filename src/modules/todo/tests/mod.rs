mod board_and_reminder;
mod features;
mod filter_tag;
mod git_bridge;
mod repo_collections;
use crate::modules::todo::constants::STORE_VERSION;
use crate::modules::todo::*;
use crate::{action::Action, modules::Module};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use tokio::sync::mpsc;

pub(super) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

/// Test module whose selection helpers mirror the board rendering: the
/// column holding the first item of `visible_items()` is selected when there
/// is no explicit "current" item.
/// Press a sequence of single keys in Normal mode.
pub(super) fn press(m: &mut TodoModule, keys: &str, tx: &mpsc::UnboundedSender<Action>) {
    for c in keys.chars() {
        m.handle_key(key(KeyCode::Char(c)), tx);
    }
}

/// Press a direct Todo action key in Normal mode.
pub(super) fn action(m: &mut TodoModule, action: char, tx: &mpsc::UnboundedSender<Action>) {
    m.handle_key(key(KeyCode::Char(action)), tx);
}

pub(super) fn module_with(
    items: Vec<TodoItem>,
) -> (
    TodoModule,
    mpsc::UnboundedSender<Action>,
    mpsc::UnboundedReceiver<Action>,
) {
    module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: items.iter().map(|i| i.id).max().unwrap_or(0) + 1,
        items,
        collections: Vec::new(),
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    })
}

pub(super) fn module_with_store(
    store: TodoStore,
) -> (
    TodoModule,
    mpsc::UnboundedSender<Action>,
    mpsc::UnboundedReceiver<Action>,
) {
    let (tx, rx) = mpsc::unbounded_channel();
    let mut m = TodoModule::with_store(store, None);
    m.sync_board_to_visible();
    (m, tx, rx)
}

/// Select `id` in the active board column (or in the archive flat list).
pub(super) fn select_item(m: &mut TodoModule, id: u64) {
    let status = m.store.items.iter().find(|i| i.id == id).unwrap().status;
    if m.in_archive_view() {
        m.list_selected = m.visible_items().iter().position(|i| i.id == id).unwrap();
    } else {
        m.board_column = TodoColumn::from_status(status);
        m.board_selected = m
            .column_items(m.board_column)
            .iter()
            .position(|i| i.id == id)
            .unwrap();
    }
}

pub(super) fn item(id: u64, title: &str, status: TodoStatus) -> TodoItem {
    TodoItem {
        id,
        title: title.to_string(),
        status,
        tags: Vec::new(),
        created_at: "2026-12-24 15:00".to_string(),
        completed_at: None,
        archived_at: None,
        collection: None,
        remind_at: None,
        remind_fired: false,
        remind_repeat: None,
        priority: None,
        due_at: None,
        notes: None,
        subtasks: Vec::new(),
        branch: None,
        task_repeat: None,
        remind_anchor_day: None,
        due_anchor_day: None,
        repeat_until: None,
        repeat_times: None,
    }
}

pub(super) fn item_in(id: u64, title: &str, status: TodoStatus, collection: &str) -> TodoItem {
    let mut it = item(id, title, status);
    it.collection = Some(collection.to_string());
    it
}

#[test]
fn test_sidebar_all_first_custom_then_archive() {
    let (mut m, tx, _rx) = module_with(vec![]);
    assert_eq!(
        m.sidebar_entries(),
        vec![SidebarEntry::All, SidebarEntry::Archive]
    );
    m.add_collection("工作".to_string(), &tx);
    m.add_collection("生活".to_string(), &tx);
    assert_eq!(
        m.sidebar_entries(),
        vec![
            SidebarEntry::All,
            SidebarEntry::Collection("工作".to_string()),
            SidebarEntry::Collection("生活".to_string()),
            SidebarEntry::Archive,
        ]
    );
    // Newly created collection is selected.
    assert_eq!(m.sidebar_selected, 2);
    assert_eq!(
        m.current_entry(),
        SidebarEntry::Collection("生活".to_string())
    );

    // Reserved / duplicate names are rejected.
    m.add_collection("All".to_string(), &tx);
    m.add_collection("工作".to_string(), &tx);
    assert_eq!(m.store.collections.len(), 2);
}

#[test]
fn test_add_todo_into_selected_collection_and_all_filter() {
    let (mut m, tx, _rx) = module_with(vec![]);
    m.add_collection("工作".to_string(), &tx);
    m.add_todo("写周报".to_string(), &tx);
    assert_eq!(m.store.items[0].collection.as_deref(), Some("工作"));

    // Switch to All: the new todo remembers the last used collection.
    m.select_sidebar(0);
    m.add_todo("买牛奶".to_string(), &tx);
    assert_eq!(m.store.items[1].collection.as_deref(), Some("工作"));

    // All shows both, and both were routed into the remembered collection.
    assert_eq!(m.visible_items().len(), 2);
    m.select_sidebar(1);
    let visible = m.visible_items();
    assert_eq!(visible.len(), 2);
    assert_eq!(visible[0].title, "写周报");
    assert_eq!(m.collection_count("工作"), 2);
    assert_eq!(m.all_count(), 2);
}

#[test]
fn test_direct_keys_move_between_columns() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "任务", TodoStatus::Todo)]);
    assert_eq!(m.board_column, TodoColumn::Todo);

    // `L` moves the item to the next column with focus following.
    m.handle_key(key(KeyCode::Char('L')), &tx);
    assert_eq!(m.store.items[0].status, TodoStatus::InProgress);
    assert_eq!(m.board_column, TodoColumn::InProgress);
    assert_eq!(m.board_selected, 0);

    m.handle_key(key(KeyCode::Char('L')), &tx);
    assert_eq!(m.store.items[0].status, TodoStatus::Done);
    assert_eq!(m.board_column, TodoColumn::Done);
    assert!(m.store.items[0].completed_at.is_some());

    // At the right edge, moving further is a no-op.
    m.handle_key(key(KeyCode::Char('L')), &tx);
    assert_eq!(m.store.items[0].status, TodoStatus::Done);

    // `H` moves back left.
    m.handle_key(key(KeyCode::Char('H')), &tx);
    assert_eq!(m.store.items[0].status, TodoStatus::InProgress);
    assert_eq!(m.board_column, TodoColumn::InProgress);
    assert!(m.store.items[0].completed_at.is_none());

    // Space is no longer a prefix and does nothing in Normal mode.
    m.handle_key(key(KeyCode::Char(' ')), &tx);
    m.handle_key(key(KeyCode::Char('H')), &tx);
    assert_eq!(m.store.items[0].status, TodoStatus::Todo);
}

#[test]
fn test_h_l_switches_column_without_moving_items() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "未开始", TodoStatus::Todo),
        item(2, "进行中", TodoStatus::InProgress),
        item(3, "已完成", TodoStatus::Done),
    ]);
    assert_eq!(m.board_column, TodoColumn::Todo);
    assert_eq!(m.selected_item_id(), Some(1));

    m.handle_key(key(KeyCode::Char('l')), &tx);
    assert_eq!(m.board_column, TodoColumn::InProgress);
    assert_eq!(m.selected_item_id(), Some(2));
    m.handle_key(key(KeyCode::Char('l')), &tx);
    assert_eq!(m.board_column, TodoColumn::Done);
    assert_eq!(m.selected_item_id(), Some(3));
    m.handle_key(key(KeyCode::Char('l')), &tx);
    assert_eq!(m.board_column, TodoColumn::Done);
    m.handle_key(key(KeyCode::Char('h')), &tx);
    assert_eq!(m.board_column, TodoColumn::InProgress);
    assert_eq!(m.store.items[0].status, TodoStatus::Todo);
    assert_eq!(m.store.items[1].status, TodoStatus::InProgress);
    assert_eq!(m.store.items[2].status, TodoStatus::Done);
}

#[test]
fn test_collection_rename_and_delete_moves_items_to_all() {
    let (mut m, tx, _rx) = module_with(vec![item_in(1, "写周报", TodoStatus::Todo, "工作")]);
    m.store.collections = vec!["工作".to_string(), "生活".to_string()];

    m.rename_collection("工作", "项目".to_string(), &tx);
    assert_eq!(m.store.collections[0], "项目");
    assert_eq!(m.store.items[0].collection.as_deref(), Some("项目"));

    // Selecting a collection then deleting it keeps the todo in All.
    m.select_sidebar(1);
    m.handle_key(key(KeyCode::Tab), &tx); // list -> sidebar
    assert_eq!(m.focus, TodoFocus::Sidebar);
    press(&mut m, "x", &tx);
    assert_eq!(
        m.modal,
        TodoModal::ConfirmDeleteCollection {
            name: "项目".to_string()
        }
    );
    // Cancel keeps collection.
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert_eq!(m.store.collections.len(), 2);

    press(&mut m, "x", &tx);
    m.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(m.store.collections, vec!["生活".to_string()]);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].collection, None);
    m.select_sidebar(0);
    assert_eq!(m.visible_items().len(), 1);
}

#[test]
fn test_sidebar_navigation_and_focus() {
    let store = TodoStore {
        version: STORE_VERSION,
        next_id: 3,
        items: vec![
            item(1, "a", TodoStatus::Todo),
            item_in(2, "b", TodoStatus::Todo, "工作"),
        ],
        collections: vec!["工作".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    };
    let (mut m, tx, _rx) = module_with_store(store);
    assert_eq!(m.focus, TodoFocus::List);

    // Tab moves list -> sidebar, Enter moves sidebar -> list.
    m.handle_key(key(KeyCode::Tab), &tx);
    assert_eq!(m.focus, TodoFocus::Sidebar);
    m.handle_key(key(KeyCode::Char('j')), &tx);
    assert_eq!(m.sidebar_selected, 1);
    assert_eq!(m.visible_items().len(), 1);
    m.handle_key(key(KeyCode::Char('j')), &tx);
    assert!(m.in_archive_view());
    m.handle_key(key(KeyCode::Char('k')), &tx);
    press(&mut m, "gg", &tx);
    assert_eq!(m.sidebar_selected, 0);
    m.handle_key(key(KeyCode::Char('G')), &tx);
    assert!(m.in_archive_view());
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.focus, TodoFocus::List);

    // v jumps to archive and back to All.
    action(&mut m, 'V', &tx);
    assert_eq!(m.sidebar_selected, 0);
    assert!(!m.in_archive_view());
    action(&mut m, 'V', &tx);
    assert!(m.in_archive_view());
}

#[test]
fn test_auto_archive_runs_once_per_week_and_archives_all_done() {
    let mut done_recent = item(1, "本周完成", TodoStatus::Done);
    done_recent.completed_at = Some(now_stamp());
    let done_no_time = item(2, "无完成时间", TodoStatus::Done);
    let todo = item(3, "未开始", TodoStatus::Todo);
    let in_progress = item(4, "进行中", TodoStatus::InProgress);
    let mut done_archived = item(5, "已归档", TodoStatus::Done);
    done_archived.archived_at = Some("2026-01-01 00:00".to_string());

    let (mut m, _tx, _rx) = module_with(vec![
        done_recent,
        done_no_time,
        todo,
        in_progress,
        done_archived,
    ]);
    let by_id =
        |m: &TodoModule, id: u64| m.store.items.iter().find(|i| i.id == id).unwrap().clone();

    // A store without a recorded run only records the baseline; nothing moves.
    assert_eq!(m.auto_archive_weekly(None), 0);
    assert!(m.store.last_auto_archive.is_some());
    assert!(!by_id(&m, 1).is_archived());
    assert!(!by_id(&m, 2).is_archived());

    // Still inside the same week: no run even though completed items exist.
    assert_eq!(m.auto_archive_weekly(None), 0);
    assert!(!by_id(&m, 1).is_archived());

    // Pretend the last run was before this week's Monday 00:00: all completed
    // items are archived regardless of when they were completed.
    m.store.last_auto_archive = Some("2000-01-03 00:00".to_string());
    assert_eq!(m.auto_archive_weekly(None), 2);
    assert!(by_id(&m, 1).is_archived());
    assert!(by_id(&m, 2).is_archived());
    assert!(!by_id(&m, 3).is_archived());
    assert!(!by_id(&m, 4).is_archived());
    assert!(by_id(&m, 5).is_archived());
    assert_eq!(m.count_for(TodoStatus::Done), 0);
    assert_eq!(m.archived_count(), 3);

    // The run is recorded, so the same week does not archive newly completed items.
    let mut fresh = item(6, "刚完成", TodoStatus::Done);
    fresh.completed_at = Some(now_stamp());
    m.store.items.push(fresh);
    assert_eq!(m.auto_archive_weekly(None), 0);
    assert!(!by_id(&m, 6).is_archived());
}

#[test]
fn test_archive_only_done_and_restore() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "未完成", TodoStatus::Todo),
        item_in(2, "做完了", TodoStatus::Done, "工作"),
    ]);
    m.store.collections = vec!["工作".to_string()];

    // Selecting a not-done todo and pressing a must not archive it.
    m.select_sidebar(0);
    select_item(&mut m, 1);
    action(&mut m, 'a', &tx);
    assert_eq!(m.archived_count(), 0);

    // Archive the done one from All view.
    select_item(&mut m, 2);
    action(&mut m, 'a', &tx);
    assert_eq!(m.archived_count(), 1);
    assert_eq!(m.count_for(TodoStatus::Done), 0);
    assert!(
        m.store
            .items
            .iter()
            .find(|i| i.id == 2)
            .unwrap()
            .is_archived()
    );

    // Archive view: Enter restores it back to Done (and keeps its collection).
    action(&mut m, 'V', &tx);
    assert!(m.in_archive_view());
    assert_eq!(m.visible_items().len(), 1);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.archived_count(), 0);
    assert_eq!(m.count_for(TodoStatus::Done), 1);
    assert_eq!(
        m.store
            .items
            .iter()
            .find(|i| i.id == 2)
            .unwrap()
            .collection
            .as_deref(),
        Some("工作")
    );
}

#[test]
fn test_archive_all_is_scoped_and_clear_archive() {
    let store = TodoStore {
        version: STORE_VERSION,
        next_id: 5,
        items: vec![
            item_in(1, "a", TodoStatus::Done, "工作"),
            item(2, "b", TodoStatus::Done),
            item_in(3, "c", TodoStatus::InProgress, "工作"),
            item_in(4, "d", TodoStatus::Done, "生活"),
        ],
        collections: vec!["工作".to_string(), "生活".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    };
    let (mut m, tx, _rx) = module_with_store(store);

    // In the "工作" collection, A only archives done items of that collection.
    m.select_sidebar(1);
    m.archive_all_done(&tx);
    assert_eq!(m.archived_count(), 1);
    assert_eq!(m.count_for(TodoStatus::Done), 2);
    assert_eq!(m.count_for(TodoStatus::InProgress), 1);

    // In All, A archives the remaining done items.
    m.select_sidebar(0);
    m.archive_all_done(&tx);
    assert_eq!(m.archived_count(), 3);

    m.select_sidebar(m.sidebar_entries().len() - 1);
    action(&mut m, 'c', &tx);
    assert_eq!(m.modal, TodoModal::ConfirmClearArchive);
    m.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(m.archived_count(), 0);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].title, "c");
}

#[test]
fn test_delete_selected() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "任务", TodoStatus::Todo)]);
    m.delete_selected(1, &tx);
    assert!(m.store.items.is_empty());
    assert_eq!(m.list_selected, 0);
}

#[test]
fn test_delete_requires_confirmation() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "保留", TodoStatus::Todo),
        item(2, "删掉", TodoStatus::Todo),
    ]);
    select_item(&mut m, 2);
    press(&mut m, "x", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::ConfirmDelete {
            from_archive: false,
            ..
        }
    ));
    // Cancel: item kept.
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.store.items.len(), 2);
    // Esc also cancels.
    press(&mut m, "x", &tx);
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.store.items.len(), 2);
    // y confirms.
    press(&mut m, "x", &tx);
    m.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].title, "保留");

    // Archive view delete also needs confirmation.
    let mut archived = item(3, "归档项", TodoStatus::Done);
    archived.archived_at = Some("2026-12-24 17:00".to_string());
    let (mut a, tx, _rx) = module_with(vec![archived]);
    a.toggle_archive_view();
    press(&mut a, "x", &tx);
    assert!(matches!(
        a.modal,
        TodoModal::ConfirmDelete {
            from_archive: true,
            ..
        }
    ));
    a.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(a.archived_count(), 0);
}

#[test]
fn test_keyboard_flow_with_modal() {
    let (mut m, tx, _rx) = module_with(vec![]);
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert!(matches!(m.modal, TodoModal::New { .. }));
    for ch in "abc".chars() {
        m.handle_key(key(KeyCode::Char(ch)), &tx);
    }
    m.handle_key(key(KeyCode::Backspace), &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].title, "ab");

    // Create a collection through the sidebar modal flow.
    m.handle_key(key(KeyCode::Tab), &tx);
    m.handle_key(key(KeyCode::Char('o')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    m.handle_key(key(KeyCode::Char('N')), &tx);
    assert!(matches!(m.modal, TodoModal::NewCollection { .. }));
    for ch in "工作".chars() {
        m.handle_key(key(KeyCode::Char(ch)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.store.collections, vec!["工作".to_string()]);
    assert_eq!(
        m.current_entry(),
        SidebarEntry::Collection("工作".to_string())
    );
}

#[test]
fn test_store_roundtrip_and_legacy_compat() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-test-{}", std::process::id()));
    let path = dir.join("todos.json");
    let _ = fs::remove_file(&path);

    // Missing file -> empty store, next_id normalized to 1.
    let empty = load_from(&path);
    assert!(empty.items.is_empty());
    assert_eq!(empty.next_id, 1);
    assert!(empty.collections.is_empty());

    // Legacy JSON without collections / item.collection still loads.
    fs::create_dir_all(&dir).unwrap();
    fs::write(
            &path,
            r#"{"next_id":2,"items":[{"id":1,"title":"旧数据","status":"done","priority":"high","created_at":"2026-12-24 15:00"}]}"#,
        )
        .unwrap();
    let legacy = load_from(&path);
    assert_eq!(legacy.items.len(), 1);
    assert_eq!(legacy.items[0].title, "旧数据");
    assert_eq!(legacy.items[0].collection, None);
    assert!(legacy.collections.is_empty());
    // Missing version in legacy files is normalized to the current schema.
    assert_eq!(legacy.version, STORE_VERSION);
    assert_eq!(legacy.items[0].priority, Some(Priority::High));

    let store = TodoStore {
        version: STORE_VERSION,
        next_id: 5,
        items: vec![TodoItem {
            id: 4,
            title: "持久化".to_string(),
            status: TodoStatus::Done,
            tags: vec![],
            created_at: "2026-12-24 15:00".to_string(),
            completed_at: Some("2026-12-24 16:00".to_string()),
            archived_at: Some("2026-12-24 17:00".to_string()),
            collection: Some("工作".to_string()),
            remind_at: Some("2026-12-25 09:00".to_string()),
            remind_fired: true,
            remind_repeat: None,
            priority: None,
            due_at: None,
            notes: None,
            subtasks: Vec::new(),
            branch: None,
            task_repeat: None,
            remind_anchor_day: None,
            due_anchor_day: None,
            repeat_until: None,
            repeat_times: None,
        }],
        collections: vec!["工作".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    };
    save_to(&path, &store);
    let loaded = load_from(&path);
    assert_eq!(loaded.next_id, 5);
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(loaded.items[0].title, "持久化");
    assert_eq!(loaded.items[0].status, TodoStatus::Done);
    assert_eq!(loaded.items[0].collection.as_deref(), Some("工作"));
    assert_eq!(
        loaded.items[0].remind_at.as_deref(),
        Some("2026-12-25 09:00")
    );
    assert!(loaded.items[0].remind_fired);
    assert_eq!(loaded.collections, vec!["工作".to_string()]);
    assert!(loaded.items[0].is_archived());

    // Corrupted JSON -> fallback to empty store.
    fs::write(&path, b"{ not json").unwrap();
    let broken = load_from(&path);
    assert!(broken.items.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_preset_and_custom_reminder_flow() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "写周报", TodoStatus::Todo)]);

    // r opens the reminder picker.
    action(&mut m, 'R', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::ReminderPicker { id: 1, selected: 0 }
    ));

    // Enter on the first preset sets "10 分钟后" and re-arms the reminder.
    m.store.items[0].remind_fired = true;
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    let stamp = m.store.items[0].remind_at.clone().expect("reminder set");
    let dt = parse_stamp(&stamp).unwrap();
    let now = chrono::Local::now().naive_local();
    assert!(dt > now && dt <= now + chrono::Duration::minutes(11));
    assert!(!m.store.items[0].remind_fired);

    // Move to "自定义时间…" (index 5) and open the input modal.
    action(&mut m, 'R', &tx);
    for _ in 0..REMINDER_PRESETS.len() {
        m.handle_key(key(KeyCode::Char('j')), &tx);
    }
    assert_eq!(m.modal, TodoModal::ReminderPicker { id: 1, selected: 5 });
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(matches!(m.modal, TodoModal::ReminderInput { id: 1, .. }));

    // Invalid input keeps the modal open.
    m.handle_key(key(KeyCode::Char('x')), &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(matches!(m.modal, TodoModal::ReminderInput { .. }));

    // Clear and type a valid future datetime.
    let target = chrono::Local::now().naive_local() + chrono::Duration::days(2);
    let target_stamp = target.format("%Y-%m-%d %H:%M").to_string();
    while !matches!(&m.modal, TodoModal::ReminderInput { buffer, .. } if buffer.is_empty()) {
        m.handle_key(key(KeyCode::Backspace), &tx);
    }
    for ch in target_stamp.chars() {
        m.handle_key(key(KeyCode::Char(ch)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(
        m.store.items[0].remind_at.as_deref(),
        Some(target_stamp.as_str())
    );

    // Picker layout: presets, custom time, repeat daily, repeat weekly, clear (last).
    action(&mut m, 'R', &tx);
    for _ in 0..REMINDER_CLEAR {
        m.handle_key(key(KeyCode::Char('j')), &tx);
    }
    assert_eq!(
        m.modal,
        TodoModal::ReminderPicker {
            id: 1,
            selected: REMINDER_CLEAR
        }
    );
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.store.items[0].remind_at, None);
    assert!(!m.store.items[0].remind_fired);
}

#[test]
fn test_parse_reminder_input() {
    let now = chrono::Local::now().naive_local();
    let future = now + chrono::Duration::hours(2);
    let stamp = future.format("%Y-%m-%d %H:%M").to_string();
    let parsed = parse_reminder_input(&stamp).unwrap();
    assert_eq!(parsed.format("%Y-%m-%d %H:%M").to_string(), stamp);

    let past = (now - chrono::Duration::hours(2))
        .format("%Y-%m-%d %H:%M")
        .to_string();
    assert!(parse_reminder_input(&past).is_err());
    assert!(parse_reminder_input("not a time").is_err());
    assert!(parse_reminder_input("   ").is_err());

    // HH:MM always resolves to the next occurrence of that wall-clock time.
    let hhmm = parse_reminder_input("09:30").unwrap();
    assert!(hhmm > now);
    assert!(hhmm <= now + chrono::Duration::days(1));
    assert_eq!(hhmm.format("%H:%M").to_string(), "09:30");
}

#[test]
fn test_check_reminders_fires_once_and_skips_done_archived() {
    let now = chrono::Local::now().naive_local();
    let past = (now - chrono::Duration::minutes(5))
        .format("%Y-%m-%d %H:%M")
        .to_string();
    let future = (now + chrono::Duration::hours(1))
        .format("%Y-%m-%d %H:%M")
        .to_string();

    let mut due = item(1, "到期", TodoStatus::Todo);
    due.remind_at = Some(past.clone());
    let mut upcoming = item(2, "未到期", TodoStatus::InProgress);
    upcoming.remind_at = Some(future);
    let mut done = item(3, "已完成", TodoStatus::Done);
    done.remind_at = Some(past.clone());
    let mut archived = item(4, "已归档", TodoStatus::Todo);
    archived.remind_at = Some(past.clone());
    archived.archived_at = Some(past.clone());
    let mut fired = item(5, "已提醒", TodoStatus::Todo);
    fired.remind_at = Some(past);
    fired.remind_fired = true;
    let no_reminder = item(6, "无提醒", TodoStatus::Todo);

    let (mut m, _tx, _rx) = module_with(vec![due, upcoming, done, archived, fired, no_reminder]);
    assert!(!m.system_notify);
    assert_eq!(m.check_reminders(None), 1);

    let fired = |id: u64| {
        m.store
            .items
            .iter()
            .find(|i| i.id == id)
            .unwrap()
            .remind_fired
    };
    assert!(fired(1));
    assert!(!fired(2));
    assert!(!fired(3));
    assert!(!fired(4));
    assert!(fired(5));
    assert!(!fired(6));

    // A second check does not fire the same reminder again.
    assert_eq!(m.check_reminders(None), 0);
}

#[test]
fn test_archive_view_cannot_set_reminder() {
    let mut archived = item(1, "归档项", TodoStatus::Done);
    archived.archived_at = Some("2026-12-24 17:00".to_string());
    let (mut m, tx, _rx) = module_with(vec![archived]);
    m.toggle_archive_view();
    action(&mut m, 'R', &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.store.items[0].remind_at, None);
}

#[test]
fn test_tick_triggers_due_reminder() {
    let now = chrono::Local::now().naive_local();
    let past = (now - chrono::Duration::minutes(1))
        .format("%Y-%m-%d %H:%M")
        .to_string();
    let mut due = item(1, "到点任务", TodoStatus::Todo);
    due.remind_at = Some(past);
    let (mut m, tx, mut rx) = module_with(vec![due]);
    m.last_reminder_check = Instant::now() - Duration::from_secs(2);
    m.update(&Action::Tick, &tx);
    assert!(m.store.items[0].remind_fired);
    let mut got_toast = false;
    while let Ok(action) = rx.try_recv() {
        if let Action::Notify { message, .. } = action
            && message.contains("到点任务")
        {
            got_toast = true;
        }
    }
    assert!(got_toast);
}

pub(super) fn type_chars(m: &mut TodoModule, text: &str, tx: &mpsc::UnboundedSender<Action>) {
    for ch in text.chars() {
        m.handle_key(key(KeyCode::Char(ch)), tx);
    }
}

#[test]
fn test_select_item_from_telescope_clears_filters_and_jumps() {
    let mut first = item(1, "First", TodoStatus::Todo);
    first.tags = vec!["work".to_string()];
    first.collection = Some("Work".to_string());
    let mut second = item(2, "Second", TodoStatus::InProgress);
    second.collection = Some("Work".to_string());
    let (mut m, _, _) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 4,
        items: vec![first, second],
        collections: vec!["Work".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    m.filter = "nomatch".to_string();
    m.tag_filter = Some("work".to_string());
    m.select_item(2);
    assert!(m.filter.is_empty());
    assert!(m.tag_filter.is_none());
    assert_eq!(
        m.current_entry(),
        SidebarEntry::Collection("Work".to_string())
    );
    assert_eq!(m.selected_item_id(), Some(2));
    assert_eq!(m.board_column, TodoColumn::InProgress);
}
