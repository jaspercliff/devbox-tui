use ratatui::{Terminal, backend::TestBackend};

use super::super::{TodoItem, TodoModal, TodoModule, TodoStatus, TodoStore};
use super::board::{item_line, render_todo};
use super::helpers::truncate_chars;
use crate::click::{self, Click};
use crate::modules::todo::{
    click_kind::{BOARD_ITEM, BOARD_SUBTASK, SIDEBAR},
    constants::STORE_VERSION,
    constants::*,
    git_bridge,
};

const TEST_WIDTH: u16 = 100;
const TEST_HEIGHT: u16 = 30;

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

#[test]
fn test_item_line_shows_status_and_collection_without_priority() {
    let item = test_item(TodoStatus::Done, Some("工作"));
    let line = item_line(&item, true, true, None);
    assert!(line.spans.iter().any(|s| s.content.contains("任务")));
    assert!(line.spans.iter().any(|s| s.content.contains("✓")));
    assert!(line.spans.iter().any(|s| s.content.contains("▌")));
    assert!(line.spans.iter().any(|s| s.content.contains("@工作")));
    assert!(!line.spans.iter().any(|s| s.content.trim() == "高"));

    // Collection badge is hidden when already inside a collection view.
    let line = item_line(&item, false, false, None);
    assert!(!line.spans.iter().any(|s| s.content.contains("@工作")));
}

