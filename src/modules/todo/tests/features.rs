use super::*;
use crate::modules::Module;
use crate::modules::todo::click_kind::{BOARD_SUBTASK, BOARD_SUBTASK_TOGGLE, pack_board_subtask};
use crate::modules::todo::constants::{
    BACKUP_SUFFIX, DATE_TIME_FMT, DEFAULT_MONTHLY_ANCHOR_DAY, FILTER_DUE_OVERDUE, FILTER_DUE_TODAY,
    MSG_CORRUPT_STORE_PREFIX, MSG_PERSIST_DEBOUNCE_MS, REMINDER_GRACE_HOURS, STORE_VERSION,
    UNDO_MAX_BYTES,
};
use crate::modules::todo::*;
use chrono::Datelike;

fn find(m: &TodoModule, id: u64) -> &TodoItem {
    m.store
        .items
        .iter()
        .find(|i| i.id == id)
        .expect("todo exists")
}

// ── Correctness fixes ─────────────────────────────────────────────────────

#[test]
fn test_ai_subtasks_apply_and_enter_key_adds_subtasks() {
    let mut first = item(1, "发布版本", TodoStatus::Todo);
    first.subtasks.push(Subtask {
        title: "写测试".to_string(),
        done: false,
    });
    let (mut m, tx, _rx) = module_with(vec![first]);

    // Pure apply skips existing titles and duplicates.
    assert_eq!(m.apply_ai_subtasks(1, "- 写测试\n- 补文档\n1. 打 tag\n"), 2);
    assert_eq!(find(&m, 1).subtasks.len(), 3);

    // Enter in the AI viewer modal applies the streamed text.
    let mut viewer = crate::modules::ai::AiViewer::new("AI", 7);
    viewer.append_chunk("- 发布到 homebrew\n- 通知团队");
    viewer.finish(Ok("- 发布到 homebrew\n- 通知团队".to_string()));
    m.modal = TodoModal::AiSubtasks { id: 1, viewer };
    m.handle_key(key(KeyCode::Enter), &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert!(titles.contains(&"发布到 homebrew"));
    assert!(titles.contains(&"通知团队"));
    assert!(matches!(m.modal, TodoModal::Subtasks { id: 1, .. }));
}

#[test]
fn test_rename_parses_inline_tags_and_keeps_existing() {
    let mut first = item(1, "old", TodoStatus::Todo);
    first.tags = vec!["keep".to_string()];
    let (mut m, tx, _rx) = module_with(vec![first]);

    m.rename_todo(1, "new title #fresh #fresh #KEEP".to_string(), &tx);
    let it = find(&m, 1);
    assert_eq!(it.title, "new title");
    assert_eq!(it.tags, vec!["keep".to_string(), "fresh".to_string()]);

    m.undo_last(&tx);
    let it = find(&m, 1);
    assert_eq!(it.title, "old");
    assert_eq!(it.tags, vec!["keep".to_string()]);
}

#[test]
fn test_restore_refreshes_completed_at_and_keeps_repo_collection() {
    let mut archived = item(1, "done", TodoStatus::Done);
    archived.completed_at = Some("2026-01-01 09:00".to_string());
    archived.archived_at = Some("2026-01-02 09:00".to_string());
    archived.collection = Some("repo-a".to_string());
    let (mut m, tx, _rx) = module_with(vec![archived]);
    m.store.repo_collections.push("repo-a".to_string());

    m.toggle_archive_view();
    m.restore_selected(&tx);

    let it = find(&m, 1);
    assert!(it.archived_at.is_none());
    assert_eq!(it.collection.as_deref(), Some("repo-a"));
    let stamp = it.completed_at.clone().expect("completed_at refreshed");
    assert_ne!(stamp, "2026-01-01 09:00");
    assert_eq!(parse_stamp(&stamp).unwrap().date(), today_date());
    // The restored item stays out of the archive until the next weekly run.
    m.store.last_auto_archive = Some(now_stamp());
    assert_eq!(m.auto_archive_weekly(None), 0);

    // A collection that no longer exists is dropped on restore.
    let mut ghost = item(2, "ghost", TodoStatus::Done);
    ghost.completed_at = Some("2026-01-01 09:00".to_string());
    ghost.archived_at = Some("2026-01-02 09:00".to_string());
    ghost.collection = Some("missing".to_string());
    let (mut m, tx, _rx) = module_with(vec![ghost]);
    m.toggle_archive_view();
    m.restore_selected(&tx);
    assert_eq!(find(&m, 2).collection, None);
}

#[test]
fn test_confirm_delete_uses_captured_id_not_current_selection() {
    let (mut m, tx, _rx) = module_with(vec![
        item(1, "first", TodoStatus::Todo),
        item(2, "second", TodoStatus::Todo),
    ]);
    select_item(&mut m, 1);
    press(&mut m, "x", &tx);
    assert!(matches!(m.modal, TodoModal::ConfirmDelete { id: 1, .. }));

    // Selection moves before the user confirms.
    select_item(&mut m, 2);
    m.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].id, 2);
    // Delete is undoable.
    m.undo_last(&tx);
    assert_eq!(m.store.items.len(), 2);
}

#[test]
fn test_corrupt_store_is_backed_up_and_warns() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-corrupt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("todos.json");
    std::fs::write(&path, b"{ not valid json").unwrap();

    let (store, warning) = super::super::state::load_from_checked(&path);
    assert!(store.items.is_empty());
    let warning = warning.expect("warning for corrupt store");
    assert!(warning.starts_with(MSG_CORRUPT_STORE_PREFIX));
    assert!(!path.exists());
    let backup_found = std::fs::read_dir(&dir).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("todos.json.corrupt-")
    });
    assert!(backup_found, "corrupt file backed up");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── Prioritization, due dates, notes, snooze ──────────────────────────────

#[test]
fn test_priority_cycle_and_command() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "task", TodoStatus::Todo)]);
    action(&mut m, 'p', &tx);
    assert_eq!(find(&m, 1).priority, Some(Priority::High));
    action(&mut m, 'p', &tx);
    assert_eq!(find(&m, 1).priority, Some(Priority::Medium));
    action(&mut m, 'p', &tx);
    assert_eq!(find(&m, 1).priority, Some(Priority::Low));
    action(&mut m, 'p', &tx);
    assert_eq!(find(&m, 1).priority, None);

    assert!(m.handle_command("priority high", &tx));
    assert_eq!(find(&m, 1).priority, Some(Priority::High));
    assert!(m.handle_command("prio none", &tx));
    assert_eq!(find(&m, 1).priority, None);
    // Invalid priority does not change the item.
    assert!(m.handle_command("priority urgent", &tx));
    assert_eq!(find(&m, 1).priority, None);
}

#[test]
fn test_due_presets_custom_and_clear() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "task", TodoStatus::Todo)]);
    let today = today_date();

    action(&mut m, 'D', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::DuePicker { ref ids, selected: 0 } if ids == &vec![1]
    ));
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(
        find(&m, 1).due_at.as_deref(),
        Some(format_due(today).as_str())
    );

    // Pick "明天" (index 1).
    action(&mut m, 'D', &tx);
    m.handle_key(key(KeyCode::Char('j')), &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    let tomorrow = today + chrono::Duration::days(1);
    assert_eq!(
        find(&m, 1).due_at.as_deref(),
        Some(format_due(tomorrow).as_str())
    );

    // Custom input via command and clearing.
    assert!(m.handle_command("due 2026-12-31", &tx));
    assert_eq!(find(&m, 1).due_at.as_deref(), Some("2026-12-31"));
    assert!(m.handle_command("due clear", &tx));
    assert_eq!(find(&m, 1).due_at, None);
}

#[test]
fn test_due_input_parsing() {
    assert_eq!(
        parse_due_input("2026-12-31").unwrap(),
        chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
    );
    let md = parse_due_input("12-31").unwrap();
    assert_eq!(md.year(), chrono::Datelike::year(&today_date()));
    assert_eq!((md.month(), md.day()), (12, 31));
    assert!(parse_due_input("not-a-date").is_err());
    assert!(parse_due_input("").is_err());
}

#[test]
fn test_notes_editor_sets_and_clears() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "task", TodoStatus::Todo)]);
    action(&mut m, 'N', &tx);
    assert!(matches!(m.modal, TodoModal::Notes { id: 1, .. }));
    type_chars(&mut m, "call bob", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(find(&m, 1).notes.as_deref(), Some("call bob"));

    m.set_notes(1, "   ", &tx);
    assert_eq!(find(&m, 1).notes, None);
}

#[test]
fn test_snooze_picker_advances_reminder() {
    let mut a = item(1, "task", TodoStatus::Todo);
    a.remind_at = Some("2020-01-01 00:00".to_string());
    a.remind_fired = true;
    let (mut m, tx, _rx) = module_with(vec![a]);
    action(&mut m, 'z', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::SnoozePicker { id: 1, selected: 0 }
    ));
    m.handle_key(key(KeyCode::Enter), &tx);
    let it = find(&m, 1);
    assert!(!it.remind_fired);
    let dt = parse_stamp(it.remind_at.as_deref().unwrap()).unwrap();
    assert!(dt > chrono::Local::now().naive_local());
}

