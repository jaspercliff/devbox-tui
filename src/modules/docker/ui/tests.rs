use super::*;
use crate::modules::docker::client::{CONTAINER_STATE_RUNNING, ContainerItem};

const DEMO_CONTAINER_NAME: &str = "blog-web-1";
const DEMO_CONTAINER_ID: &str = "blog-web";
const DEMO_IMAGE: &str = "nginx:latest";
const DEMO_STATUS: &str = "Up 1 minute";
const DEMO_COMPOSE_PROJECT: &str = "blog";
const DEMO_COMPOSE_SERVICE: &str = "web";
const HEADER_NAME: &str = "Name";
const HEADER_IMAGE: &str = "Image";
const HEADER_STATE: &str = "State";
const HEADER_PORTS: &str = "Ports";

fn demo_container_module(grouped: bool) -> crate::modules::docker::DockerModule {
    use tokio::sync::mpsc;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut module = crate::modules::docker::DockerModule::new(&tx);
    module.group_by_compose = grouped;
    module.containers.push(ContainerItem {
        id: DEMO_CONTAINER_ID.to_string(),
        short_id: DEMO_CONTAINER_ID.to_string(),
        name: DEMO_CONTAINER_NAME.to_string(),
        image: DEMO_IMAGE.to_string(),
        state: CONTAINER_STATE_RUNNING.to_string(),
        status: DEMO_STATUS.to_string(),
        ports: String::new(),
        compose_project: Some(DEMO_COMPOSE_PROJECT.to_string()),
        compose_service: Some(DEMO_COMPOSE_SERVICE.to_string()),
        compose_working_dir: None,
        compose_config_files: None,
    });
    module
}

fn buffer_lines(terminal: &ratatui::Terminal<ratatui::backend::TestBackend>) -> Vec<String> {
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    buffer
        .content()
        .chunks(width)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}

#[tokio::test]
async fn test_render_grouped_containers_keeps_state_next_to_name() {
    let mut module = demo_container_module(true);
    let backend = ratatui::backend::TestBackend::new(160, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_docker(&mut module, frame, frame.area()))
        .unwrap();
    let lines = buffer_lines(&terminal);

    let row = lines
        .iter()
        .find(|line| line.contains(DEMO_CONTAINER_NAME) && line.contains(TREE_STATE_FULL))
        .expect("container row with state marker");
    assert!(
        row.contains(&format!(
            "{TREE_CHILD_PREFIX}{TREE_STATE_FULL} {CONTAINER_STATE_RUNNING} {DEMO_CONTAINER_NAME}"
        )),
        "state must sit immediately before the name: {row:?}"
    );
    let header = lines
        .iter()
        .find(|line| line.contains(HEADER_IMAGE) && line.contains(HEADER_PORTS))
        .expect("table header");
    assert!(header.contains(HEADER_NAME), "name column header");
    assert!(
        !header.contains(HEADER_STATE),
        "the detached State column is gone: {header:?}"
    );
}

#[tokio::test]
async fn test_render_flat_containers_keeps_state_next_to_name() {
    let mut module = demo_container_module(false);
    let backend = ratatui::backend::TestBackend::new(160, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_docker(&mut module, frame, frame.area()))
        .unwrap();
    let lines = buffer_lines(&terminal);

    let row = lines
        .iter()
        .find(|line| line.contains(DEMO_CONTAINER_NAME) && line.contains(TREE_STATE_FULL))
        .expect("container row with state marker");
    assert!(
        row.trim_start_matches('│').starts_with(&format!(
            "{TREE_STATE_FULL} {CONTAINER_STATE_RUNNING} {DEMO_CONTAINER_NAME}"
        )),
        "state must sit immediately before the name: {row:?}"
    );
}

#[test]
fn test_highlight_log_line_splits_matches() {
    let spans = highlight_log_line("GET /api GET", "get", false);
    let texts: Vec<String> = spans.iter().map(|s| s.content.to_string()).collect();
    assert_eq!(texts, vec!["GET", " /api ", "GET"]);
    assert!(spans[0].style.bg.is_some());

    let current = highlight_log_line("GET /api GET", "get", true);
    assert_eq!(current[0].style.bg, Some(theme::yellow()));

    let plain = highlight_log_line("no match", "zzz", false);
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].content, "no match");
}

#[test]
fn test_truncate_chars() {
    assert_eq!(truncate_chars("hello", 10), "hello");
    assert_eq!(truncate_chars("hello world", 6), "hello…");
}

