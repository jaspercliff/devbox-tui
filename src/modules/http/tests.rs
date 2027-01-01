use super::*;
use crate::modules::http::code_link::{
    CodeLink, attach_doc_link, parse_doc_link, strip_doc_marker,
};
use crate::modules::http::code_picker::CodeCandidate;
use crate::modules::http::oc_yaml::OC_FILE_NAME;
use crate::modules::http::workspace::{HttpWorkspace, resolve_startup_root};
use crate::modules::http::workspace_picker::WorkspaceEntry;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn test_workspace() -> HttpWorkspace {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    HttpWorkspace::empty(std::env::temp_dir().join(format!(
        "xdeck_http_test_{}_{}",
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

#[test]
fn test_import_curl_command_updates_current_request() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
    m.import_curl_command(
        "curl -X POST 'https://api.example.com/items?page=2' -H 'Accept: application/json' -H 'Authorization: Bearer tok' --data-raw '{\"name\":\"Ada\"}'",
        &tx,
    );
    assert_eq!(m.current.method, HttpMethod::Post);
    assert_eq!(m.current.url, "https://api.example.com/items");
    assert_eq!(m.current.params.len(), 1);
    assert_eq!(m.current.body_type, BodyType::Json);
    assert!(matches!(m.current.auth, AuthConfig::Bearer { token } if token == "tok"));
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));
}

#[test]
fn test_ai_command_without_response_reports_error() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
    m.response = None;
    m.response_error = None;
    assert!(m.handle_command("ai", &tx));
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify { is_error: true, .. })
    ));
}

#[test]
fn test_import_curl_input_mode_requires_enter() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
    m.input_mode = InputMode::ImportCurl {
        buffer: String::new(),
    };
    for ch in "curl https://example.com/ping".chars() {
        m.handle_key(KeyEvent::from(KeyCode::Char(ch)), &tx);
    }
    m.handle_key(KeyEvent::from(KeyCode::Enter), &tx);
    assert_eq!(m.current.url, "https://example.com/ping");
    assert_eq!(m.input_mode, InputMode::Normal);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));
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

    let dir = std::env::temp_dir().join(format!("xdeck_oc_ws_test_{}", std::process::id()));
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
fn test_apply_doc_edit_updates_current_docs_and_keeps_folder() {
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
    m.collections.clear();
    m.folders.clear();
    m.current.folder = Some("My API".to_string());
    m.current.docs = "旧文档".to_string();
    m.start_doc_edit();
    assert_eq!(m.input_mode, InputMode::EditingDoc);
    assert_eq!(m.doc_editor.lines().join("\n"), "旧文档");

    m.doc_editor = HttpModule::make_textarea("123\n345\n");
    let (tx, _rx) = mpsc::unbounded_channel();
    m.apply_doc_edit(&tx);
    assert_eq!(m.input_mode, InputMode::Normal);
    assert_eq!(m.current.docs, "123\n345");
    assert_eq!(m.current.folder.as_deref(), Some("My API"));
    assert_eq!(m.doc_editor.lines().join("\n"), "123\n345");
}

#[test]
fn test_empty_workspace_lists_no_requests() {
    let dir = std::env::temp_dir().join(format!(
        "xdeck_oc_empty_test_{}_{}",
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
        "xdeck_oc_agg_test_{}_{}",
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

const STARTUP_OC_CONTENT: &str = "opencollection: 1.0.0\n\ninfo:\n  name: startup-test\n";

fn startup_test_dir(label: &str) -> std::path::PathBuf {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "xdeck_http_startup_{}_{}_{}",
        std::process::id(),
        label,
        id
    ))
}

fn make_oc_collection(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("opencollection.yml"), STARTUP_OC_CONTENT).unwrap();
}