// ── Subtasks and repeating tasks ──────────────────────────────────────────

#[test]
fn test_subtasks_add_toggle_and_detail() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "task", TodoStatus::Todo)]);
    action(&mut m, 's', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 0 }
    ));
    press(&mut m, "a", &tx);
    assert!(matches!(m.modal, TodoModal::SubtaskInput { id: 1, .. }));
    type_chars(&mut m, "step one", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    press(&mut m, "a", &tx);
    type_chars(&mut m, "step two", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(find(&m, 1).subtasks.len(), 2);
    assert_eq!(find(&m, 1).subtasks[0].title, "step one");
    assert_eq!(find(&m, 1).subtasks[1].title, "step two");

    // Newly added subtask stays selected (index 1); move up and toggle.
    press(&mut m, "k", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(find(&m, 1).subtasks[0].done);
    assert!(!find(&m, 1).subtasks[1].done);

    // Edit a subtask title.
    press(&mut m, "r", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::SubtaskInput {
            edit_index: Some(0),
            ..
        }
    ));
    for _ in 0.."step one".len() {
        m.handle_key(key(KeyCode::Backspace), &tx);
    }
    type_chars(&mut m, "step 1", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(find(&m, 1).subtasks[0].title, "step 1");

    // Delete the second subtask.
    press(&mut m, "j", &tx);
    press(&mut m, "x", &tx);
    assert_eq!(find(&m, 1).subtasks.len(), 1);

    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.modal, TodoModal::None);

    action(&mut m, 'd', &tx);
    assert!(matches!(m.modal, TodoModal::Detail { id: 1, .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.modal, TodoModal::None);
}

#[test]
fn test_repeating_task_spawns_next_occurrence_with_subtasks() {
    let mut a = item(1, "daily standup", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "one".to_string(),
            done: true,
        },
        Subtask {
            title: "two".to_string(),
            done: false,
        },
    ];
    a.priority = Some(Priority::High);
    a.due_at = Some("2026-12-25".to_string());
    a.notes = Some("keep notes".to_string());
    a.collection = Some("work".to_string());
    let (mut m, tx, _rx) = module_with(vec![a]);

    action(&mut m, 'Q', &tx);
    assert_eq!(find(&m, 1).task_repeat, Some(ReminderRepeat::Daily));

    // Todo → InProgress → Done.
    action(&mut m, 'L', &tx);
    action(&mut m, 'L', &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
    assert!(find(&m, 1).completed_at.is_some());
    assert_eq!(m.store.items.len(), 2);
    let next = m.store.items.iter().find(|i| i.id == 2).unwrap();
    assert_eq!(next.title, "daily standup");
    assert_eq!(next.status, TodoStatus::Todo);
    assert_eq!(next.priority, Some(Priority::High));
    assert_eq!(next.collection.as_deref(), Some("work"));
    assert_eq!(next.notes.as_deref(), Some("keep notes"));
    assert_eq!(next.task_repeat, Some(ReminderRepeat::Daily));
    assert_eq!(next.subtasks.len(), 2);
    assert!(next.subtasks.iter().all(|s| !s.done));
    let due =
        chrono::NaiveDate::parse_from_str(next.due_at.as_deref().unwrap(), "%Y-%m-%d").unwrap();
    assert!(due >= today_date());
}

#[test]
fn test_repeat_next_after_weekdays_and_monthly() {
    let base = parse_stamp("2026-12-25 09:00").unwrap(); // Friday
    let next = ReminderRepeat::Weekdays.next_after(base, DEFAULT_MONTHLY_ANCHOR_DAY);
    assert_eq!(next.format(DATE_TIME_FMT).to_string(), "2026-12-28 09:00");
    let next_weekly = ReminderRepeat::Weekly.next_after(base, DEFAULT_MONTHLY_ANCHOR_DAY);
    assert_eq!(
        next_weekly.format(DATE_TIME_FMT).to_string(),
        "2027-01-01 09:00"
    );

    let jan31 = parse_stamp("2026-01-31 08:30").unwrap();
    let feb = ReminderRepeat::Monthly.next_after(jan31, 31);
    assert_eq!(feb.format(DATE_TIME_FMT).to_string(), "2026-02-28 08:30");
    // Anchored to the 31st, March returns to 31 instead of drifting to 28.
    let mar = ReminderRepeat::Monthly.next_after(feb, 31);
    assert_eq!(mar.format(DATE_TIME_FMT).to_string(), "2026-03-31 08:30");
    let leap = parse_stamp("2024-01-31 08:30").unwrap();
    let leap_feb = ReminderRepeat::Monthly.next_after(leap, 31);
    assert_eq!(
        leap_feb.format(DATE_TIME_FMT).to_string(),
        "2024-02-29 08:30"
    );

    let sat = parse_stamp("2026-12-26 10:00").unwrap();
    assert_eq!(
        ReminderRepeat::Weekdays
            .next_after(sat, DEFAULT_MONTHLY_ANCHOR_DAY)
            .format(DATE_TIME_FMT)
            .to_string(),
        "2026-12-28 10:00"
    );
}

// ── Multi-selection, moving, undo, filters ────────────────────────────────

#[test]
fn test_multi_select_batch_operations_and_undo() {
    let (mut m, tx, _rx) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 4,
        items: vec![
            item(1, "one", TodoStatus::Todo),
            item(2, "two", TodoStatus::Todo),
            item(3, "three", TodoStatus::Todo),
        ],
        collections: vec!["work".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    assert_eq!(m.board_column, TodoColumn::Todo);
    assert_eq!(m.board_selected, 0);

    // v select item 1, j move selection, v select item 2.
    press(&mut m, "v", &tx);
    press(&mut m, "j", &tx);
    press(&mut m, "v", &tx);
    assert_eq!(m.multi_selected, vec![1, 2]);
    assert_eq!(m.target_ids(), vec![1, 2]);

    // Batch priority.
    action(&mut m, 'p', &tx);
    assert_eq!(find(&m, 1).priority, Some(Priority::High));
    assert_eq!(find(&m, 2).priority, Some(Priority::High));
    assert_eq!(find(&m, 3).priority, None);

    // Batch tags open the Tags modal with both ids and append to both.
    action(&mut m, 't', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::Tags { ref ids, .. } if ids == &vec![1, 2]
    ));
    type_chars(&mut m, "batch", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(find(&m, 1).tags, vec!["batch".to_string()]);
    assert_eq!(find(&m, 2).tags, vec!["batch".to_string()]);
    assert!(find(&m, 3).tags.is_empty());

    // Batch move through the picker (option 0 = uncategorized, 1 = work).
    action(&mut m, 'm', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::MovePicker { ref ids, selected: 0 } if ids == &vec![1, 2]
    ));
    press(&mut m, "j", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(find(&m, 1).collection.as_deref(), Some("work"));
    assert_eq!(find(&m, 2).collection.as_deref(), Some("work"));
    assert_eq!(find(&m, 3).collection, None);
    assert!(m.multi_selected.is_empty());
    m.undo_last(&tx);
    assert_eq!(find(&m, 1).collection, None);
    assert_eq!(find(&m, 2).collection, None);

    // Batch delete requires confirmation and is undoable.
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;
    press(&mut m, "v", &tx);
    press(&mut m, "j", &tx);
    press(&mut m, "v", &tx);
    press(&mut m, "x", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::ConfirmDeleteBatch { ref ids } if ids == &vec![1, 2]
    ));
    m.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].id, 3);
    m.undo_last(&tx);
    assert_eq!(m.store.items.len(), 3);
}

#[test]
fn test_move_picker_offers_repo_collections() {
    let (mut m, tx, _rx) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 2,
        items: vec![item(1, "task", TodoStatus::Todo)],
        collections: vec!["work".to_string()],
        repo_collections: vec!["repo".to_string()],
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    assert_eq!(
        m.move_targets(),
        vec![None, Some("work".to_string()), Some("repo".to_string())]
    );
    action(&mut m, 'm', &tx);
    press(&mut m, "jj", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(find(&m, 1).collection.as_deref(), Some("repo"));
}

#[test]
fn test_multi_step_undo() {
    let (mut m, tx, _rx) = module_with(vec![]);
    m.add_todo("one".to_string(), &tx);
    m.add_todo("two".to_string(), &tx);
    m.add_todo("three".to_string(), &tx);
    assert_eq!(m.store.items.len(), 3);
    m.undo_last(&tx);
    assert_eq!(m.store.items.len(), 2);
    m.undo_last(&tx);
    assert_eq!(m.store.items.len(), 1);
    m.undo_last(&tx);
    assert!(m.store.items.is_empty());
    // Extra undo is a no-op.
    m.undo_last(&tx);
    assert!(m.store.items.is_empty());
}

#[test]
fn test_filter_matches_notes_branch_collection_and_tags() {
    let mut a = item(1, "alpha", TodoStatus::Todo);
    a.notes = Some("secret note".to_string());
    let mut b = item(2, "beta", TodoStatus::Todo);
    b.branch = Some("feat/login".to_string());
    let mut c = item(3, "gamma", TodoStatus::Todo);
    c.collection = Some("ops".to_string());
    let mut d = item(4, "delta", TodoStatus::Todo);
    d.tags = vec!["urgent".to_string()];
    let (mut m, __tx, _rx) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 5,
        items: vec![a, b, c, d],
        collections: vec!["ops".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    // Need All scope so collection matching is visible.
    for (query, expected) in [
        ("secret", 1u64),
        ("feat/login", 2),
        ("ops", 3),
        ("#urgent", 4),
        ("urgent", 4),
    ] {
        m.apply_filter(query.to_string());
        let ids: Vec<u64> = m.visible_items().iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![expected], "query {query}");
    }
    m.apply_filter(String::new());
    assert_eq!(m.visible_items().len(), 4);
}

#[test]
fn test_filter_survives_session_snapshot() {
    let (mut m, _tx, _rx) = module_with(vec![
        item(1, "alpha", TodoStatus::Todo),
        item(2, "beta", TodoStatus::Todo),
    ]);
    m.apply_filter("alp".to_string());
    m.apply_tag_filter(Some("work".to_string()));
    let (filter, tag_filter) = m.filter_snapshot();
    let (mut restored, _tx, _rx) = module_with(vec![
        item(1, "alpha", TodoStatus::Todo),
        item(2, "beta", TodoStatus::Todo),
    ]);
    restored.restore_filters(filter.as_deref(), tag_filter.as_deref());
    assert_eq!(restored.filter, "alp");
    assert_eq!(restored.tag_filter.as_deref(), Some("work"));
}

#[test]
fn test_markdown_import_and_export_features() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-md-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let import_path = dir.join("in.md");
    std::fs::write(
        &import_path,
        "# Todo\n\n- [ ] write docs #docs — 集合: work\n- [x] done task\n",
    )
    .unwrap();

    let (mut m, tx, _rx) = module_with(vec![]);
    m.add_collection("work".to_string(), &tx);
    m.select_sidebar(0); // All
    m.import_markdown(import_path.to_str().unwrap(), &tx);
    assert!(matches!(m.modal, TodoModal::ImportPreview { .. }));
    m.confirm_import(&tx);
    assert_eq!(m.store.items.len(), 2);
    let first = &m.store.items[0];
    assert_eq!(first.title, "write docs");
    assert_eq!(first.tags, vec!["docs".to_string()]);
    assert_eq!(first.collection.as_deref(), Some("work"));
    assert_eq!(first.status, TodoStatus::Todo);
    let second = &m.store.items[1];
    assert_eq!(second.title, "done task");
    assert_eq!(second.status, TodoStatus::Done);
    assert!(second.completed_at.is_some());

    // Import is a single undoable step.
    m.undo_last(&tx);
    assert!(m.store.items.is_empty());

    // Missing file reports an error and changes nothing.
    m.import_markdown(dir.join("missing.md").to_str().unwrap(), &tx);
    assert!(m.store.items.is_empty());

    // Export includes metadata and can be re-imported.
    let mut rich = item(1, "rich task", TodoStatus::Done);
    rich.tags = vec!["docs".to_string()];
    rich.collection = Some("work".to_string());
    rich.priority = Some(Priority::High);
    rich.due_at = Some("2026-12-31".to_string());
    rich.task_repeat = Some(ReminderRepeat::Weekly);
    rich.branch = Some("feat/rich".to_string());
    rich.subtasks = vec![Subtask {
        title: "sub".to_string(),
        done: true,
    }];
    rich.completed_at = Some("2026-12-26 10:00".to_string());
    let (m, tx, _rx) = module_with(vec![rich]);
    let export_path = dir.join("out.md");
    m.export_markdown(export_path.to_str().unwrap(), &tx);
    let content = std::fs::read_to_string(&export_path).unwrap();
    assert!(content.contains("- [x] rich task"));
    assert!(content.contains("`#docs`"));
    assert!(content.contains("集合: work"));
    assert!(content.contains("优先级: 高"));
    assert!(content.contains("截止: 2026-12-31"));
    assert!(content.contains("任务重复"));
    assert!(content.contains("分支: feat/rich"));
    assert!(content.contains("  - [x] sub"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_markdown_roundtrip_preserves_metadata_backticks_and_dedupes() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-md-roundtrip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rich.md");

    let mut rich = item(1, "fix `foo` bug", TodoStatus::Done);
    rich.tags = vec!["urgent".to_string()];
    rich.collection = Some("new-collection".to_string());
    rich.priority = Some(Priority::High);
    rich.due_at = Some("2026-12-31".to_string());
    rich.remind_at = Some("2026-12-30 09:00".to_string());
    rich.remind_repeat = Some(ReminderRepeat::Monthly);
    rich.task_repeat = Some(ReminderRepeat::Weekly);
    rich.branch = Some("fix/foo".to_string());
    rich.notes = Some("check logs".to_string());
    rich.subtasks = vec![
        Subtask {
            title: "read `code`".to_string(),
            done: true,
        },
        Subtask {
            title: "write tests".to_string(),
            done: false,
        },
    ];
    rich.completed_at = Some("2026-12-26 10:00".to_string());
    let (m, tx, _rx) = module_with(vec![rich]);
    m.export_markdown(path.to_str().unwrap(), &tx);
    let exported = std::fs::read_to_string(&path).unwrap();
    assert!(exported.contains(r"fix \`foo\` bug"));
    assert!(exported.contains("备注: check logs"));

    let (mut fresh, tx, _rx) = module_with(vec![]);
    fresh.import_markdown(path.to_str().unwrap(), &tx);
    assert!(matches!(
        fresh.modal,
        TodoModal::ImportPreview { duplicates: 0, .. }
    ));
    fresh.confirm_import(&tx);
    assert_eq!(fresh.store.items.len(), 1);
    let imported = &fresh.store.items[0];
    assert_eq!(imported.title, "fix `foo` bug");
    assert_eq!(imported.tags, vec!["urgent".to_string()]);
    assert_eq!(imported.collection.as_deref(), Some("new-collection"));
    assert!(
        fresh
            .store
            .collections
            .contains(&"new-collection".to_string())
    );
    assert_eq!(imported.priority, Some(Priority::High));
    assert_eq!(imported.due_at.as_deref(), Some("2026-12-31"));
    assert_eq!(imported.remind_at.as_deref(), Some("2026-12-30 09:00"));
    assert_eq!(imported.remind_repeat, Some(ReminderRepeat::Monthly));
    assert_eq!(imported.task_repeat, Some(ReminderRepeat::Weekly));
    assert_eq!(imported.branch.as_deref(), Some("fix/foo"));
    assert_eq!(imported.notes.as_deref(), Some("check logs"));
    assert_eq!(imported.subtasks.len(), 2);
    assert_eq!(imported.subtasks[0].title, "read `code`");
    assert!(imported.subtasks[0].done);
    assert!(!imported.subtasks[1].done);
    assert_eq!(imported.remind_anchor_day, Some(30));
    assert_eq!(imported.due_anchor_day, Some(31));

    // Re-importing the same file detects duplicates and skips them.
    fresh.import_markdown(path.to_str().unwrap(), &tx);
    assert!(matches!(
        fresh.modal,
        TodoModal::ImportPreview { duplicates: 1, .. }
    ));
    fresh.confirm_import(&tx);
    assert_eq!(fresh.store.items.len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_command_aliases_for_new_features() {
    let (mut m, tx, _rx) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 2,
        items: vec![item(1, "task", TodoStatus::Todo)],
        collections: vec!["work".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    assert!(m.handle_command("move work", &tx));
    assert_eq!(find(&m, 1).collection.as_deref(), Some("work"));
    assert!(m.handle_command("notes hello world", &tx));
    assert_eq!(find(&m, 1).notes.as_deref(), Some("hello world"));
    assert!(m.handle_command("detail", &tx));
    assert!(matches!(m.modal, TodoModal::Detail { id: 1, .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    assert!(m.handle_command("subtasks", &tx));
    assert!(matches!(m.modal, TodoModal::Subtasks { id: 1, .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
}

#[test]
fn test_store_version_and_rotating_backup() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("todos.json");

    let mut store = TodoStore {
        version: STORE_VERSION,
        next_id: 2,
        items: vec![item(1, "first", TodoStatus::Todo)],
        collections: Vec::new(),
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    };
    super::super::state::save_to(&path, &store);
    assert_eq!(load_from(&path).version, STORE_VERSION);
    assert!(!dir.join(format!("todos.json.{BACKUP_SUFFIX}")).exists());

    store.items[0].title = "second".to_string();
    super::super::state::save_to(&path, &store);
    let json = std::fs::read_to_string(&path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["version"], serde_json::json!(STORE_VERSION));
    assert!(json.contains("second"));
    let backup = dir.join(format!("todos.json.{BACKUP_SUFFIX}"));
    let backup_json = std::fs::read_to_string(&backup).expect("backup written");
    assert!(backup_json.contains("first"));
    assert!(!backup_json.contains("second"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_reminder_grace_skips_stale_and_fires_recent() {
    let now = chrono::Local::now().naive_local();
    let stale = (now - chrono::Duration::hours(REMINDER_GRACE_HOURS + 1))
        .format("%Y-%m-%d %H:%M")
        .to_string();
    let recent = (now - chrono::Duration::minutes(10))
        .format("%Y-%m-%d %H:%M")
        .to_string();
    let mut old = item(1, "old", TodoStatus::Todo);
    old.remind_at = Some(stale);
    let mut fresh = item(2, "fresh", TodoStatus::Todo);
    fresh.remind_at = Some(recent);
    let mut stale_repeat = item(3, "repeat", TodoStatus::Todo);
    stale_repeat.remind_at = Some(
        (now - chrono::Duration::days(3))
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    );
    stale_repeat.remind_repeat = Some(ReminderRepeat::Daily);

    let (mut m, _tx, _rx) = module_with(vec![old, fresh, stale_repeat]);
    assert_eq!(m.check_reminders(None), 1);
    assert!(find(&m, 1).remind_fired);
    assert!(find(&m, 2).remind_fired);
    assert!(!find(&m, 3).remind_fired);
    let next = parse_stamp(find(&m, 3).remind_at.as_deref().unwrap()).unwrap();
    assert!(next > chrono::Local::now().naive_local());
    // Second check does not re-fire.
    assert_eq!(m.check_reminders(None), 0);
}

#[test]
fn test_filtered_drag_keeps_hidden_items_in_place() {
    let (mut m, _tx, _rx) = module_with(vec![
        item(1, "keep b", TodoStatus::Todo),
        item(2, "hide h", TodoStatus::Todo),
        item(3, "keep c", TodoStatus::Todo),
    ]);
    m.apply_filter("keep".to_string());
    let visible: Vec<u64> = m
        .column_items(TodoColumn::Todo)
        .iter()
        .map(|i| i.id)
        .collect();
    assert_eq!(visible, vec![1, 3]);

    // Move visible item 1 below visible item 3.
    assert!(m.reorder_item(1, TodoColumn::Todo, 1));
    let visible: Vec<u64> = m
        .column_items(TodoColumn::Todo)
        .iter()
        .map(|i| i.id)
        .collect();
    assert_eq!(visible, vec![3, 1]);
    // Hidden item keeps its slot between the visible items.
    let ids: Vec<u64> = m.store.items.iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![3, 2, 1]);
    // Filter is untouched and selection points at the dragged item.
    assert_eq!(m.filter, "keep");
    assert_eq!(m.selected_item_id(), Some(1));
}

#[test]
fn test_due_quick_view_filters_today_and_overdue() {
    let today = today_date();
    let mut due_today = item(1, "today", TodoStatus::Todo);
    due_today.due_at = Some(format_due(today));
    let mut overdue = item(2, "overdue", TodoStatus::Todo);
    overdue.due_at = Some(format_due(today - chrono::Duration::days(1)));
    let mut future = item(3, "future", TodoStatus::Todo);
    future.due_at = Some(format_due(today + chrono::Duration::days(1)));
    let (mut m, tx, _rx) = module_with(vec![due_today, overdue, future]);

    assert!(m.handle_command("today", &tx));
    assert_eq!(m.filter, FILTER_DUE_TODAY);
    let ids: Vec<u64> = m.visible_items().iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![1]);

    assert!(m.handle_command("overdue", &tx));
    assert_eq!(m.filter, FILTER_DUE_OVERDUE);
    let ids: Vec<u64> = m.visible_items().iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![2]);
}

#[test]
fn test_subtask_o_inserts_after_selected() {
    let mut a = item(1, "task", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "one".to_string(),
            done: false,
        },
        Subtask {
            title: "two".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);
    action(&mut m, 's', &tx);
    // Row 0 is the parent itself (`own`).
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 0 }
    ));

    // Move to the first subtask row and insert right after it with `o`.
    press(&mut m, "j", &tx);
    press(&mut m, "o", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::SubtaskInput {
            id: 1,
            edit_index: None,
            insert_at: Some(1),
            ..
        }
    ));
    type_chars(&mut m, "middle", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(titles, vec!["one", "middle", "two"]);
    // The newly inserted subtask row (1 + own offset) stays selected.
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 2 }
    ));

    // Move to "two" and insert at the end via `o`.
    press(&mut m, "j", &tx);
    press(&mut m, "o", &tx);
    type_chars(&mut m, "last", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(titles, vec!["one", "middle", "two", "last"]);

    // `a` still appends at the very end.
    press(&mut m, "a", &tx);
    type_chars(&mut m, "tail", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(titles, vec!["one", "middle", "two", "last", "tail"]);
}

#[test]
fn test_subtask_modal_own_row_is_first_and_selectable() {
    let mut a = item(1, "task", TodoStatus::Todo);
    a.subtasks = vec![Subtask {
        title: "one".to_string(),
        done: false,
    }];
    let (mut m, tx, _rx) = module_with(vec![a]);
    action(&mut m, 's', &tx);
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 0 }
    ));

    // `o` on `own` inserts at the front of the subtask list.
    press(&mut m, "o", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::SubtaskInput {
            insert_at: Some(0),
            ..
        }
    ));
    type_chars(&mut m, "zero", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(titles, vec!["zero", "one"]);
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 1 }
    ));

    // `r` / `x` on `own` are rejected and change nothing.
    press(&mut m, "k", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 0 }
    ));
    press(&mut m, "r", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::Subtasks { id: 1, selected: 0 }
    ));
    press(&mut m, "x", &tx);
    assert_eq!(find(&m, 1).subtasks.len(), 2);

    // Enter / Space on `own` toggles the parent todo's status.
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
    assert!(find(&m, 1).completed_at.is_some());
    m.handle_key(key(KeyCode::Char(' ')), &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::InProgress);
    assert!(find(&m, 1).completed_at.is_none());
}

