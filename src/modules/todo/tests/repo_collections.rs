use super::*;
use crate::modules::todo::constants::STORE_VERSION;
use crate::modules::todo::constants::*;

fn messages(rx: &mut mpsc::UnboundedReceiver<Action>) -> Vec<String> {
    let mut messages = Vec::new();
    while let Ok(action) = rx.try_recv() {
        if let Action::Notify { message, .. } = action {
            messages.push(message);
        }
    }
    messages
}

fn store_with(
    collections: Vec<&str>,
    repo_collections: Vec<&str>,
    items: Vec<TodoItem>,
) -> TodoStore {
    TodoStore {
        version: STORE_VERSION,
        next_id: items.iter().map(|i| i.id).max().unwrap_or(0) + 1,
        items,
        collections: collections.into_iter().map(str::to_string).collect(),
        repo_collections: repo_collections.into_iter().map(str::to_string).collect(),
        last_collection: None,
        saved_filters: Vec::new(),
        collection_styles: Default::default(),
    }
}

fn repo(name: &str) -> SidebarEntry {
    SidebarEntry::RepoCollection(name.to_string())
}

fn position(m: &TodoModule, entry: SidebarEntry) -> usize {
    m.sidebar_entries()
        .iter()
        .position(|e| *e == entry)
        .unwrap()
}

#[test]
fn test_repo_collections_are_grouped_below_archive() {
    let (m, _, _) = module_with_store(store_with(vec!["Work"], vec!["alpha", "beta"], vec![]));
    assert_eq!(
        m.sidebar_entries(),
        vec![
            SidebarEntry::All,
            SidebarEntry::Collection("Work".to_string()),
            SidebarEntry::Archive,
            repo("alpha"),
            repo("beta"),
        ]
    );
    // Session keys remain unique even when a user collection shares the name.
    assert_eq!(repo("alpha").key(), format!("{REPO_ENTRY_KEY_PREFIX}alpha"));
    assert_eq!(repo("alpha").collection_name(), Some("alpha"));
    assert_eq!(SidebarEntry::Archive.label(), "归档");
}

#[test]
fn test_each_repository_keeps_its_own_collection() {
    let (mut m, tx, _) = module_with_store(store_with(vec![], vec![], vec![]));
    assert!(m.ensure_repo_collection_named("alpha"));
    assert!(m.ensure_repo_collection_named("beta"));
    assert_eq!(m.store.repo_collections, vec!["alpha", "beta"]);
    assert!(m.store.collections.is_empty());
    assert_eq!(m.repo_collection.as_deref(), Some("beta"));
    assert_eq!(m.current_entry(), repo("beta"));

    m.add_todo("Beta only".to_string(), &tx);
    assert_eq!(m.store.items[0].collection.as_deref(), Some("beta"));
    m.select_sidebar(position(&m, repo("alpha")));
    assert!(m.visible_items().is_empty());
    m.add_todo("Alpha only".to_string(), &tx);
    assert_eq!(m.store.items[1].collection.as_deref(), Some("alpha"));
}

#[test]
fn test_legacy_repo_collection_migrates_out_of_user_group() {
    let items = vec![item_in(1, "old", TodoStatus::Todo, "alpha")];
    let (mut m, _, _) = module_with_store(store_with(vec!["alpha"], vec![], items));
    assert!(m.ensure_repo_collection_named("alpha"));
    assert!(m.store.collections.is_empty());
    assert_eq!(m.store.repo_collections, vec!["alpha"]);
    assert_eq!(m.current_entry(), repo("alpha"));
    assert_eq!(m.visible_items().len(), 1);
    assert!(!m.ensure_repo_collection_named("alpha"));
}

#[test]
fn test_open_defaults_to_active_repo_collection() {
    let (mut m, _, _) = module_with_store(store_with(vec!["Work"], vec!["alpha", "beta"], vec![]));
    m.ensure_repo_collection_named("beta");

    // The active repository wins over a saved user collection.
    m.restore_session(Some("Work"), Some("list"), Some("todo"), 0, 0);
    assert_eq!(m.current_entry(), repo("beta"));

    // Even when the last session sat on another repository's collection, the
    // current repository wins on startup.
    m.restore_session(Some(&repo("alpha").key()), Some("list"), Some("todo"), 0, 0);
    assert_eq!(m.current_entry(), repo("beta"));

    // Outside a Git worktree the saved collection is restored as usual.
    let (mut m, _, _) = module_with_store(store_with(vec!["Work"], vec!["alpha"], vec![]));
    m.restore_session(Some("Work"), Some("list"), Some("todo"), 0, 0);
    assert_eq!(m.current_entry(), SidebarEntry::Collection("Work".into()));
    m.restore_session(Some(&repo("alpha").key()), None, None, 0, 0);
    assert_eq!(m.current_entry(), repo("alpha"));
}

#[test]
fn test_repo_collections_are_managed_and_name_conflicts_rejected() {
    let (mut m, tx, mut rx) = module_with_store(store_with(vec!["Work"], vec!["alpha"], vec![]));
    m.select_sidebar(position(&m, repo("alpha")));
    m.focus = TodoFocus::Sidebar;
    m.handle_key(key(KeyCode::Char('i')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    m.handle_key(key(KeyCode::Char('x')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert!(
        messages(&mut rx)
            .iter()
            .any(|msg| msg == MSG_REPO_COLLECTION_MANAGED)
    );

    m.add_collection("alpha".to_string(), &tx);
    assert_eq!(m.store.collections, vec!["Work"]);
    m.rename_collection("Work", "alpha".to_string(), &tx);
    assert_eq!(m.store.collections, vec!["Work"]);
    assert!(
        messages(&mut rx)
            .iter()
            .any(|msg| msg == MSG_REPO_COLLECTION_CONFLICT)
    );
}

#[test]
fn test_sidebar_navigation_reaches_repo_group() {
    let (mut m, tx, _) = module_with_store(store_with(vec![], vec!["alpha"], vec![]));
    m.focus = TodoFocus::Sidebar;
    m.handle_key(key(KeyCode::Char('j')), &tx);
    assert_eq!(m.current_entry(), SidebarEntry::Archive);
    m.handle_key(key(KeyCode::Char('j')), &tx);
    assert_eq!(m.current_entry(), repo("alpha"));
    m.handle_key(key(KeyCode::Char('G')), &tx);
    assert_eq!(m.current_entry(), repo("alpha"));
    assert!(m.is_board());

    // `v` toggles to the archive entry (no longer the last entry).
    m.toggle_archive_view();
    assert_eq!(m.current_entry(), SidebarEntry::Archive);
    m.toggle_archive_view();
    assert_eq!(m.current_entry(), SidebarEntry::All);
}