#[test]
fn test_configured_work_dir_wins_over_cwd() {
    let cwd_root = startup_test_dir("cwd");
    let configured_root = startup_test_dir("configured");
    make_oc_collection(&cwd_root);
    make_oc_collection(&configured_root);

    assert_eq!(
        resolve_startup_root(Some(configured_root.clone()), Some(&cwd_root)),
        Some(configured_root.clone())
    );

    // A configured parent aggregating collections resolves to itself.
    let aggregate = startup_test_dir("aggregate");
    make_oc_collection(&aggregate.join("alpha"));
    make_oc_collection(&aggregate.join("beta"));
    assert_eq!(
        resolve_startup_root(Some(aggregate.clone()), Some(&cwd_root)),
        Some(aggregate.clone())
    );

    // A configured path nested inside a collection resolves to its root.
    let nested = configured_root.join("users");
    std::fs::create_dir_all(&nested).unwrap();
    assert_eq!(
        resolve_startup_root(Some(nested), Some(&cwd_root)),
        Some(configured_root.clone())
    );

    let _ = std::fs::remove_dir_all(&cwd_root);
    let _ = std::fs::remove_dir_all(&configured_root);
    let _ = std::fs::remove_dir_all(&aggregate);
}

#[test]
fn test_startup_autodiscovery_and_fallback() {
    let root = startup_test_dir("auto");
    make_oc_collection(&root);
    let nested = root.join("users");
    std::fs::create_dir_all(&nested).unwrap();

    assert_eq!(
        resolve_startup_root(None, Some(&nested)),
        Some(root.clone())
    );

    let empty = startup_test_dir("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(resolve_startup_root(None, Some(&empty)), None);
    assert_eq!(resolve_startup_root(None, None), None);

    // A configured directory without any collection stays usable: the marker
    // is created on the first save.
    assert_eq!(
        resolve_startup_root(Some(empty.clone()), Some(&root)),
        Some(empty.clone())
    );

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&empty);
}

#[test]
fn test_select_history_from_telescope_loads_request() {
    let mut m = module_with_tree();
    // History is persisted on disk; clear loaded entries so index 0 is the one below.
    m.history.clear();
    m.history.push(HttpHistoryEntry {
        timestamp: "2026-01-01 00:00".to_string(),
        status: Some(200),
        duration_ms: Some(12),
        error: None,
        workspace: None,
        collection: None,
        spec: HttpRequestSpec {
            name: "History req".to_string(),
            url: "https://example.com/health".to_string(),
            ..Default::default()
        },
    });
    m.sidebar_search = "login".to_string();
    m.select_history(0);
    assert!(m.sidebar_search.is_empty());
    assert_eq!(m.sidebar_tab, SidebarTab::History);
    assert_eq!(m.history_state.selected(), Some(0));
    assert_eq!(m.current.url, "https://example.com/health");
}