#[test]
fn test_board_selects_inline_subtasks_and_operates() {
    let mut a = item(1, "task", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "one".to_string(),
            done: false,
        },
        Subtask {
            title: "two".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);
    m.focus = TodoFocus::List;
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;

    // `j` enters the first subtask row instead of moving to the next todo.
    press(&mut m, "j", &tx);
    assert_eq!(m.selected_subtask, Some(0));
    press(&mut m, "j", &tx);
    assert_eq!(m.selected_subtask, Some(1));
    press(&mut m, "j", &tx);
    // Last subtask with no next todo keeps the cursor there.
    assert_eq!(m.selected_subtask, Some(1));
    press(&mut m, "k", &tx);
    assert_eq!(m.selected_subtask, Some(0));
    press(&mut m, "k", &tx);
    assert_eq!(m.selected_subtask, None);

    // Toggle with Enter, then with Space.
    press(&mut m, "j", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(find(&m, 1).subtasks[0].done);
    assert_eq!(find(&m, 1).status, TodoStatus::Todo);
    m.handle_key(key(KeyCode::Char(' ')), &tx);
    assert!(!find(&m, 1).subtasks[0].done);

    // `r` edits the focused subtask and returns to the board with it selected.
    press(&mut m, "r", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::SubtaskInput {
            edit_index: Some(0),
            origin: SubtaskInputOrigin::Board {
                selected_subtask: Some(0)
            },
            ..
        }
    ));
    for _ in 0.."one".len() {
        m.handle_key(key(KeyCode::Backspace), &tx);
    }
    type_chars(&mut m, "first", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(find(&m, 1).subtasks[0].title, "first");
    assert_eq!(m.selected_subtask, Some(0));

    // `o` inserts after the focused subtask.
    press(&mut m, "o", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::SubtaskInput {
            edit_index: None,
            insert_at: Some(1),
            ..
        }
    ));
    type_chars(&mut m, "between", &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(titles, vec!["first", "between", "two"]);
    assert_eq!(m.selected_subtask, Some(1));
    assert_eq!(m.modal, TodoModal::None);

    // `x` deletes the focused subtask and keeps the neighbor focused.
    press(&mut m, "x", &tx);
    let titles: Vec<&str> = find(&m, 1)
        .subtasks
        .iter()
        .map(|s| s.title.as_str())
        .collect();
    assert_eq!(titles, vec!["first", "two"]);
    assert_eq!(m.selected_subtask, Some(1));

    // Esc returns focus to the parent todo row.
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.selected_subtask, None);

    // Deleting the last remaining subtask returns to the parent row.
    press(&mut m, "j", &tx);
    assert_eq!(m.selected_subtask, Some(0));
    press(&mut m, "x", &tx);
    press(&mut m, "x", &tx);
    assert!(find(&m, 1).subtasks.is_empty());
    assert_eq!(m.selected_subtask, None);
}

