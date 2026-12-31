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
        repo_sub_collections: Default::default(),
        last_auto_archive: None,
    }
}

fn repo(name: &str) -> SidebarEntry {
    SidebarEntry::RepoCollection(name.to_string())
}

trait InsertSubCollection {
    fn insert_repo_sub_collection(&mut self, repo: &str, name: &str);
}

impl InsertSubCollection for TodoStore {
    fn insert_repo_sub_collection(&mut self, repo: &str, name: &str) {
        self.repo_sub_collections
            .entry(repo.to_string())
            .or_default()
            .push(name.to_string());
    }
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
    // Repository collections are auto-managed: renaming and deleting are rejected.
    m.handle_key(key(KeyCode::Char(KEY_RENAME)), &tx);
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

#[test]
fn test_repo_sub_collections_can_be_created_renamed_and_deleted() {
    let items = vec![item_in(1, "existing", TodoStatus::Todo, "alpha")];
    let (mut m, tx, _rx) =
        module_with_store(store_with(vec!["Work"], vec!["alpha", "beta"], items));
    let alpha_pos = position(&m, repo("alpha"));
    m.focus = TodoFocus::Sidebar;
    m.select_sidebar(alpha_pos);
    assert_eq!(m.current_entry(), repo("alpha"));

    // `N` under a repository collection creates a nested sub-collection.
    m.handle_key(key(KeyCode::Char(KEY_NEW_COLLECTION)), &tx);
    assert_eq!(
        m.modal,
        TodoModal::NewCollection {
            buffer: String::new(),
            repo: Some("alpha".to_string()),
        }
    );
    for c in "前端".chars() {
        m.handle_key(key(KeyCode::Char(c)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(
        m.store.repo_sub_collections.get("alpha"),
        Some(&vec!["前端".to_string()])
    );
    assert_eq!(m.store.collections, vec!["Work".to_string()]);
    let sub_entry = SidebarEntry::RepoSubCollection {
        repo: "alpha".to_string(),
        name: "前端".to_string(),
    };
    assert_eq!(m.current_entry(), sub_entry);
    let entries = m.sidebar_entries();
    let alpha_pos = position(&m, repo("alpha"));
    assert_eq!(entries[alpha_pos + 1], sub_entry);
    assert_eq!(entries[alpha_pos + 2], repo("beta"));
    assert!(m.move_targets().contains(&Some("前端".to_string())));

    // New todos in the sub-collection belong to it.
    m.add_todo("sub task".to_string(), &tx);
    assert_eq!(
        m.store.items.last().unwrap().collection.as_deref(),
        Some("前端")
    );
    assert_eq!(m.collection_count("前端"), 1);

    // Rename via `r` updates the nested name, todos and sidebar selection.
    m.focus = TodoFocus::Sidebar;
    m.handle_key(key(KeyCode::Char(KEY_RENAME)), &tx);
    assert!(matches!(m.modal, TodoModal::RenameCollection { .. }));
    for _ in 0.."前端".chars().count() {
        m.handle_key(key(KeyCode::Backspace), &tx);
    }
    for c in "后端".chars() {
        m.handle_key(key(KeyCode::Char(c)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert_eq!(
        m.store.repo_sub_collections.get("alpha"),
        Some(&vec!["后端".to_string()])
    );
    assert_eq!(
        m.store.items.last().unwrap().collection.as_deref(),
        Some("后端")
    );
    assert_eq!(
        m.current_entry(),
        SidebarEntry::RepoSubCollection {
            repo: "alpha".to_string(),
            name: "后端".to_string(),
        }
    );

    // Delete via `x` + confirm moves its todos out of the sub-collection.
    m.handle_key(key(KeyCode::Char('x')), &tx);
    assert_eq!(
        m.modal,
        TodoModal::ConfirmDeleteCollection {
            name: "后端".to_string()
        }
    );
    m.handle_key(key(KeyCode::Char('y')), &tx);
    assert_eq!(m.modal, TodoModal::None);
    assert!(!m.store.repo_sub_collections.contains_key("alpha"));
    assert!(
        m.store
            .items
            .iter()
            .all(|i| i.collection.as_deref() != Some("后端"))
    );
}

#[test]
fn test_enter_toggles_repo_sub_collections() {
    let items = vec![item_in(1, "web task", TodoStatus::Todo, "web")];
    let (mut m, tx, _rx) = module_with_store(store_with(
        vec!["Work"],
        vec!["alpha", "beta", "gamma"],
        items,
    ));
    m.add_collection_under(Some("alpha"), "web".to_string(), &tx);
    m.add_collection_under(Some("beta"), "api".to_string(), &tx);
    let web_entry = SidebarEntry::RepoSubCollection {
        repo: "alpha".to_string(),
        name: "web".to_string(),
    };
    assert!(m.sidebar_entries().contains(&web_entry));

    m.focus = TodoFocus::Sidebar;
    m.select_sidebar(position(&m, repo("alpha")));
    let selected = m.sidebar_selected;
    // Collapse: children disappear, focus and selection stay on the repo row.
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.focus, TodoFocus::Sidebar);
    assert_eq!(m.sidebar_selected, selected);
    assert_eq!(m.current_entry(), repo("alpha"));
    assert!(m.repo_is_collapsed("alpha"));
    assert!(!m.sidebar_entries().contains(&web_entry));
    assert!(m.sidebar_entries().contains(&repo("beta")));

    // Hidden children are skipped by sidebar navigation.
    m.handle_key(key(KeyCode::Char('j')), &tx);
    assert_eq!(m.current_entry(), repo("beta"));
    m.handle_key(key(KeyCode::Char('k')), &tx);
    assert_eq!(m.current_entry(), repo("alpha"));

    // Jumping to a todo inside a hidden sub-collection expands its repository.
    m.select_item(1);
    assert!(!m.repo_is_collapsed("alpha"));
    assert_eq!(m.current_entry(), web_entry);

    // Enter expands/collapses only repositories that actually have children.
    m.focus = TodoFocus::Sidebar;
    m.select_sidebar(position(&m, repo("alpha")));
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(m.repo_is_collapsed("alpha"));
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(!m.repo_is_collapsed("alpha"));
    assert!(m.sidebar_entries().contains(&web_entry));

    // Creating a sub-collection under a collapsed repository expands it.
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(m.repo_is_collapsed("alpha"));
    m.handle_key(key(KeyCode::Char('N')), &tx);
    for c in "ops".chars() {
        m.handle_key(key(KeyCode::Char(c)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert!(!m.repo_is_collapsed("alpha"));
    assert_eq!(
        m.current_entry(),
        SidebarEntry::RepoSubCollection {
            repo: "alpha".to_string(),
            name: "ops".to_string(),
        }
    );

    // A repository without children falls back to entering the list.
    m.focus = TodoFocus::Sidebar;
    m.select_sidebar(position(&m, repo("gamma")));
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(m.focus, TodoFocus::List);
}

#[test]
fn test_reorder_collections_and_sub_collections() {
    let mut store = store_with(vec!["Work", "Life", "Study"], vec!["alpha", "beta"], vec![]);
    store.insert_repo_sub_collection("alpha", "web");
    store.insert_repo_sub_collection("alpha", "api");
    store.insert_repo_sub_collection("beta", "ops");
    let (mut m, tx, mut rx) = module_with_store(store);
    m.focus = TodoFocus::List;

    // Custom collections reorder among themselves and follow the selection.
    let work = SidebarEntry::Collection("Work".to_string());
    let study = SidebarEntry::Collection("Study".to_string());
    assert!(m.reorder_collection(&work, &study, &tx));
    assert_eq!(m.store.collections, vec!["Life", "Study", "Work"]);
    assert_eq!(m.focus, TodoFocus::Sidebar);
    assert_eq!(m.current_entry(), work);
    assert_eq!(position(&m, work.clone()), m.sidebar_selected);
    assert!(
        messages(&mut rx)
            .iter()
            .any(|msg| msg.starts_with(MSG_COLLECTION_MOVED_PREFIX))
    );

    // Undo restores the previous order.
    m.undo_last(&tx);
    assert_eq!(m.store.collections, vec!["Work", "Life", "Study"]);

    // Sub-collections reorder within their repository only.
    let web = SidebarEntry::RepoSubCollection {
        repo: "alpha".to_string(),
        name: "web".to_string(),
    };
    let api = SidebarEntry::RepoSubCollection {
        repo: "alpha".to_string(),
        name: "api".to_string(),
    };
    let ops = SidebarEntry::RepoSubCollection {
        repo: "beta".to_string(),
        name: "ops".to_string(),
    };
    assert!(m.reorder_collection(&web, &api, &tx));
    assert_eq!(
        m.store.repo_sub_collections.get("alpha"),
        Some(&vec!["api".to_string(), "web".to_string()])
    );
    assert_eq!(m.current_entry(), web);
    assert_eq!(position(&m, web.clone()), m.sidebar_selected);

    // Non-siblings reject the drag.
    assert!(!m.reorder_collection(&web, &ops, &tx));
    assert!(!m.reorder_collection(&work, &SidebarEntry::Archive, &tx));
    assert!(!m.reorder_collection(&web, &study, &tx));
    assert!(!m.reorder_collection(&work, &work, &tx));
    assert_eq!(m.store.collections, vec!["Work", "Life", "Study"]);
    assert_eq!(
        m.store.repo_sub_collections.get("beta"),
        Some(&vec!["ops".to_string()])
    );
}

#[test]
fn test_repo_sub_collection_names_are_unique_and_repo_stays_locked() {
    let (mut m, tx, mut rx) =
        module_with_store(store_with(vec!["Work"], vec!["alpha", "beta"], vec![]));
    m.focus = TodoFocus::Sidebar;
    m.select_sidebar(position(&m, repo("alpha")));
    m.handle_key(key(KeyCode::Char(KEY_NEW_COLLECTION)), &tx);
    for c in "web".chars() {
        m.handle_key(key(KeyCode::Char(c)), &tx);
    }
    m.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(
        m.store.repo_sub_collections.get("alpha"),
        Some(&vec!["web".to_string()])
    );
    let _ = messages(&mut rx);

    // Duplicate names are rejected against sub-collections, custom collections
    // and repository collections alike.
    let (mut m2, tx2, mut rx2) =
        module_with_store(store_with(vec!["Work"], vec!["alpha", "beta"], vec![]));
    m2.focus = TodoFocus::Sidebar;
    m2.select_sidebar(position(&m2, repo("alpha")));
    m2.add_collection_under(Some("alpha"), "web".to_string(), &tx2);
    let _ = messages(&mut rx2);
    m2.add_collection_under(Some("beta"), "web".to_string(), &tx2);
    assert_eq!(m2.store.repo_sub_collections.get("beta"), None);
    assert!(
        messages(&mut rx2)
            .iter()
            .any(|msg| msg.starts_with(MSG_COLLECTION_EXISTS_PREFIX))
    );
    m2.add_collection_under(Some("alpha"), "Work".to_string(), &tx2);
    m2.add_collection_under(Some("alpha"), "beta".to_string(), &tx2);
    assert_eq!(
        m2.store.repo_sub_collections.get("alpha"),
        Some(&vec!["web".to_string()])
    );
    // Sub-collection names cannot be reused by custom collections.
    m2.add_collection("web".to_string(), &tx2);
    assert_eq!(m2.store.collections, vec!["Work".to_string()]);
    // Repository collections remain locked for rename and delete.
    m2.select_sidebar(position(&m2, repo("alpha")));
    m2.handle_key(key(KeyCode::Char(KEY_RENAME)), &tx2);
    assert_eq!(m2.modal, TodoModal::None);
    m2.handle_key(key(KeyCode::Char('x')), &tx2);
    assert_eq!(m2.modal, TodoModal::None);
    assert!(
        messages(&mut rx2)
            .iter()
            .any(|msg| msg == MSG_REPO_COLLECTION_MANAGED)
    );
}