#[test]
fn test_bind_code_candidate_persists_manual_marker() {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "xdeck_http_code_link_{}_{}",
        std::process::id(),
        id
    ));
    let _ = std::fs::remove_dir_all(&root);

    let mut ws = HttpWorkspace::empty(root.clone());
    let spec = HttpRequestSpec {
        name: "list".to_string(),
        folder: Some("sys-user-controller".to_string()),
        docs: "## Users".to_string(),
        ..Default::default()
    };
    ws.write_request(&spec).unwrap();

    let data = HttpWorkspace::load(root.clone()).unwrap();
    let mut m = HttpModule::new();
    m.workspace = data.workspace;
    m.collections = data.requests;
    m.folders = data.folders;
    m.current = m.collections[0].clone();
    let (tx, _rx) = mpsc::unbounded_channel();
    let candidate = CodeCandidate {
        file: "src/main/java/com/demo/DemoController.java".to_string(),
        line: 12,
        symbol: "demo".to_string(),
    };
    m.bind_code_candidate(candidate, &tx);

    assert!(!m.code_picker.active);
    let link = parse_doc_link(&m.current.docs).unwrap();
    assert_eq!(link.file, "src/main/java/com/demo/DemoController.java");
    assert_eq!(link.line, Some(12));
    assert_eq!(link.symbol.as_deref(), Some("demo"));
    assert!(link.manual);
    assert_eq!(strip_doc_marker(&m.current.docs), "## Users");

    let reloaded = HttpWorkspace::load(root.clone()).unwrap();
    let saved = &reloaded.requests[0];
    assert_eq!(parse_doc_link(&saved.docs).unwrap(), link);
    assert_eq!(strip_doc_marker(&saved.docs), "## Users");
    let path = reloaded.workspace.file_map.values().next().unwrap();
    assert!(
        std::fs::read_to_string(path)
            .unwrap()
            .contains("<!-- x-code ")
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_apply_doc_edit_preserves_code_link() {
    let mut m = module_with_tree();
    let link = CodeLink::new(
        "spring-boot-third/demo/src/main/java/DemoController.java",
        Some(20),
        Some("list".to_string()),
        false,
    );
    m.current.docs = attach_doc_link("old doc", &link);
    m.start_doc_edit();
    assert_eq!(m.doc_editor.lines().join("\n"), "old doc");
    m.doc_editor = HttpModule::make_textarea("new doc\nline 2");
    m.input_mode = InputMode::EditingDoc;
    let (tx, _rx) = mpsc::unbounded_channel();
    m.apply_doc_edit(&tx);

    assert_eq!(m.input_mode, InputMode::Normal);
    assert_eq!(parse_doc_link(&m.current.docs), Some(link));
    assert_eq!(strip_doc_marker(&m.current.docs), "new doc\nline 2");
}

#[test]
fn test_jump_without_code_link_notifies_error() {
    let mut m = module_with_tree();
    m.current.docs.clear();
    let (tx, mut rx) = mpsc::unbounded_channel();
    m.jump_to_code(&tx);
    match rx.try_recv() {
        Ok(Action::Notify { is_error, .. }) => assert!(is_error),
        other => panic!("expected error notify, got {other:?}"),
    }
}

#[test]
fn test_api_command_usage_and_unknown_subcommand() {
    let mut m = module_with_tree();
    let (tx, mut rx) = mpsc::unbounded_channel();

    assert!(m.handle_api_command("api", &tx));
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert!(!is_error);
            assert!(message.contains(":api sync"));
        }
        other => panic!("expected usage notify, got {other:?}"),
    }

    assert!(m.handle_api_command("api sync --help", &tx));
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));

    assert!(m.handle_api_command("api nope", &tx));
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert!(is_error);
            assert!(message.contains("Unknown api command"));
        }
        other => panic!("expected unknown-subcommand notify, got {other:?}"),
    }

    assert!(!m.handle_api_command("apiary", &tx));
    assert!(!m.handle_api_command("send", &tx));
    assert!(!m.api_syncing);
}

