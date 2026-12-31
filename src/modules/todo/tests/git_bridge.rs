use super::*;
use crate::modules::todo::{click_kind::*, constants::*, git_bridge};

fn notify_messages(rx: &mut mpsc::UnboundedReceiver<Action>) -> Vec<String> {
    let mut messages = Vec::new();
    while let Ok(action) = rx.try_recv() {
        if let Action::Notify { message, .. } = action {
            messages.push(message);
        }
    }
    messages
}

fn branch_dialog(m: &TodoModule) -> &TodoModal {
    assert!(matches!(m.modal, TodoModal::BranchName { .. }));
    &m.modal
}

#[test]
fn test_repo_collection_created_once_and_selected() {
    let (mut m, _, _) = module_with_store(TodoStore::default());
    assert!(m.ensure_repo_collection_named("demo-repo"));
    assert!(m.store.collections.is_empty());
    assert_eq!(m.store.repo_collections, vec!["demo-repo".to_string()]);
    assert_eq!(m.repo_collection.as_deref(), Some("demo-repo"));
    assert_eq!(
        m.current_entry(),
        SidebarEntry::RepoCollection("demo-repo".to_string())
    );
    assert_eq!(m.focus, TodoFocus::List);

    // Idempotent: no duplicate collection and no selection jump.
    assert!(!m.ensure_repo_collection_named("demo-repo"));
    assert_eq!(m.store.repo_collections.len(), 1);
    assert!(!m.ensure_repo_collection_named("All"));
    assert!(!m.ensure_repo_collection_named("归档"));
    assert!(!m.ensure_repo_collection_named("  "));
}

#[test]
fn test_english_title_generates_feat_branch_without_dialog() {
    let (mut m, tx, mut rx) = module_with(vec![item(1, "Add User Login", TodoStatus::Todo)]);
    select_item(&mut m, 1);
    m.open_branch_dialog(false, &tx);
    assert_eq!(m.modal, TodoModal::None);
    let prefix = git_bridge::branch_prefixes();
    let expected = git_bridge::branch_name(
        prefix
            .first()
            .map(String::as_str)
            .unwrap_or(DEFAULT_BRANCH_PREFIX),
        "add-user-login",
    );
    assert!(
        notify_messages(&mut rx)
            .iter()
            .any(|message| message.contains(&expected))
    );
}

#[test]
fn test_chinese_title_opens_dialog_with_candidates() {
    let (mut m, tx, _) = module_with(vec![item(1, "修复登录页面闪退", TodoStatus::Todo)]);
    select_item(&mut m, 1);
    m.open_branch_dialog(false, &tx);
    let TodoModal::BranchName {
        id,
        prefix_index,
        buffer,
        candidates,
        ..
    } = branch_dialog(&m)
    else {
        unreachable!()
    };
    assert_eq!(*id, 1);
    assert!(buffer.is_empty());
    assert!(!candidates.is_empty());
    assert!(candidates.iter().any(|c| c.contains("login")));
    let prefixes = git_bridge::branch_prefixes();
    if let Some(fix_idx) = prefixes.iter().position(|p| p == "fix") {
        assert_eq!(*prefix_index, fix_idx);
    }
}

#[test]
fn test_branch_dialog_prefix_candidate_and_confirm() {
    let (mut m, tx, mut rx) =
        module_with(vec![item(1, "修复 Kafka offset 闪退", TodoStatus::Todo)]);
    select_item(&mut m, 1);
    action(&mut m, KEY_BRANCH_DIALOG, &tx);
    assert!(matches!(m.modal, TodoModal::BranchName { .. }));
    let initial_prefix = match &m.modal {
        TodoModal::BranchName { prefix_index, .. } => *prefix_index,
        _ => unreachable!(),
    };

    // Tab cycles the prefix; Up/Down pick suggested names.
    m.handle_key(key(KeyCode::Tab), &tx);
    m.handle_key(key(KeyCode::Down), &tx);
    let TodoModal::BranchName {
        prefixes,
        prefix_index,
        buffer,
        candidates,
        selected,
        ..
    } = branch_dialog(&m)
    else {
        unreachable!()
    };
    assert_eq!(*prefix_index, (initial_prefix + 1) % prefixes.len());
    assert_eq!(*selected, Some(0));
    assert_eq!(buffer, &candidates[0]);
    let expected = git_bridge::branch_from_parts(prefixes, *prefix_index, buffer).unwrap();

    // Typing replaces the picked candidate with a custom name.
    m.handle_key(key(KeyCode::Char('x')), &tx);
    let TodoModal::BranchName {
        buffer, selected, ..
    } = branch_dialog(&m)
    else {
        unreachable!()
    };
    assert!(buffer.ends_with('x'));
    assert_eq!(*selected, None);
    m.handle_key(key(KeyCode::Backspace), &tx);
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert!(
        notify_messages(&mut rx)
            .iter()
            .any(|message| message.contains(&expected))
    );
}

#[test]
fn test_branch_command_opens_dialog_for_english_title() {
    let (mut m, tx, _) = module_with(vec![item(1, "Add OAuth login", TodoStatus::Todo)]);
    select_item(&mut m, 1);
    assert!(m.handle_command(CMD_GIT_BRANCH, &tx));
    let TodoModal::BranchName { buffer, .. } = branch_dialog(&m) else {
        unreachable!()
    };
    assert_eq!(buffer, "add-oauth-login");
    m.handle_key(key(KeyCode::Esc), &tx);
    assert_eq!(m.modal, TodoModal::None);
}

#[test]
fn test_click_prefix_and_candidate_in_branch_dialog() {
    let (mut m, tx, _) = module_with(vec![item(1, "修复登录页面闪退", TodoStatus::Todo)]);
    select_item(&mut m, 1);
    action(&mut m, KEY_BRANCH_DIALOG, &tx);
    let target = git_bridge::branch_prefixes().len().saturating_sub(1) as u16;
    m.handle_click(BRANCH_PREFIX, target, 0, false, &tx);
    let TodoModal::BranchName { prefix_index, .. } = branch_dialog(&m) else {
        unreachable!()
    };
    assert_eq!(*prefix_index, target as usize);

    m.handle_click(MODAL_OPTION, 0, 0, false, &tx);
    let TodoModal::BranchName {
        buffer,
        candidates,
        selected,
        ..
    } = branch_dialog(&m)
    else {
        unreachable!()
    };
    assert_eq!(*selected, Some(0));
    assert_eq!(buffer, &candidates[0]);
}

#[test]
fn test_invalid_branch_name_keeps_dialog_open() {
    let (mut m, tx, mut rx) = module_with(vec![item(1, "修复登录页面", TodoStatus::Todo)]);
    select_item(&mut m, 1);
    action(&mut m, KEY_BRANCH_DIALOG, &tx);
    // No name typed yet: confirm is rejected and the dialog stays open.
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(matches!(m.modal, TodoModal::BranchName { .. }));
    assert!(
        notify_messages(&mut rx)
            .iter()
            .any(|message| message == MSG_BRANCH_EMPTY)
    );
}