#[tokio::test]
async fn test_render_compose_tree_shows_project_directory() {
    use tokio::sync::mpsc;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut module = crate::modules::docker::DockerModule::new(&tx);
    module.group_by_compose = true;
    module.containers.push(ContainerItem {
        id: "blog-web".to_string(),
        short_id: "blog-web".to_string(),
        name: "blog-web-1".to_string(),
        image: "nginx:latest".to_string(),
        state: "running".to_string(),
        status: "Up 1 minute".to_string(),
        ports: String::new(),
        compose_project: Some("blog".to_string()),
        compose_service: Some("web".to_string()),
        compose_working_dir: None,
        compose_config_files: None,
    });

    let backend = ratatui::backend::TestBackend::new(120, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_docker(&mut module, frame, frame.area()))
        .unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.contains("blog"));
    assert!(text.contains(TREE_GROUP_EXPANDED));
    assert!(text.contains(TREE_GROUP_TITLE));
}

#[test]
fn test_file_browser_copy_targets_dedup_and_fallback() {
    let mut browser = crate::modules::docker::FileBrowserState {
        container_id: "c1".to_string(),
        container_name: "web".to_string(),
        current_dir: "/etc".to_string(),
        entries: vec![],
        selected: 0,
        marked: std::collections::HashSet::new(),
        status: None,
        loading: false,
        dest_dir: std::path::PathBuf::from("/tmp"),
        request_id: 1,
    };
    assert!(browser.copy_targets().is_empty());

    browser
        .entries
        .push(crate::modules::docker::client::ContainerFileEntry {
            name: "hosts".to_string(),
            path: "/etc/hosts".to_string(),
            is_dir: false,
            is_symlink: false,
            link_target: None,
            size: Some(10),
        });
    assert_eq!(browser.copy_targets(), vec!["/etc/hosts"]);

    browser.marked.insert("/etc".to_string());
    browser.marked.insert("/etc/hosts".to_string());
    browser.marked.insert("/var/log".to_string());
    assert_eq!(
        browser.copy_targets(),
        vec!["/etc".to_string(), "/var/log".to_string()]
    );
}

const DEMO_COMPOSE_CONFIG: &str = "/tmp/xdeck-demo/docker-compose.yml";

fn demo_compose_module() -> crate::modules::docker::DockerModule {
    use tokio::sync::mpsc;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut module = crate::modules::docker::DockerModule::new(&tx);
    module.sub_tab = crate::modules::docker::DockerSubTab::Compose;
    module.containers.push(ContainerItem {
        id: "blog-web".to_string(),
        short_id: "blog-web".to_string(),
        name: "blog-web-1".to_string(),
        image: "nginx:latest".to_string(),
        state: "running".to_string(),
        status: "Up 1 minute".to_string(),
        ports: String::new(),
        compose_project: Some(DEMO_COMPOSE_PROJECT.to_string()),
        compose_service: Some(DEMO_COMPOSE_SERVICE.to_string()),
        compose_working_dir: None,
        compose_config_files: Some(DEMO_COMPOSE_CONFIG.to_string()),
    });
    module.compose_table_state.select(Some(0));
    module
}

#[tokio::test]
async fn test_compose_config_path_is_clickable() {
    use crate::click::{self, Click};
    use crate::modules::docker::click_kind::COMPOSE_CONFIG;

    let mut module = demo_compose_module();
    click::clear();
    let backend = ratatui::backend::TestBackend::new(160, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render_docker(&mut module, frame, frame.area()))
        .unwrap();
    let lines = buffer_lines(&terminal);

    let (row, line) = lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.contains(DEMO_COMPOSE_CONFIG))
        .expect("config path rendered in compose detail");
    let byte_idx = line.find(DEMO_COMPOSE_CONFIG).expect("path column");
    let col = line[..byte_idx].chars().count() as u16;
    assert_eq!(
        click::hit(col, row as u16),
        Some(Click::Module(COMPOSE_CONFIG, 0, 0)),
        "clicking the config path must hit its own region: {line:?}"
    );
    click::clear();
}

#[tokio::test]
async fn test_open_compose_config_sends_editor_action() {
    let mut module = demo_compose_module();
    let path =
        std::env::temp_dir().join(format!("xdeck-compose-config-{}.yml", std::process::id()));
    std::fs::write(&path, "services: {}\n").unwrap();
    let path_str = path.to_string_lossy().into_owned();
    let mut container = module.containers[0].clone();
    container.compose_config_files = Some(path_str.clone());
    module.containers[0] = container;

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    module.handle_key(
        crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('e'),
            crossterm::event::KeyModifiers::NONE,
        ),
        &tx,
    );
    let mut opened = None;
    while let Ok(action) = rx.try_recv() {
        if let crate::action::Action::OpenCode { file, .. } = action {
            opened = Some(file);
        }
    }
    assert_eq!(opened.as_deref(), Some(path_str.as_str()));

    let _ = std::fs::remove_file(&path);
    module.containers[0].compose_config_files = Some(DEMO_COMPOSE_CONFIG.to_string());
    module.open_compose_config(0, &tx);
    let missing = rx.try_recv().expect("missing file notification");
    assert!(matches!(
        missing,
        crate::action::Action::Notify { ref message, is_error: true }
            if message.contains(DEMO_COMPOSE_CONFIG)
    ));
}