#[tokio::test]
async fn test_api_sync_command_generates_and_loads_requests() {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let root =
        std::env::temp_dir().join(format!("xdeck_http_api_sync_{}_{}", std::process::id(), id));
    let _ = std::fs::remove_dir_all(&root);
    let repo = root.join("repo");
    std::fs::create_dir_all(repo.join("spring-boot-third/demo/src/main/java/com/demo")).unwrap();
    std::fs::write(repo.join("settings.gradle.kts"), "// repo marker\n").unwrap();
    std::fs::write(
        repo.join("spring-boot-third/demo/src/main/java/com/demo/DemoController.java"),
        "package com.demo;\n\nclass DemoController {\n    public String list() {\n        return \"\";\n    }\n}\n",
    )
    .unwrap();
    let spec = root.join("api-docs.json");
    std::fs::write(
        &spec,
        r##"{
          "openapi": "3.1.0",
          "servers": [{"url": "http://localhost:8080"}],
          "paths": {
            "/demo": {
              "get": {
                "operationId": "list",
                "tags": ["demo-controller"],
                "responses": {"200": {"description": "ok"}},
                "x-java-handler": "com.demo.DemoController#list"
              }
            }
          }
        }"##,
    )
    .unwrap();

    let mut m = HttpModule::new();
    m.workspace = HttpWorkspace::empty(repo.join("requests"));
    m.collections.clear();
    m.folders.clear();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let cmd = format!("api sync -f {} -r {}", spec.display(), repo.display());
    assert!(m.handle_api_command(&cmd, &tx));
    assert!(m.api_syncing);
    // Running again while the task is in flight is rejected.
    assert!(m.handle_api_command(&cmd, &tx));
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify { is_error: true, .. })
    ));

    let action = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            match rx.recv().await {
                Some(action @ Action::Http(HttpAction::ApiSyncFinished { .. })) => break action,
                Some(_) => continue,
                None => panic!("channel closed before api sync finished"),
            }
        }
    })
    .await
    .expect("api sync timed out");
    m.update(&action, &tx);

    assert!(!m.api_syncing);
    assert_eq!(m.workspace.root, repo.join("requests"));
    assert_eq!(m.collections.len(), 1);
    assert_eq!(m.collections[0].name, "list");
    assert_eq!(
        m.collections[0].folder.as_deref(),
        Some("spring-boot-third/demo/demo-controller")
    );
    assert!(parse_doc_link(&m.collections[0].docs).is_some());
    assert!(m.current.url.contains("{{baseUrl}}/demo"));

    let mut last_toast = None;
    while let Ok(Action::Notify { message, is_error }) = rx.try_recv() {
        last_toast = Some((message, is_error));
    }
    let (message, is_error) = last_toast.expect("sync completion notification");
    assert!(!is_error);
    assert!(message.contains("Synced 1 operations"));
    assert!(message.contains("1 linked"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_workspace_picker_command_and_keys() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = HttpModule::new();
    assert!(m.handle_command("workspaces", &tx));
    assert!(m.workspace_picker.active);

    m.workspace_picker.entries = vec![
        WorkspaceEntry {
            path: std::path::PathBuf::from("/tmp/alpha"),
            name: "Alpha".to_string(),
            uses: 2,
            configured: false,
            last_session: false,
            is_current: false,
        },
        WorkspaceEntry {
            path: std::path::PathBuf::from("/tmp/beta"),
            name: "Beta".to_string(),
            uses: 1,
            configured: true,
            last_session: false,
            is_current: false,
        },
    ];
    m.workspace_picker.recompute();
    assert_eq!(m.workspace_picker.filtered.len(), 2);
    assert_eq!(m.workspace_picker.selected_entry().unwrap().name, "Alpha");

    m.handle_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), &tx);
    assert_eq!(m.workspace_picker.selected_entry().unwrap().name, "Beta");
    m.handle_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE), &tx);
    assert_eq!(m.workspace_picker.filtered.len(), 1);
    assert_eq!(m.workspace_picker.selected_entry().unwrap().name, "Alpha");
    m.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &tx);
    assert!(!m.workspace_picker.active);
}