#[test]
fn test_branch_modal_renders_prefix_preview_and_candidates() {
    let mut module = TodoModule::with_store(TodoStore::default(), None);
    let prefixes = git_bridge::branch_prefixes();
    let preview = git_bridge::branch_name(&prefixes[0], "add-login");
    module.modal = TodoModal::BranchName {
        id: 1,
        prefixes: prefixes.clone(),
        prefix_index: 0,
        buffer: "add-login".to_string(),
        candidates: vec!["add-login".to_string(), "login".to_string()],
        selected: Some(0),
        create_repo: true,
    };
    let mut terminal = Terminal::new(TestBackend::new(TEST_WIDTH, TEST_HEIGHT)).unwrap();
    terminal
        .draw(|frame| render_todo(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    let lines: Vec<String> = buffer
        .content()
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect();
    let text = lines.join("\n");
    // CJK glyphs occupy two cells, so assert on the ASCII parts of the dialog.
    assert!(text.contains("Git"));
    assert!(text.contains(&preview));
    assert!(text.contains(&format!(
        "{BRANCH_MODAL_ACTIVE_MARK}{}{BRANCH_MODAL_ACTIVE_MARK_END}",
        prefixes[0]
    )));
    assert!(text.contains("Enter"));
    assert!(text.contains("Tab/"));
    assert!(text.contains("add-login"));
}

#[test]
fn test_sidebar_renders_repo_group_below_archive() {
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 1,
            items: vec![],
            collections: vec!["Work".to_string()],
            repo_collections: vec!["alpha".to_string(), "beta".to_string()],
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    click::clear();
    let mut terminal = Terminal::new(TestBackend::new(TEST_WIDTH, TEST_HEIGHT)).unwrap();
    terminal
        .draw(|frame| render_todo(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    let text: String = buffer
        .content()
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    // TestBackend pads CJK glyphs with blank cells, so assert on the parts.
    let label = SIDEBAR_REPO_GROUP_LABEL.trim();
    let ascii = label.split_whitespace().next().unwrap_or_default();
    let cjk = label.chars().find(|c| !c.is_ascii()).unwrap_or_default();
    assert!(text.contains(ascii), "group label missing:\n{text}");
    assert!(text.contains(cjk), "group label missing:\n{text}");
    assert!(text.contains("alpha"));
    assert!(text.contains("beta"));

    // Rows: All, Work, separator, 归档, separator, group header, alpha, beta.
    // The hit regions must follow the visual rows, not the logical entry index.
    assert_eq!(click::hit(5, 7), Some(Click::Module(SIDEBAR, 3, 0)));
    assert_eq!(click::hit(5, 8), Some(Click::Module(SIDEBAR, 4, 0)));
    assert_eq!(module.sidebar_state.selected(), Some(0));

    module.sidebar_selected = 4;
    terminal
        .draw(|frame| render_todo(&mut module, frame, frame.area()))
        .unwrap();
    assert_eq!(module.sidebar_state.selected(), Some(7));
    click::clear();
}

#[test]
fn test_truncate_chars() {
    assert_eq!(truncate_chars("abcdef", 4), "abc…");
    assert_eq!(truncate_chars("abc", 4), "abc");
    assert_eq!(truncate_chars("abc", 0), "");
}

#[test]
fn test_branch_modal_long_input_keeps_tail_and_cursor_visible() {
    let mut module = TodoModule::with_store(TodoStore::default(), None);
    let prefixes = git_bridge::branch_prefixes();
    module.modal = TodoModal::BranchName {
        id: 1,
        prefixes,
        prefix_index: 0,
        buffer: format!("{}-TAIL", "a".repeat(120)),
        candidates: Vec::new(),
        selected: None,
        create_repo: false,
    };
    let mut terminal = Terminal::new(TestBackend::new(TEST_WIDTH, TEST_HEIGHT)).unwrap();
    terminal
        .draw(|frame| render_todo(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    let text: String = buffer
        .content()
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("TAIL"), "tail of long name hidden:\n{text}");
    assert!(text.contains(BRANCH_MODAL_CURSOR), "cursor hidden:\n{text}");
    assert!(
        text.contains(INPUT_OVERFLOW_MARKER),
        "overflow marker missing:\n{text}"
    );
}

#[test]
fn test_new_modals_render_without_panicking() {
    let mut rich = test_item(TodoStatus::Todo, Some("work"));
    rich.tags = vec!["docs".to_string()];
    rich.priority = Some(crate::modules::todo::Priority::High);
    rich.due_at = Some("2026-12-31".to_string());
    rich.remind_at = Some("2026-12-26 09:00".to_string());
    rich.remind_repeat = Some(crate::modules::todo::ReminderRepeat::Weekly);
    rich.notes = Some("some note".to_string());
    rich.subtasks = vec![crate::modules::todo::Subtask {
        title: "step".to_string(),
        done: false,
    }];
    rich.branch = Some("feat/demo".to_string());
    rich.task_repeat = Some(crate::modules::todo::ReminderRepeat::Daily);

    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 2,
            items: vec![rich],
            collections: vec!["work".to_string()],
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    let modals = vec![
        TodoModal::Notes {
            id: 1,
            buffer: "note".to_string(),
        },
        TodoModal::Subtasks { id: 1, selected: 0 },
        TodoModal::SubtaskInput {
            id: 1,
            edit_index: None,
            insert_at: None,
            origin: crate::modules::todo::SubtaskInputOrigin::Modal { selected: 0 },
            buffer: "new".to_string(),
        },
        TodoModal::Detail { id: 1, scroll: 0 },
        TodoModal::MovePicker {
            ids: vec![1],
            selected: 0,
        },
        TodoModal::DuePicker {
            ids: vec![1],
            selected: 0,
        },
        TodoModal::DueInput {
            ids: vec![1],
            buffer: "12-31".to_string(),
        },
        TodoModal::SnoozePicker { id: 1, selected: 0 },
        TodoModal::ConfirmDeleteBatch { ids: vec![1] },
        TodoModal::Tags {
            ids: vec![1],
            buffer: "tag".to_string(),
        },
        TodoModal::ImportMarkdown {
            buffer: "todos.md".to_string(),
        },
    ];
    for modal in modals {
        module.modal = modal;
        let mut terminal = Terminal::new(TestBackend::new(TEST_WIDTH, TEST_HEIGHT)).unwrap();
        terminal
            .draw(|frame| render_todo(&mut module, frame, frame.area()))
            .unwrap();
    }
}

fn render_lines(module: &mut TodoModule) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(TEST_WIDTH, TEST_HEIGHT)).unwrap();
    terminal
        .draw(|frame| render_todo(module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    buffer
        .content()
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect()
}

fn render_text(module: &mut TodoModule) -> String {
    render_lines(module).join("\n")
}

fn subtask_item(archived: bool) -> TodoItem {
    let mut item = test_item(TodoStatus::Todo, Some("work"));
    item.subtasks = vec![
        crate::modules::todo::Subtask {
            title: "write docs".to_string(),
            done: true,
        },
        crate::modules::todo::Subtask {
            title: "run tests".to_string(),
            done: false,
        },
    ];
    if archived {
        item.status = TodoStatus::Done;
        item.completed_at = Some("2026-12-10 10:00".to_string());
        item.archived_at = Some("2026-12-20 10:00".to_string());
    }
    item
}

#[test]
fn test_board_renders_subtask_lines_like_parent_status() {
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 2,
            items: vec![subtask_item(false)],
            collections: vec!["work".to_string()],
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    module.focus = crate::modules::todo::TodoFocus::List;
    let text = render_text(&mut module);
    assert!(
        text.contains("✓ write docs"),
        "done subtask missing:\n{text}"
    );
    assert!(
        text.contains("○ run tests"),
        "open subtask missing:\n{text}"
    );
    assert!(
        !text.contains("[x]") && !text.contains("[ ]"),
        "subtask rows should not use checkboxes:\n{text}"
    );
    assert!(
        !text.contains("1/2"),
        "subtask progress badge should be hidden:\n{text}"
    );
}

#[test]
fn test_archive_view_renders_subtask_lines() {
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 2,
            items: vec![subtask_item(true)],
            collections: vec!["work".to_string()],
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    module.toggle_archive_view();
    let text = render_text(&mut module);
    assert!(
        text.contains("✓ write docs"),
        "archived done subtask missing:\n{text}"
    );
    assert!(
        text.contains("○ run tests"),
        "archived open subtask missing:\n{text}"
    );
}

#[test]
fn test_subtasks_modal_shows_own_row_first() {
    let mut item = test_item(TodoStatus::Todo, None);
    item.subtasks = vec![crate::modules::todo::Subtask {
        title: "step".to_string(),
        done: false,
    }];
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 2,
            items: vec![item],
            collections: Vec::new(),
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    module.modal = TodoModal::Subtasks { id: 1, selected: 0 };
    let text = render_text(&mut module);
    assert!(text.contains("own"), "own row missing:\n{text}");
    assert!(text.contains("[ ] step"), "subtask row missing:\n{text}");
}

#[test]
fn test_board_selected_subtask_renders_focus_marker() {
    let mut item = test_item(TodoStatus::Todo, None);
    item.subtasks = vec![
        crate::modules::todo::Subtask {
            title: "first".to_string(),
            done: false,
        },
        crate::modules::todo::Subtask {
            title: "second".to_string(),
            done: false,
        },
    ];
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 2,
            items: vec![item],
            collections: Vec::new(),
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    module.focus = crate::modules::todo::TodoFocus::List;
    module.board_column = crate::modules::todo::TodoColumn::Todo;
    module.board_selected = 0;
    module.selected_subtask = Some(1);
    let text = render_text(&mut module);
    assert!(
        text.contains("▌  ○ second"),
        "focused subtask marker missing:\n{text}"
    );
    assert!(
        !text.contains("▌  ○ first"),
        "unfocused subtask should not carry the marker:\n{text}"
    );
}

#[test]
fn test_board_click_aligns_with_scrolled_viewport() {
    let items: Vec<TodoItem> = (0..30)
        .map(|idx| {
            let mut item = test_item(TodoStatus::Todo, None);
            item.id = idx as u64 + 1;
            item.title = format!("task-{idx:02}");
            item
        })
        .collect();
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: items.len() as u64 + 1,
            items,
            collections: Vec::new(),
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    module.focus = crate::modules::todo::TodoFocus::List;
    module.board_column = crate::modules::todo::TodoColumn::Todo;
    module.board_selected = 29;
    click::clear();
    let lines = render_lines(&mut module);
    let (y, line) = lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.contains("task-"))
        .expect("no todo rendered");
    let title_at = line.find("task-").expect("missing title") + "task-".len();
    let rendered_idx: u16 = line[title_at..title_at + 2]
        .parse()
        .expect("bad title suffix");
    assert_ne!(
        rendered_idx,
        0,
        "column should have scrolled:\n{}",
        lines.join("\n")
    );
    assert_eq!(
        click::hit(30, y as u16),
        Some(Click::Module(BOARD_ITEM, 0, rendered_idx)),
        "click row {y} should select rendered task-{rendered_idx:02}:\n{}",
        lines.join("\n")
    );
}

#[test]
fn test_board_click_subtask_row_selects_that_subtask() {
    let mut item = test_item(TodoStatus::Todo, None);
    item.title = "parent".to_string();
    item.subtasks = vec![
        crate::modules::todo::Subtask {
            title: "first step".to_string(),
            done: false,
        },
        crate::modules::todo::Subtask {
            title: "second step".to_string(),
            done: false,
        },
    ];
    let mut module = TodoModule::with_store(
        TodoStore {
            version: STORE_VERSION,
            next_id: 2,
            items: vec![item],
            collections: Vec::new(),
            repo_collections: Vec::new(),
            last_collection: None,
            saved_filters: Vec::new(),
            collection_styles: Default::default(),
        },
        None,
    );
    module.focus = crate::modules::todo::TodoFocus::List;
    module.board_column = crate::modules::todo::TodoColumn::Todo;
    click::clear();
    let lines = render_lines(&mut module);
    let y = lines
        .iter()
        .position(|line| line.contains("second step"))
        .expect("subtask row missing") as u16;
    let Some(Click::Module(kind, a, b)) = click::hit(30, y) else {
        panic!("no click registered at row {y}:\n{}", lines.join("\n"));
    };
    assert_eq!(kind, BOARD_SUBTASK);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    module.handle_click_event(kind, a, b, false, &tx);
    assert_eq!(module.board_selected, 0);
    assert_eq!(module.selected_subtask, Some(1));
}
