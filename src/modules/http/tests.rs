use super::*;

fn module_with_tree() -> HttpModule {
    let mut m = HttpModule::new();
    m.collections.clear();
    m.folders.clear();
    m.collapsed.clear();
    m.ensure_folder("My API/Auth");
    m.collections.push(HttpRequestSpec {
        name: "Health".to_string(),
        folder: Some("My API".to_string()),
        ..Default::default()
    });
    m.collections.push(HttpRequestSpec {
        name: "Login".to_string(),
        folder: Some("My API/Auth".to_string()),
        ..Default::default()
    });
    m.collections.push(HttpRequestSpec {
        name: "Root".to_string(),
        folder: None,
        ..Default::default()
    });
    m
}

fn row_label(m: &HttpModule, row: &CollectionRow) -> String {
    match row {
        CollectionRow::Folder {
            path,
            depth,
            count,
            collapsed,
        } => {
            format!(
                "{}{path} ({count}){}",
                "  ".repeat(*depth),
                if *collapsed { " [-]" } else { "" }
            )
        }
        CollectionRow::Request { index, depth } => {
            format!("{}{}", "  ".repeat(*depth), m.collections[*index].name)
        }
    }
}

#[test]
fn test_collection_tree_rows() {
    let mut m = module_with_tree();
    let labels: Vec<String> = m
        .collection_rows()
        .iter()
        .map(|r| row_label(&m, r))
        .collect();
    assert_eq!(
        labels,
        vec![
            "My API (2)",
            "  My API/Auth (1)",
            "    Login",
            "  Health",
            "Root"
        ]
    );

    // Collapsing a parent hides its children (including nested folders).
    m.collapsed.insert("My API".to_string());
    let labels: Vec<String> = m
        .collection_rows()
        .iter()
        .map(|r| row_label(&m, r))
        .collect();
    assert_eq!(labels, vec!["My API (2) [-]", "Root"]);

    // Collapsing the child only hides its own requests.
    m.collapsed.clear();
    m.collapsed.insert("My API/Auth".to_string());
    let labels: Vec<String> = m
        .collection_rows()
        .iter()
        .map(|r| row_label(&m, r))
        .collect();
    assert_eq!(
        labels,
        vec!["My API (2)", "  My API/Auth (1) [-]", "  Health", "Root"]
    );
}

#[test]
fn test_delete_folder_removes_descendants() {
    let mut m = module_with_tree();
    let (tx, _rx) = mpsc::unbounded_channel();
    m.delete_folder("My API", &tx);
    assert!(m.folders.is_empty());
    let remaining: Vec<&str> = m.collections.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(remaining, vec!["Root"]);
}

#[test]
fn test_create_folder_creates_ancestors_and_selects() {
    let mut m = HttpModule::new();
    m.collections.clear();
    m.folders.clear();
    let (tx, _rx) = mpsc::unbounded_channel();
    m.create_folder(" Team / Billing / Invoices ", &tx);
    assert_eq!(
        m.folders,
        vec!["Team", "Team/Billing", "Team/Billing/Invoices"]
    );
    let selected = m.selected_row();
    assert!(matches!(
        selected,
        Some(CollectionRow::Folder { ref path, .. }) if path == "Team/Billing/Invoices"
    ));
}

#[test]
fn test_sidebar_search_filters_requests_and_keeps_ancestors() {
    let mut m = module_with_tree();
    m.apply_sidebar_search("log".to_string());
    let labels: Vec<String> = m
        .collection_rows()
        .iter()
        .map(|r| row_label(&m, r))
        .collect();
    assert_eq!(labels, vec!["My API (1)", "  My API/Auth (1)", "    Login"]);

    m.apply_sidebar_search("GET".to_string());
    let labels: Vec<String> = m
        .collection_rows()
        .iter()
        .map(|r| row_label(&m, r))
        .collect();
    assert_eq!(
        labels,
        vec![
            "My API (2)",
            "  My API/Auth (1)",
            "    Login",
            "  Health",
            "Root",
        ]
    );

    m.apply_sidebar_search(String::new());
    assert_eq!(m.collection_rows().len(), 5);
}

#[test]
fn test_import_conflict_resolutions() {
    let mut m = module_with_tree();
    let (tx, _rx) = mpsc::unbounded_channel();
    let incoming = HttpRequestSpec {
        name: "Health".to_string(),
        method: HttpMethod::Post,
        url: "https://api.example.com/health2".to_string(),
        folder: Some("My API".to_string()),
        ..Default::default()
    };
    let bundle = ImportBundle {
        requests: vec![incoming.clone()],
        folders: vec!["My API".to_string()],
        environments: vec![HttpEnvironment {
            name: "Imported".to_string(),
            vars: vec![KeyValuePair::new("host", "api.example.com")],
        }],
    };
    let conflict = ImportConflictEntry {
        existing_idx: 0,
        incoming_idx: 0,
        resolution: Some(ConflictResolution::KeepBoth),
    };
    m.apply_import(&bundle, &[conflict], &tx);
    assert_eq!(m.collections.len(), 4);
    assert!(
        m.collections
            .iter()
            .any(|c| c.name == "Health (imported)" && c.method == HttpMethod::Post)
    );
    assert_eq!(m.environments.len(), 4);
    assert!(m.environments.iter().any(|e| e.name == "Imported"));

    let conflict = ImportConflictEntry {
        existing_idx: 0,
        incoming_idx: 0,
        resolution: Some(ConflictResolution::Overwrite),
    };
    m.apply_import(&bundle, &[conflict], &tx);
    assert_eq!(m.collections.len(), 4);
    assert_eq!(
        m.collections
            .iter()
            .filter(|c| c.name == "Health" && c.folder.as_deref() == Some("My API"))
            .count(),
        1
    );
    assert_eq!(
        m.collections
            .iter()
            .find(|c| c.name == "Health" && c.folder.as_deref() == Some("My API"))
            .unwrap()
            .method,
        HttpMethod::Post
    );

    let conflict = ImportConflictEntry {
        existing_idx: 0,
        incoming_idx: 0,
        resolution: Some(ConflictResolution::Skip),
    };
    m.apply_import(&bundle, &[conflict], &tx);
    assert_eq!(m.collections.len(), 4);
}

#[test]
fn test_delete_requires_confirmation_and_y_removes() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let mut m = module_with_tree();
    let (tx, _rx) = mpsc::unbounded_channel();
    // Focus sidebar on the "My API" folder row.
    m.focus = HttpFocus::Sidebar;
    m.sidebar_state.select(Some(0));
    m.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &tx);
    // Nothing removed yet; confirm modal is open.
    assert_eq!(m.collections.len(), 3);
    match &m.input_mode {
        InputMode::ConfirmDelete {
            target:
                DeleteTarget::Folder {
                    path,
                    requests,
                    folders,
                },
        } => {
            assert_eq!(path, "My API");
            assert_eq!(*requests, 2);
            assert_eq!(*folders, 2);
        }
        other => panic!("expected ConfirmDelete, got {other:?}"),
    }
    // Cancel with Esc leaves the data intact.
    m.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &tx);
    assert_eq!(m.collections.len(), 3);
    assert_eq!(m.input_mode, InputMode::Normal);

    // Reopen and confirm with y.
    m.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &tx);
    m.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
    assert_eq!(m.collections.len(), 1);
    assert!(m.folders.is_empty());
    assert_eq!(m.input_mode, InputMode::Normal);
}