#[test]
fn test_scratch_workspace_detection() {
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
    assert!(m.is_scratch_workspace());

    let root = std::env::temp_dir().join(format!(
        "xdeck_http_scratch_test_{}_{}",
        std::process::id(),
        TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(OC_FILE_NAME), "info:\n  name: Real\n").unwrap();
    m.workspace = HttpWorkspace::load(root.clone()).unwrap().workspace;
    assert!(!m.is_scratch_workspace());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_startup_picker_only_on_real_fallback() {
    let root = std::env::temp_dir().join(format!(
        "xdeck_http_picker_startup_{}_{}",
        std::process::id(),
        TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).unwrap();
    // Explicitly configured empty work dir must never trigger the picker.
    assert!(!crate::modules::http::logic::should_offer_picker(
        Some(root.clone()),
        Some(&root)
    ));
    // cwd discovery wins when no work dir is configured.
    std::fs::write(root.join(OC_FILE_NAME), "info:\n  name: Real\n").unwrap();
    assert!(!crate::modules::http::logic::should_offer_picker(
        None,
        Some(&root)
    ));
    // Only a genuine fallback (no config, no discoverable collection) offers it.
    let fallback = std::env::temp_dir().join(format!(
        "xdeck_http_picker_fallback_{}_{}",
        std::process::id(),
        TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&fallback).unwrap();
    assert!(crate::modules::http::logic::should_offer_picker(
        None,
        Some(&fallback)
    ));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&fallback);
}

#[test]
fn test_external_editor_updates_body_from_temp_file() {
    let mut m = module_with_tree();
    m.current.name = "Login".to_string();
    m.current.body_type = BodyType::Json;
    m.current.body = "{\"user\":\"old\"}".to_string();
    m.body_editor = HttpModule::make_textarea(&m.current.body);
    let (tx, mut rx) = mpsc::unbounded_channel();

    m.edit_body_in_editor(&tx);
    let path = m.external_edit.as_ref().unwrap().edit.path().to_path_buf();
    assert!(path.ends_with("body.json"));
    match rx.try_recv() {
        Ok(Action::OpenCode {
            file,
            line,
            symbol,
            reload_git,
        }) => {
            assert_eq!(file, path.to_string_lossy());
            assert_eq!(line, None);
            assert_eq!(symbol, None);
            assert!(!reload_git);
        }
        other => panic!("expected OpenCode, got {other:?}"),
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\"user\":\"old\"}\n"
    );

    std::fs::write(&path, "{\"user\":\"new\"}\n").unwrap();
    m.poll_external_edit(&tx);
    assert_eq!(m.current.body, "{\"user\":\"new\"}");
    assert_eq!(m.body_editor.lines().join("\n"), "{\"user\":\"new\"}");
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));
}

#[test]
fn test_external_editor_updates_doc_and_preserves_code_link() {
    let mut m = module_with_tree();
    let link = CodeLink::new("src/Main.java", Some(7), Some("run".to_string()), true);
    m.current.docs = attach_doc_link("old doc", &link);
    m.doc_editor = HttpModule::make_textarea(&strip_doc_marker(&m.current.docs));
    let (tx, mut rx) = mpsc::unbounded_channel();

    m.edit_doc_in_editor(&tx);
    let path = m.external_edit.as_ref().unwrap().edit.path().to_path_buf();
    assert!(path.ends_with("doc.md"));
    assert!(matches!(rx.try_recv(), Ok(Action::OpenCode { .. })));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "old doc\n");

    std::fs::write(&path, "new doc\nsecond line\n").unwrap();
    m.poll_external_edit(&tx);
    assert_eq!(strip_doc_marker(&m.current.docs), "new doc\nsecond line");
    assert_eq!(parse_doc_link(&m.current.docs), Some(link));
    assert_eq!(m.doc_editor.lines().join("\n"), "new doc\nsecond line");
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));
}

#[test]
fn test_external_editor_request_yml_reloads_and_renames() {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let root =
        std::env::temp_dir().join(format!("xdeck_http_ext_yml_{}_{}", std::process::id(), id));
    let _ = std::fs::remove_dir_all(&root);
    let mut m = HttpModule::new();
    m.workspace = HttpWorkspace::empty(root.clone());
    m.collections.clear();
    m.folders.clear();
    m.current = HttpRequestSpec {
        name: "List Users".to_string(),
        folder: Some("users".to_string()),
        method: HttpMethod::Post,
        url: "https://example.com/old".to_string(),
        body: "{\"a\":1}".to_string(),
        body_type: BodyType::Json,
        ..Default::default()
    };
    let (tx, mut rx) = mpsc::unbounded_channel();

    m.open_request_yml_in_editor(&tx);
    let path = match rx.try_recv() {
        Ok(Action::OpenCode { file, .. }) => std::path::PathBuf::from(file),
        other => panic!("expected OpenCode, got {other:?}"),
    };
    assert!(path.is_file());
    assert_eq!(path.file_name().unwrap().to_str(), Some("List Users.yml"));
    assert_eq!(m.collections.len(), 1);
    assert_eq!(
        m.workspace
            .file_map
            .get(&(Some("users".to_string()), "List Users".to_string())),
        Some(&path)
    );

    let edited = "info:\n  name: Renamed Users\n  type: http\n\nhttp:\n  method: PUT\n  url: \"https://example.com/new\"\n";
    std::fs::write(&path, edited).unwrap();
    m.poll_external_edit(&tx);

    assert_eq!(m.current.name, "Renamed Users");
    assert_eq!(m.current.url, "https://example.com/new");
    assert_eq!(m.current.method, HttpMethod::Put);
    assert_eq!(m.current.folder.as_deref(), Some("users"));
    assert_eq!(m.collections.len(), 1);
    assert_eq!(m.collections[0].name, "Renamed Users");
    assert_eq!(
        m.workspace
            .file_map
            .get(&(Some("users".to_string()), "Renamed Users".to_string())),
        Some(&path)
    );
    assert!(
        !m.workspace
            .file_map
            .contains_key(&(Some("users".to_string()), "List Users".to_string()))
    );
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));

    // Invalid YAML is reported and does not clobber the in-memory request.
    std::fs::write(&path, "info:\n  name: [broken\n").unwrap();
    m.poll_external_edit(&tx);
    assert_eq!(m.current.name, "Renamed Users");
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify { is_error: true, .. })
    ));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn test_external_editor_views_response_in_temp_file() {
    let mut m = HttpModule::new();
    m.workspace = test_workspace();
    m.current.name = "List Users".to_string();
    m.response = Some(HttpResponseData {
        status: 200,
        status_text: "OK".to_string(),
        duration_ms: 5,
        size_bytes: 8,
        headers: vec![("Content-Type".to_string(), "application/json".to_string())],
        body: "{\"a\":1}".to_string(),
        pretty_json: Some("{\n  \"a\": 1\n}".to_string()),
        raw_bytes: b"{\"a\":1}".to_vec(),
    });
    let (tx, mut rx) = mpsc::unbounded_channel();

    m.view_response_in_editor(&tx);
    assert!(m.external_edit.is_none());
    let path = match rx.try_recv() {
        Ok(Action::OpenCode { file, .. }) => std::path::PathBuf::from(file),
        other => panic!("expected OpenCode, got {other:?}"),
    };
    assert!(path.ends_with("response.json"));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\n  \"a\": 1\n}\n"
    );

    m.response = None;
    m.view_response_in_editor(&tx);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify { is_error: true, .. })
    ));
}

