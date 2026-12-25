use super::*;
use crate::modules::http::workspace::HttpWorkspace;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn test_workspace() -> HttpWorkspace {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    HttpWorkspace::empty(std::env::temp_dir().join(format!(
        "devbox_http_test_{}_{}",
        std::process::id(),
        id
    )))
}

fn module_with_tree() -> HttpModule {
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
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
    m.workspace = test_workspace();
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

#[test]
fn test_rename_request_with_r_key() {
    let mut m = module_with_tree();
    let (tx, _rx) = mpsc::unbounded_channel();
    m.current = m.collections[0].clone();
    m.focus = HttpFocus::UrlBar;

    m.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE), &tx);
    assert!(matches!(m.input_mode, InputMode::RenamingRequest { .. }));

    // Clear and type new name via :rename command
    m.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &tx);
    assert_eq!(m.input_mode, InputMode::Normal);
    assert!(m.handle_command("rename Get Profile", &tx));
    assert_eq!(m.current.name, "Get Profile");
    assert_eq!(m.collections[0].name, "Get Profile");
}

#[test]
fn test_opencollection_workspace_direct_read_write_rename_delete() {
    use crate::modules::http::workspace::HttpWorkspace;

    let dir = std::env::temp_dir().join(format!("devbox_oc_ws_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("users")).unwrap();
    std::fs::create_dir_all(dir.join("environments")).unwrap();
    std::fs::write(
        dir.join("opencollection.yml"),
        "opencollection: 1.0.0\n\ninfo:\n  name: demo-api\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("environments/dev.yml"),
        "name: dev\nvariables:\n  - name: baseUrl\n    value: http://localhost:8080\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("users/list.yml"),
        "info:\n  name: List Users\n  type: http\n\nhttp:\n  method: GET\n  url: \"{{baseUrl}}/users\"\n",
    )
    .unwrap();

    let detected = HttpWorkspace::detect(&dir.join("users")).unwrap();
    assert_eq!(detected, dir);

    let data = HttpWorkspace::load(detected).unwrap();
    let mut ws = data.workspace;
    let reqs = data.requests;
    assert_eq!(ws.collection_name, "demo-api");
    assert_eq!(reqs.len(), 1);
    assert_eq!(data.folders, vec!["users".to_string()]);
    assert_eq!(data.environments.len(), 1);
    assert_eq!(data.environments[0].vars[0].value, "http://localhost:8080");

    // Rename & write directly to disk
    let mut updated = reqs[0].clone();
    updated.name = "Get All Users".to_string();
    ws.rename_request(&reqs[0].folder, &reqs[0].name, &updated)
        .unwrap();
    assert!(!dir.join("users/list.yml").exists());
    assert!(dir.join("users/Get All Users.yml").exists());

    // Delete removes file on disk
    ws.delete_request(&updated.folder, &updated.name).unwrap();
    assert!(!dir.join("users/Get All Users.yml").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_empty_workspace_lists_no_requests() {
    let dir = std::env::temp_dir().join(format!(
        "devbox_oc_empty_test_{}_{}",
        std::process::id(),
        TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let data = HttpWorkspace::load(dir.clone()).unwrap();
    assert!(data.requests.is_empty());
    assert!(data.folders.is_empty());
    assert!(data.environments.is_empty());
    assert!(HttpWorkspace::detect(&dir).is_none());
}

#[test]
fn test_aggregated_workspace_lists_child_collections() {
    let root = std::env::temp_dir().join(format!(
        "devbox_oc_agg_test_{}_{}",
        std::process::id(),
        TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (coll, req, env) in [("alpha", "Get Alpha", "dev"), ("beta", "Post Beta", "prod")] {
        let base = root.join(coll);
        std::fs::create_dir_all(base.join("environments")).unwrap();
        std::fs::write(
            base.join("opencollection.yml"),
            format!("opencollection: 1.0.0\n\ninfo:\n  name: {coll}\n"),
        )
        .unwrap();
        std::fs::write(
            base.join("req.yml"),
            format!(
                "info:\n  name: {req}\n  type: http\n\nhttp:\n  method: GET\n  url: \"http://localhost/{{{{url}}}}\"\n"
            ),
        )
        .unwrap();
        std::fs::write(
            base.join("environments").join(format!("{env}.yml")),
            format!("name: {env}\nvariables:\n  - name: url\n    value: http://{coll}.local\n"),
        )
        .unwrap();
    }

    assert_eq!(HttpWorkspace::resolve(&root), Some(root.clone()));
    let data = HttpWorkspace::load(root.clone()).unwrap();
    assert!(data.workspace.aggregated);
    assert_eq!(data.requests.len(), 2);
    assert_eq!(data.folders, vec!["alpha", "beta"]);
    assert_eq!(data.environments.len(), 2);
    assert_eq!(data.environments[0].name, "alpha/dev");
    assert_eq!(data.environments[1].name, "beta/prod");

    // Environment updates round-trip into the owning collection without prefixing the yml `name`.
    let ws = data.workspace;
    let mut env = data.environments[0].clone();
    env.vars[0].value = "http://changed.local".to_string();
    ws.write_environment(&env).unwrap();
    let reloaded = HttpWorkspace::load(root.clone()).unwrap();
    assert_eq!(
        reloaded.environments[0].vars[0].value,
        "http://changed.local"
    );
    assert_eq!(reloaded.environments[0].name, "alpha/dev");
    assert!(
        std::fs::read_to_string(root.join("alpha/environments/dev.yml"))
            .unwrap()
            .contains("name: dev")
    );

    // Root itself must not become a collection.
    assert!(!root.join("opencollection.yml").exists());

    let _ = std::fs::remove_dir_all(&root);
}