#[test]
fn test_all_subtasks_done_auto_completes_parent_and_reopen_restores_in_progress() {
    let mut a = item(1, "task", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "one".to_string(),
            done: false,
        },
        Subtask {
            title: "two".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);

    // Completing only the first subtask leaves the parent untouched.
    m.toggle_subtask(1, 0, &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Todo);
    // Completing the last subtask completes the parent automatically.
    m.toggle_subtask(1, 1, &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
    assert!(find(&m, 1).completed_at.is_some());

    // Unticking any subtask reopens the completed parent as InProgress.
    m.toggle_subtask(1, 0, &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::InProgress);
    assert!(find(&m, 1).completed_at.is_none());

    // Ticking it again completes the parent again.
    m.toggle_subtask(1, 0, &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);

    // Undo reverts the whole step back to the previous subtask state.
    m.undo_last(&tx);
    assert_eq!(find(&m, 1).status, TodoStatus::InProgress);
    assert!(!find(&m, 1).subtasks[0].done);
}

#[test]
fn test_auto_complete_parent_spawns_repeating_next_occurrence() {
    let mut a = item(1, "daily", TodoStatus::Todo);
    a.task_repeat = Some(ReminderRepeat::Daily);
    a.subtasks = vec![Subtask {
        title: "one".to_string(),
        done: false,
    }];
    let (mut m, tx, _rx) = module_with(vec![a]);
    m.toggle_subtask(1, 0, &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
    assert_eq!(m.store.items.len(), 2);
    let next = m.store.items.iter().find(|i| i.id == 2).unwrap();
    assert_eq!(next.title, "daily");
    assert_eq!(next.status, TodoStatus::Todo);
    assert_eq!(next.subtasks.len(), 1);
    assert!(!next.subtasks[0].done);
    assert_eq!(next.task_repeat, Some(ReminderRepeat::Daily));
}

// ── Correctness regression suite (1-7) ────────────────────────────────────

#[test]
fn test_archive_all_done_in_repo_collection_only_archives_scope() {
    let mut a = item(1, "repo done", TodoStatus::Done);
    a.collection = Some("myrepo".to_string());
    let mut b = item(2, "other done", TodoStatus::Done);
    b.collection = Some("work".to_string());
    let (mut m, tx, _rx) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 3,
        items: vec![a, b],
        collections: vec!["work".to_string()],
        repo_collections: vec!["myrepo".to_string()],
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    m.sidebar_selected = m
        .sidebar_entries()
        .iter()
        .position(|e| matches!(e, SidebarEntry::RepoCollection(n) if n == "myrepo"))
        .unwrap();
    m.archive_all_done(&tx);
    assert!(find(&m, 1).is_archived());
    assert!(!find(&m, 2).is_archived());
}

#[test]
fn test_monthly_anchor_rebounds_on_due_and_reminder() {
    let due = chrono::NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
    let feb = shift_due_for_repeat(
        due,
        ReminderRepeat::Monthly,
        chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap(),
        due.day(),
    );
    assert_eq!(feb, chrono::NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    let mar = shift_due_for_repeat(
        due,
        ReminderRepeat::Monthly,
        chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
        due.day(),
    );
    assert_eq!(mar, chrono::NaiveDate::from_ymd_opt(2026, 3, 31).unwrap());

    let mut a = item(1, "anchored reminder", TodoStatus::Todo);
    a.remind_at = Some("2026-01-31 08:30".to_string());
    a.remind_repeat = Some(ReminderRepeat::Monthly);
    a.remind_anchor_day = Some(31);
    let (mut m, _tx, _rx) = module_with(vec![a]);
    assert_eq!(m.check_reminders(None), 0);
    let next = parse_stamp(find(&m, 1).remind_at.as_deref().unwrap()).unwrap();
    assert_eq!(next.day(), 31, "monthly anchor should rebound to the 31st");
}

#[test]
fn test_save_failure_sets_error_and_surfaces_toast() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-save-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let blocked = dir.join("todos.json");
    std::fs::create_dir_all(&blocked).unwrap();

    let mut store = TodoStore {
        version: STORE_VERSION,
        next_id: 2,
        items: vec![item(1, "task", TodoStatus::Todo)],
        collections: Vec::new(),
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    };
    assert!(super::super::state::save_to_checked(&blocked, &store).is_err());

    let (mut m, tx, mut rx) = module_with(vec![]);
    m.path = Some(blocked.clone());
    store.items[0].title = "changed".to_string();
    m.store = store;
    m.persist();
    assert!(m.persist_dirty, "persist should queue a debounced write");
    assert!(
        m.save_error.is_none(),
        "write happens on flush, not persist"
    );
    assert!(!m.flush_persist());
    assert!(m.save_error.is_some());
    m.update(&crate::action::Action::Tick, &tx);
    let notified = std::iter::from_fn(|| rx.try_recv().ok())
        .any(|action| format!("{action:?}").contains("保存 todos.json 失败"));
    assert!(
        notified,
        "save failure should be reported as an error toast"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_future_store_version_is_backed_up_and_read_only() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-future-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("todos.json");
    std::fs::write(
        &path,
        r#"{"version":99,"next_id":2,"items":[{"id":1,"title":"future"}],"collections":[],"repo_collections":[]}"#,
    )
    .unwrap();

    let (store, warning, read_only) = super::super::state::load_from_checked_with_state(&path);
    assert!(read_only);
    assert!(warning.unwrap().contains("99"));
    assert!(store.items.is_empty());
    let backup = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().contains("future"))
        .expect("future version file should be backed up");
    assert!(
        std::fs::read_to_string(backup.path())
            .unwrap()
            .contains(r#""version":99"#)
    );
    assert!(!path.exists(), "future file should be moved aside");

    let (mut m, tx, _rx) = module_with(vec![]);
    m.path = Some(path);
    m.read_only = true;
    m.handle_key(
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('n'),
            crossterm::event::KeyModifiers::NONE,
        ),
        &tx,
    );
    assert_eq!(m.modal, TodoModal::None);
    assert!(m.store.items.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_manual_parent_completion_does_not_reopen_when_unticking_subtask() {
    let mut a = item(1, "manual", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "one".to_string(),
            done: true,
        },
        Subtask {
            title: "two".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);
    // Parent is manually completed while one subtask is still open.
    m.toggle_parent_status(1, &tx);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
    m.toggle_subtask(1, 0, &tx);
    assert_eq!(
        find(&m, 1).status,
        TodoStatus::Done,
        "manually completed parent must stay Done when not all subtasks were done"
    );
}

#[test]
fn test_deleting_last_open_subtask_completes_parent() {
    let mut a = item(1, "last open", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "done".to_string(),
            done: true,
        },
        Subtask {
            title: "open".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);
    assert_eq!(m.delete_subtask(1, 1, &tx), 1);
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
}

#[test]
fn test_legacy_done_item_gets_completed_at_on_load() {
    let dir = std::env::temp_dir().join(format!("xdeck-todo-legacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("todos.json");
    std::fs::write(
        &path,
        r#"{"next_id":2,"items":[{"id":1,"title":"old done","status":"done","created_at":"2026-01-01 09:00"}]}"#,
    )
    .unwrap();
    let loaded = load_from(&path);
    assert_eq!(loaded.version, STORE_VERSION);
    assert_eq!(
        loaded.items[0].completed_at.as_deref(),
        Some("2026-01-01 09:00")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_repeat_cycle_order_matches_picker() {
    assert_eq!(ReminderRepeat::cycle(None), Some(ReminderRepeat::Daily));
    assert_eq!(
        ReminderRepeat::cycle(Some(ReminderRepeat::Daily)),
        Some(ReminderRepeat::Weekdays)
    );
    assert_eq!(
        ReminderRepeat::cycle(Some(ReminderRepeat::Weekdays)),
        Some(ReminderRepeat::Weekly)
    );
    assert_eq!(
        ReminderRepeat::cycle(Some(ReminderRepeat::Weekly)),
        Some(ReminderRepeat::Monthly)
    );
    assert_eq!(ReminderRepeat::cycle(Some(ReminderRepeat::Monthly)), None);
}

// ── Filter tokens / saved views / reminder reliability ────────────────────

#[test]
fn test_multi_token_filter_with_priority_status_negation_and_subtasks() {
    let mut a = item(1, "ship release", TodoStatus::InProgress);
    a.priority = Some(Priority::High);
    a.tags = vec!["rust".to_string()];
    a.subtasks = vec![Subtask {
        title: "write changelog".to_string(),
        done: false,
    }];
    let mut b = item(2, "ship docs", TodoStatus::Done);
    b.priority = Some(Priority::Low);
    let (mut m, _tx, _rx) = module_with(vec![a, b]);

    m.apply_filter("!high is:progress #rust".to_string());
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 1);

    // Plain tokens also match subtask titles.
    m.apply_filter("changelog".to_string());
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 1);

    // Negation excludes matching items.
    m.apply_filter("-rust".to_string());
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 2);

    m.apply_filter("!low is:done".to_string());
    assert_eq!(m.visible_items().len(), 1);
    assert_eq!(m.visible_items()[0].id, 2);
}

#[test]
fn test_saved_filter_views_command_roundtrip() {
    let mut urgent = item(1, "urgent fix", TodoStatus::Todo);
    urgent.priority = Some(Priority::High);
    let (mut m, tx, _rx) = module_with(vec![urgent, item(2, "cleanup", TodoStatus::Done)]);
    assert!(m.handle_command("fsave high=!high is:todo", &tx));
    assert_eq!(m.store.saved_filters.len(), 1);
    assert!(m.handle_command("fapply high", &tx));
    assert_eq!(m.filter, "!high is:todo");
    assert_eq!(m.visible_items().len(), 1);
    assert!(m.handle_command("fdel high", &tx));
    assert!(m.store.saved_filters.is_empty());
}

#[test]
fn test_reminder_list_missed_upcoming_and_jump() {
    let now = chrono::Local::now().naive_local();
    let mut missed = item(1, "missed reminder", TodoStatus::Todo);
    missed.collection = Some("work".to_string());
    missed.remind_at = Some(
        (now - chrono::Duration::hours(REMINDER_GRACE_HOURS + 2))
            .format(DATE_TIME_FMT)
            .to_string(),
    );
    let mut upcoming = item(2, "upcoming reminder", TodoStatus::Todo);
    upcoming.remind_at = Some(
        (now + chrono::Duration::hours(2))
            .format(DATE_TIME_FMT)
            .to_string(),
    );
    let (mut m, tx, _rx) = module_with_store(TodoStore {
        version: STORE_VERSION,
        next_id: 3,
        items: vec![missed, upcoming],
        collections: vec!["work".to_string()],
        repo_collections: Vec::new(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    });
    assert_eq!(m.check_reminders(None), 0);
    assert_eq!(m.missed_reminders, vec![1]);

    m.open_reminder_list();
    let (missed_ids, upcoming_ids) = m.reminder_list_entries();
    assert_eq!(missed_ids, vec![1]);
    assert_eq!(upcoming_ids, vec![2]);

    let enter = crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Enter,
        crossterm::event::KeyModifiers::NONE,
    );
    m.handle_key(enter, &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.selected_item_id(), Some(1));
    assert_eq!(m.current_entry().collection_name(), Some("work"));

    m.dismiss_missed_reminders(&tx);
    assert!(m.missed_reminders.is_empty());
}

// ── Subtask interactions (collapse / reorder / promote / icon toggle) ─────

#[test]
fn test_subtask_collapse_reorder_promote_and_icon_toggle() {
    let mut a = item(1, "parent", TodoStatus::Todo);
    a.collection = Some("work".to_string());
    a.tags = vec!["t".to_string()];
    a.priority = Some(Priority::High);
    a.subtasks = vec![
        Subtask {
            title: "one".to_string(),
            done: false,
        },
        Subtask {
            title: "two".to_string(),
            done: false,
        },
        Subtask {
            title: "three".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);
    m.focus = TodoFocus::List;
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;

    // Clicking the subtask status icon toggles it; clicking the text selects it.
    let packed = pack_board_subtask(0, 1).unwrap();
    m.handle_click_event(BOARD_SUBTASK, 0, packed, false, &tx);
    assert_eq!(m.selected_subtask, Some(1));
    assert!(!find(&m, 1).subtasks[1].done);
    m.handle_click_event(BOARD_SUBTASK_TOGGLE, 0, packed, false, &tx);
    assert!(find(&m, 1).subtasks[1].done);
    assert_eq!(m.selected_subtask, Some(1));

    // Keyboard reorder and undo.
    assert_eq!(m.move_subtask(1, 1, -1, &tx), Some(0));
    let titles = |m: &TodoModule| -> Vec<String> {
        find(m, 1)
            .subtasks
            .iter()
            .map(|s| s.title.clone())
            .collect()
    };
    assert_eq!(titles(&m), vec!["two", "one", "three"]);
    assert_eq!(m.reorder_subtask(1, 0, 2, &tx), Some(2));
    assert_eq!(titles(&m), vec!["one", "three", "two"]);
    m.undo_last(&tx);
    assert_eq!(titles(&m), vec!["two", "one", "three"]);

    // Collapse / expand with the inline cursor reset.
    m.selected_subtask = Some(0);
    m.toggle_collapse_current(&tx);
    assert!(m.collapsed_todos.contains(&1));
    assert_eq!(m.selected_subtask, None);
    m.toggle_collapse_current(&tx);
    assert!(!m.collapsed_todos.contains(&1));

    // Promote subtask "one" (index 1) to an independent todo.
    let new_id = m.promote_subtask(1, 1, &tx).expect("promoted");
    assert_eq!(titles(&m), vec!["two", "three"]);
    let promoted = find(&m, new_id);
    assert_eq!(promoted.title, "one");
    assert_eq!(promoted.status, TodoStatus::Todo);
    assert_eq!(promoted.collection.as_deref(), Some("work"));
    assert_eq!(promoted.tags, vec!["t".to_string()]);
    assert_eq!(promoted.priority, Some(Priority::High));
    assert_eq!(promoted.subtasks.len(), 0);
    m.undo_last(&tx);
    assert_eq!(titles(&m), vec!["two", "one", "three"]);
    assert!(m.store.items.iter().all(|i| i.id != new_id));
}

#[test]
fn test_promoting_last_open_subtask_completes_parent() {
    let mut a = item(1, "parent", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "done".to_string(),
            done: true,
        },
        Subtask {
            title: "open".to_string(),
            done: false,
        },
    ];
    let (mut m, tx, _rx) = module_with(vec![a]);
    let new_id = m.promote_subtask(1, 1, &tx).expect("promoted");
    assert_eq!(find(&m, 1).status, TodoStatus::Done);
    assert_eq!(find(&m, new_id).title, "open");
}

// ── Extended repeat rules (14) ────────────────────────────────────────────

#[test]
fn test_extended_repeat_parse_label_roundtrip_and_next_after() {
    use ReminderRepeat::*;
    let every_days = ReminderRepeat::parse_input("every 3d").unwrap().unwrap();
    assert_eq!(every_days, EveryNDays(3));
    assert_eq!(every_days.label(), "每 3 天");
    assert_eq!(
        ReminderRepeat::parse_label(&every_days.label()),
        Some(every_days)
    );

    let every_weeks = ReminderRepeat::parse_input("every 2w").unwrap().unwrap();
    assert_eq!(every_weeks, EveryNWeeks(2));
    assert_eq!(every_weeks.label(), "每 2 周");
    assert_eq!(
        ReminderRepeat::parse_label(&every_weeks.label()),
        Some(every_weeks)
    );
    assert_eq!(ReminderRepeat::parse_input("every 1d"), None);
    assert_eq!(ReminderRepeat::parse_input("every xd"), None);

    let days = ReminderRepeat::parse_input("weekdays mon,wed")
        .unwrap()
        .unwrap();
    assert_eq!(
        days,
        WeekdaysOn([true, false, true, false, false, false, false])
    );
    assert_eq!(days.label(), "周一/周三");
    assert_eq!(ReminderRepeat::parse_label(&days.label()), Some(days));
    assert_eq!(ReminderRepeat::parse_input("weekdays"), None);

    let nth = ReminderRepeat::parse_input("nth 2,wed").unwrap().unwrap();
    assert_eq!(nth, MonthlyNthWeekday { nth: 2, weekday: 2 });
    assert_eq!(nth.label(), "每月第 2 个周三");
    assert_eq!(ReminderRepeat::parse_label(&nth.label()), Some(nth));
    assert_eq!(ReminderRepeat::parse_input("nth 6,wed"), None);
    assert_eq!(ReminderRepeat::parse_input("nth 0,wed"), None);
    assert_eq!(ReminderRepeat::parse_input("nth 2,xyz"), None);

    let base = parse_stamp("2026-01-05 09:00").unwrap(); // Monday
    assert_eq!(
        EveryNDays(3)
            .next_after(base, 5)
            .format(DATE_TIME_FMT)
            .to_string(),
        "2026-01-08 09:00"
    );
    assert_eq!(
        EveryNWeeks(2)
            .next_after(base, 5)
            .format(DATE_TIME_FMT)
            .to_string(),
        "2026-01-19 09:00"
    );
    assert_eq!(
        days.next_after(base, 5).format(DATE_TIME_FMT).to_string(),
        "2026-01-07 09:00"
    );
    let wed = parse_stamp("2026-01-07 09:00").unwrap();
    assert_eq!(
        days.next_after(wed, 7).format(DATE_TIME_FMT).to_string(),
        "2026-01-12 09:00"
    );
    assert_eq!(
        nth.next_after(base, 5).format(DATE_TIME_FMT).to_string(),
        "2026-01-14 09:00"
    );
    let on_nth = parse_stamp("2026-01-14 09:00").unwrap();
    assert_eq!(
        nth.next_after(on_nth, 14).format(DATE_TIME_FMT).to_string(),
        "2026-02-11 09:00"
    );
}

#[test]
fn test_repeat_task_times_and_until_limits() {
    let mut a = item(1, "repeat", TodoStatus::Todo);
    a.task_repeat = Some(ReminderRepeat::EveryNDays(3));
    a.due_at = Some(format_due(today_date()));
    a.repeat_times = Some(2);
    let (mut m, tx, _rx) = module_with(vec![a]);

    // 2 remaining occurrences → spawns id 2 with 1, then id 3 with 0, then stops.
    m.toggle_parent_status(1, &tx);
    assert_eq!(m.store.items.len(), 2);
    assert_eq!(find(&m, 2).repeat_times, Some(1));
    m.toggle_parent_status(2, &tx);
    assert_eq!(m.store.items.len(), 3);
    assert_eq!(find(&m, 3).repeat_times, Some(0));
    m.toggle_parent_status(3, &tx);
    assert_eq!(m.store.items.len(), 3);

    // `repeat_until` in the past blocks any new occurrence.
    let mut b = item(10, "until", TodoStatus::Todo);
    b.task_repeat = Some(ReminderRepeat::Daily);
    b.due_at = Some(format_due(today_date()));
    b.repeat_until = Some(format_due(today_date() - chrono::Duration::days(1)));
    let (mut m2, tx2, _rx2) = module_with(vec![b]);
    m2.toggle_parent_status(10, &tx2);
    assert_eq!(m2.store.items.len(), 1);
    assert_eq!(find(&m2, 10).status, TodoStatus::Done);
}

#[test]
fn test_extended_repeat_markdown_roundtrip() {
    let mut a = item(1, "weekly sync", TodoStatus::Todo);
    a.task_repeat = Some(ReminderRepeat::EveryNWeeks(2));
    a.due_at = Some("2026-12-31".to_string());
    a.repeat_until = Some("2027-03-01".to_string());
    a.repeat_times = Some(4);
    let (m, _tx, _rx) = module_with(vec![a]);
    let md = m.render_markdown();
    assert!(md.contains("任务重复: 每 2 周"), "md={md}");
    assert!(md.contains("重复到: 2027-03-01"), "md={md}");
    assert!(md.contains("重复次数: 4"), "md={md}");
    let dir = std::env::temp_dir().join(format!("devbox-todo-repeat-md-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("repeat.md");
    std::fs::write(&path, &md).unwrap();
    let (mut target, tx2, _rx2) = module_with(vec![]);
    target.import_markdown(path.to_str().unwrap(), &tx2);
    assert!(matches!(target.modal, TodoModal::ImportPreview { .. }));
    target.confirm_import(&tx2);
    assert_eq!(target.store.items.len(), 1);
    let imported = &target.store.items[0];
    assert_eq!(imported.task_repeat, Some(ReminderRepeat::EveryNWeeks(2)));
    assert_eq!(imported.repeat_until.as_deref(), Some("2027-03-01"));
    assert_eq!(imported.repeat_times, Some(4));
    let _ = std::fs::remove_dir_all(&dir);
}

// ── Read-only sort view, collection styles, tag management (15) ───────────

#[test]
fn test_board_sort_views_are_read_only_and_preserve_selection() {
    let mut a = item(1, "low none", TodoStatus::Todo);
    a.priority = Some(Priority::Low);
    a.created_at = "2026-01-02 10:00".to_string();
    let mut b = item(2, "high march", TodoStatus::Todo);
    b.priority = Some(Priority::High);
    b.due_at = Some("2026-03-01".to_string());
    b.created_at = "2026-01-03 10:00".to_string();
    let mut c = item(3, "none jan", TodoStatus::Todo);
    c.due_at = Some("2026-01-15".to_string());
    c.created_at = "2026-01-01 10:00".to_string();
    let (mut m, tx, _rx) = module_with(vec![a, b, c]);
    m.focus = TodoFocus::List;
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;
    let ids = |m: &TodoModule| -> Vec<u64> {
        m.column_items(TodoColumn::Todo)
            .iter()
            .map(|i| i.id)
            .collect()
    };
    assert_eq!(ids(&m), vec![1, 2, 3]);

    m.set_board_sort(BoardSort::Priority, &tx);
    assert_eq!(ids(&m), vec![2, 1, 3]);
    assert_eq!(m.selected_item_id(), Some(1));
    // Drag / keyboard reorder is rejected in a read-only sort view.
    assert!(!m.reorder_item(2, TodoColumn::Todo, 2));
    assert_eq!(ids(&m), vec![2, 1, 3]);
    assert_eq!(m.board_sort, BoardSort::Priority);

    m.set_board_sort(BoardSort::Due, &tx);
    assert_eq!(ids(&m), vec![3, 2, 1]);
    m.set_board_sort(BoardSort::Created, &tx);
    assert_eq!(ids(&m), vec![2, 1, 3]);
    m.set_board_sort(BoardSort::Manual, &tx);
    assert_eq!(ids(&m), vec![1, 2, 3]);

    // Command and direct action key cycle reach the same states.
    assert!(m.handle_command("sort due", &tx));
    assert_eq!(m.board_sort, BoardSort::Due);
    assert!(m.handle_command("sort manual", &tx));
    assert_eq!(m.board_sort, BoardSort::Manual);
    action(&mut m, 'O', &tx);
    assert_eq!(m.board_sort, BoardSort::Priority);
    action(&mut m, 'O', &tx);
    assert_eq!(m.board_sort, BoardSort::Due);
    assert!(m.handle_command("sort invalid", &tx));
    assert_eq!(m.board_sort, BoardSort::Due);
}

#[test]
fn test_collection_icon_color_commands_and_lifecycle() {
    let (mut m, tx, _rx) = module_with(vec![]);
    m.store.collections = vec!["work".to_string(), "life".to_string()];
    m.store.repo_collections = vec!["repo".to_string()];

    assert!(m.handle_command("cicon work ★", &tx));
    assert!(m.handle_command("ccolor work green", &tx));
    assert_eq!(m.collection_icon_override("work"), Some("★"));
    assert_eq!(m.collection_color_override("work"), Some("green"));
    m.undo_last(&tx);
    assert_eq!(m.collection_color_override("work"), None);
    assert_eq!(m.collection_icon_override("work"), Some("★"));

    assert!(m.handle_command("cicon work clear", &tx));
    assert_eq!(m.collection_icon_override("work"), None);
    assert!(m.store.collection_styles.is_empty());

    // Repo collections can be styled too; grey normalizes to gray.
    assert!(m.handle_command("cicon repo R", &tx));
    assert!(m.handle_command("ccolor repo grey", &tx));
    assert_eq!(m.collection_icon_override("repo"), Some("R"));
    assert_eq!(m.collection_color_override("repo"), Some("gray"));

    // Multi-character icons, unknown colors and unknown collections are rejected.
    let before = m.store.collection_styles.clone();
    assert!(m.handle_command("cicon life abc", &tx));
    assert!(m.handle_command("ccolor life pink", &tx));
    assert!(m.handle_command("cicon missing ★", &tx));
    assert!(m.handle_command("ccolor missing red", &tx));
    assert_eq!(m.store.collection_styles, before);

    // Renaming a collection migrates its style; deleting removes it.
    assert!(m.handle_command("ccolor life blue", &tx));
    m.rename_collection("life", "home".to_string(), &tx);
    assert_eq!(m.collection_color_override("life"), None);
    assert_eq!(m.collection_color_override("home"), Some("blue"));
    m.delete_collection("home", &tx);
    assert_eq!(m.collection_color_override("home"), None);
}

#[test]
fn test_tag_rename_merge_and_delete_commands() {
    let mut a = item(1, "a", TodoStatus::Todo);
    a.tags = vec!["rust".to_string(), "work".to_string()];
    let mut b = item(2, "b", TodoStatus::Todo);
    b.tags = vec!["Rust".to_string(), "home".to_string()];
    let mut c = item(3, "c", TodoStatus::Todo);
    c.tags = vec!["work".to_string()];
    let (mut m, tx, _rx) = module_with(vec![a, b, c]);
    m.tag_filter = Some("rust".to_string());

    assert!(m.handle_command("tagrename rust systems", &tx));
    assert_eq!(
        find(&m, 1).tags,
        vec!["systems".to_string(), "work".to_string()]
    );
    assert_eq!(
        find(&m, 2).tags,
        vec!["systems".to_string(), "home".to_string()]
    );
    assert_eq!(m.tag_filter.as_deref(), Some("systems"));
    m.undo_last(&tx);
    assert_eq!(
        find(&m, 1).tags,
        vec!["rust".to_string(), "work".to_string()]
    );
    assert_eq!(
        find(&m, 2).tags,
        vec!["Rust".to_string(), "home".to_string()]
    );

    // Merging into an existing tag dedupes per item.
    assert!(m.handle_command("tagmerge rust home", &tx));
    assert_eq!(
        find(&m, 1).tags,
        vec!["home".to_string(), "work".to_string()]
    );
    assert_eq!(find(&m, 2).tags, vec!["home".to_string()]);

    // Deleting a tag removes it everywhere and clears an active tag filter.
    m.tag_filter = Some("work".to_string());
    assert!(m.handle_command("tagdel work", &tx));
    assert!(
        m.store
            .items
            .iter()
            .all(|i| !i.tags.iter().any(|t| t == "work"))
    );
    assert_eq!(m.tag_filter, None);
    m.undo_last(&tx);
    assert_eq!(
        find(&m, 1).tags,
        vec!["home".to_string(), "work".to_string()]
    );
    assert!(m.handle_command("tagdel unknown", &tx));
    assert!(find(&m, 1).tags.contains(&"work".to_string()));
}

// ── Undo budget and debounced persistence (15) ───────────────────────────

#[test]
fn test_undo_stack_is_trimmed_by_byte_budget() {
    let (mut m, tx, _rx) = module_with(vec![]);
    let mut big = m.store.clone();
    big.items.push(item(1, "big", TodoStatus::Todo));
    big.items[0].notes = Some("x".repeat(1_500_000));
    for _ in 0..4 {
        m.push_undo_snapshot(big.clone());
    }
    assert!(m.undo.len() < 4, "byte budget should drop oldest snapshots");
    assert!(
        m.undo_bytes <= UNDO_MAX_BYTES,
        "undo_bytes={} exceeds cap",
        m.undo_bytes
    );
    assert_eq!(m.undo.len(), m.undo_sizes.len());
    assert_eq!(m.undo_bytes, m.undo_sizes.iter().sum::<usize>());
    m.undo_last(&tx);
    assert_eq!(m.undo.len(), m.undo_sizes.len());
    assert_eq!(m.undo_bytes, m.undo_sizes.iter().sum::<usize>());
}

#[test]
fn test_persist_is_debounced_and_flushed_on_tick_and_drop() {
    use std::time::{Duration, Instant};
    let dir = std::env::temp_dir().join(format!("devbox-todo-debounce-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("todos.json");

    let (mut m, tx, _mut_rx) = module_with(vec![]);
    m.path = Some(path.clone());
    m.system_notify = false;
    m.add_todo("first".to_string(), &tx);
    m.add_todo("second".to_string(), &tx);
    assert!(m.persist_dirty);
    assert!(
        !path.exists(),
        "writes are coalesced until the debounce elapses"
    );
    m.persist_since = Some(Instant::now() - Duration::from_millis(MSG_PERSIST_DEBOUNCE_MS + 50));
    m.update(&crate::action::Action::Tick, &tx);
    assert!(!m.persist_dirty);
    let json = std::fs::read_to_string(&path).expect("debounced write flushed on tick");
    assert!(json.contains("first") && json.contains("second"));

    // A pending change is flushed when the module is dropped (app exit).
    m.add_todo("third".to_string(), &tx);
    assert!(m.persist_dirty);
    drop(m);
    let json = std::fs::read_to_string(&path).expect("pending write flushed on drop");
    assert!(json.contains("third"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_new_todo_uses_n_and_modal_captures_global_keys() {
    let (mut m, tx, _rx) = module_with(vec![]);
    assert!(!m.is_capturing_input());

    // Board: `n` opens the new-todo prompt, `o` no longer does.
    m.handle_key(key(KeyCode::Char('o')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert_eq!(
        m.modal,
        TodoModal::New {
            buffer: String::new()
        }
    );
    assert!(
        m.is_capturing_input(),
        "an open modal must capture global shortcuts"
    );

    // Typing `q` stays in the title instead of triggering the global quit key.
    m.handle_key(key(KeyCode::Char('q')), &tx);
    assert_eq!(
        m.modal,
        TodoModal::New {
            buffer: "q".to_string()
        }
    );
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.store.items.len(), 1);
    assert_eq!(m.store.items[0].title, "q");

    // Archive list also uses `n`; the sidebar uses `N` for collections and
    // opens the new-todo prompt on `n`.
    m.toggle_archive_view();
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert!(matches!(m.modal, TodoModal::New { .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    m.handle_key(key(KeyCode::Tab), &tx);
    assert_eq!(m.focus, TodoFocus::Sidebar);
    m.handle_key(key(KeyCode::Char('o')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    m.handle_key(key(KeyCode::Char('N')), &tx);
    assert!(matches!(m.modal, TodoModal::NewCollection { .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert!(matches!(m.modal, TodoModal::New { .. }));
    assert!(m.is_capturing_input());
}

#[test]
fn test_dd_is_gone_and_x_deletes_todo_and_collection() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "one", TodoStatus::Todo)]);
    m.store.collections = vec!["work".to_string()];

    // Board: `d` opens the read-only detail view (not a delete prefix); `x` still asks.
    m.focus = TodoFocus::List;
    press(&mut m, "d", &tx);
    assert!(matches!(m.modal, TodoModal::Detail { id: 1, .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    press(&mut m, "d", &tx);
    assert!(matches!(m.modal, TodoModal::Detail { id: 1, .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(m.store.items.len(), 1);
    press(&mut m, "x", &tx);
    assert!(matches!(m.modal, TodoModal::ConfirmDelete { .. }));
    m.handle_key(key(KeyCode::Char('n')), &tx);
    assert_eq!(m.store.items.len(), 1);

    // Delete key is no longer a delete alias.
    m.handle_key(key(KeyCode::Delete), &tx);
    assert_eq!(m.modal, TodoModal::None);

    // Sidebar: `x` opens the collection delete confirm (never deletes directly).
    m.select_sidebar(1);
    m.focus = TodoFocus::Sidebar;
    press(&mut m, "x", &tx);
    assert_eq!(
        m.modal,
        TodoModal::ConfirmDeleteCollection {
            name: "work".to_string()
        }
    );
}

#[test]
fn test_r_renames_todo_title_and_collection() {
    let (mut m, tx, _rx) = module_with(vec![item(1, "old", TodoStatus::Todo)]);
    m.store.collections = vec!["work".to_string()];

    // Board: `r` opens the title editor, `i` no longer does.
    press(&mut m, "i", &tx);
    assert_eq!(m.modal, TodoModal::None);
    press(&mut m, "r", &tx);
    assert!(matches!(m.modal, TodoModal::Edit { id: 1, .. }));
    for _ in 0.."old".len() {
        m.handle_key(key(KeyCode::Backspace), &tx);
    }
    for ch in "new".chars() {
        m.handle_key(key(KeyCode::Char(ch)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(find(&m, 1).title, "new");

    // Sidebar: `r` opens the rename-collection modal for a user collection.
    m.handle_key(key(KeyCode::Tab), &tx);
    assert_eq!(m.focus, TodoFocus::Sidebar);
    m.select_sidebar(1);
    assert_eq!(
        m.current_entry(),
        SidebarEntry::Collection("work".to_string())
    );
    press(&mut m, "r", &tx);
    assert!(matches!(
        m.modal,
        TodoModal::RenameCollection { ref old, .. } if old == "work"
    ));
    m.handle_key(key(KeyCode::Esc), &tx);
}

#[test]
fn test_direct_action_keys_replace_space_prefix() {
    let mut a = item(1, "one", TodoStatus::Todo);
    a.subtasks = vec![
        Subtask {
            title: "first".to_string(),
            done: false,
        },
        Subtask {
            title: "second".to_string(),
            done: false,
        },
    ];
    let b = item(2, "two", TodoStatus::Todo);
    let (mut m, tx, _rx) = module_with(vec![a, b]);
    m.focus = TodoFocus::List;
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;

    // `S` selects every todo in the current column.
    action(&mut m, 'S', &tx);
    assert_eq!(m.multi_selected.len(), 2);
    m.handle_key(key(KeyCode::Esc), &tx);
    assert!(m.multi_selected.is_empty());

    // `R` opens the reminder picker; `C` cycles the reminder repeat rule.
    action(&mut m, 'R', &tx);
    assert!(matches!(m.modal, TodoModal::ReminderPicker { .. }));
    m.handle_key(key(KeyCode::Esc), &tx);
    action(&mut m, 'C', &tx);
    assert_eq!(find(&m, 1).remind_repeat, Some(ReminderRepeat::Daily));

    // `V` toggles the archive view without a prefix.
    action(&mut m, 'V', &tx);
    assert_eq!(m.current_entry(), SidebarEntry::Archive);
    action(&mut m, 'V', &tx);
    assert_eq!(m.current_entry(), SidebarEntry::All);

    // `I` opens the Markdown import dialog (`i` stays for archive restore).
    action(&mut m, 'I', &tx);
    assert!(matches!(m.modal, TodoModal::ImportMarkdown { .. }));
    m.handle_key(key(KeyCode::Esc), &tx);

    // Focused inline subtask rows reorder with direct `J` / `K`.
    m.focus = TodoFocus::List;
    m.board_column = TodoColumn::Todo;
    m.board_selected = 0;
    press(&mut m, "j", &tx);
    assert_eq!(m.selected_subtask, Some(0));
    action(&mut m, 'J', &tx);
    assert_eq!(m.selected_subtask, Some(1));
    assert_eq!(find(&m, 1).subtasks[0].title, "second");
    assert_eq!(find(&m, 1).subtasks[1].title, "first");
}