#[test]
fn test_leader_keys_open_external_editor_targets() {
    use crate::modules::http::external_edit::ExternalEditKind;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let mut m = module_with_tree();
    m.current.body_type = BodyType::Json;
    m.current.body = "{}".to_string();
    m.current.docs = "doc".to_string();
    m.response = Some(HttpResponseData {
        status: 200,
        status_text: "OK".to_string(),
        duration_ms: 1,
        size_bytes: 2,
        headers: vec![("Content-Type".to_string(), "application/json".to_string())],
        body: "{}".to_string(),
        pretty_json: None,
        raw_bytes: b"{}".to_vec(),
    });
    let (tx, mut rx) = mpsc::unbounded_channel();

    let space = KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE);
    let ch = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);

    let cases = [
        ('E', ExternalEditKind::Body),
        ('D', ExternalEditKind::Doc),
        (
            'Y',
            ExternalEditKind::RequestYml {
                folder: Some("My API".to_string()),
            },
        ),
    ];
    for (key, expected) in cases {
        m.current = m.collections[0].clone();
        m.current.body_type = BodyType::Json;
        m.handle_key(space, &tx);
        m.handle_key(ch(key), &tx);
        let kind = m.external_edit.as_ref().map(|s| s.kind.clone());
        assert_eq!(kind, Some(expected));
        assert!(matches!(rx.try_recv(), Ok(Action::OpenCode { .. })));
    }

    m.handle_key(space, &tx);
    m.handle_key(ch('V'), &tx);
    assert!(matches!(rx.try_recv(), Ok(Action::OpenCode { .. })));
}

#[test]
fn test_y_copies_response_error_when_request_failed() {
    use crate::modules::utils::tools::{MSG_ERROR_COPIED, MSG_ERROR_COPY_FAILED_PREFIX};

    let mut m = module_with_tree();
    let (tx, mut rx) = mpsc::unbounded_channel();
    m.focus = HttpFocus::Response;
    m.response = None;
    m.response_error = Some("connection refused".to_string());
    m.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
    assert_eq!(m.response_error.as_deref(), Some("connection refused"));
    match rx.try_recv() {
        Ok(Action::Notify { message, .. }) => assert!(
            message == MSG_ERROR_COPIED || message.starts_with(MSG_ERROR_COPY_FAILED_PREFIX),
            "unexpected notification: {message}"
        ),
        other => panic!("expected copy notification, got {other:?}"),
    }
}
