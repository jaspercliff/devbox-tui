use tokio::sync::mpsc;

use crate::modules::Module;
use crate::modules::docker::{DockerModule, click_kind as docker_click};
use crate::modules::git::{GitFocus, GitInputMode, GitModule, GitSubTab, click_kind as git_click};
use crate::modules::http::{
    HttpFocus, HttpModule, InputMode, RequestTab, click_kind as http_click,
};
use crate::modules::utils::{UtilsFocus, UtilsModule, UtilsSubTab, click_kind as utils_click};

#[tokio::test]
async fn git_sub_tab_click_switches_tab_and_focus() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitModule::new(&tx);
    m.focus = GitFocus::Detail;
    m.handle_click(git_click::SUB_TAB, 2, 0, false, &tx);
    assert_eq!(m.sub_tab, GitSubTab::Log);
    assert_eq!(m.focus, GitFocus::List);
}

#[tokio::test]
async fn git_pane_click_moves_focus() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitModule::new(&tx);
    m.focus = GitFocus::List;
    m.handle_click(git_click::PANE, 1, 0, false, &tx);
    assert_eq!(m.focus, GitFocus::Detail);
    m.handle_click(git_click::PANE, 0, 0, false, &tx);
    assert_eq!(m.focus, GitFocus::List);
}

#[tokio::test]
async fn git_confirm_modal_click_cancels_via_key() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitModule::new(&tx);
    m.input_mode = GitInputMode::ConfirmDiscard {
        path: "a.rs".to_string(),
        untracked: false,
    };
    m.handle_click(git_click::CONFIRM, 0, 0, false, &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}

#[tokio::test]
async fn git_input_modal_click_submits_and_cancels() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = GitModule::new(&tx);
    m.input_mode = GitInputMode::NewBranchPrompt {
        buffer: "feat".to_string(),
    };
    m.handle_click(git_click::INPUT, 0, 0, false, &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);

    m.input_mode = GitInputMode::StashPrompt {
        buffer: "wip".to_string(),
    };
    m.handle_click(git_click::INPUT, 1, 0, false, &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}

#[tokio::test]
async fn http_side_tab_and_pane_clicks() {
    let mut m = HttpModule::new();
    let (tx, _rx) = mpsc::unbounded_channel();
    m.handle_click(http_click::SIDEBAR_TAB, 1, 0, false, &tx);
    assert_eq!(m.focus, HttpFocus::Sidebar);
    m.handle_click(http_click::PANE, 3, 0, false, &tx);
    assert_eq!(m.focus, HttpFocus::Response);
    m.handle_click(http_click::REQUEST_TAB, 2, 0, false, &tx);
    assert_eq!(m.focus, HttpFocus::Request);
    assert_eq!(m.request_tab, RequestTab::Body);
}

#[tokio::test]
async fn http_url_double_click_enters_edit_mode() {
    let mut m = HttpModule::new();
    let (tx, _rx) = mpsc::unbounded_channel();
    assert_eq!(m.input_mode, InputMode::Normal);
    m.handle_click(http_click::URL_EDIT, 0, 0, false, &tx);
    assert_eq!(m.input_mode, InputMode::Normal);
    m.handle_click(http_click::URL_EDIT, 0, 0, true, &tx);
    assert_eq!(m.input_mode, InputMode::EditingUrl);
}

#[test]
fn utils_sub_tab_and_pane_clicks() {
    let mut m = UtilsModule::new();
    let (tx, _rx) = mpsc::unbounded_channel();
    m.handle_click(utils_click::SUB_TAB, 2, 0, false, &tx);
    assert_eq!(m.sub_tab, UtilsSubTab::Diff);
    m.handle_click(utils_click::PANE, 2, 0, false, &tx);
    assert_eq!(m.focus, UtilsFocus::DiffOutput);
    m.handle_click(utils_click::PANE, 0, 0, false, &tx);
    assert_eq!(m.focus, UtilsFocus::InputA);
    m.handle_click(utils_click::PANE_EDIT, 0, 0, true, &tx);
    assert!(m.insert_mode);
}

#[tokio::test]
async fn docker_pane_and_sub_tab_clicks() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = DockerModule::new(&tx);
    m.handle_click(docker_click::SUB_TAB, 1, 0, false, &tx);
    assert!(matches!(
        m.sub_tab,
        crate::modules::docker::DockerSubTab::Images
    ));
}

fn docker_tree_container(
    project: &str,
    service: &str,
) -> crate::modules::docker::client::ContainerItem {
    crate::modules::docker::client::ContainerItem {
        id: format!("{project}-{service}"),
        short_id: format!("{project}-{service}"),
        name: format!("{project}-{service}-1"),
        image: "nginx:latest".to_string(),
        state: "running".to_string(),
        status: "Up 1 minute".to_string(),
        ports: String::new(),
        compose_project: Some(project.to_string()),
        compose_service: Some(service.to_string()),
        compose_working_dir: None,
        compose_config_files: None,
    }
}

fn docker_tree_module(tx: &mpsc::UnboundedSender<crate::action::Action>) -> DockerModule {
    let mut m = DockerModule::new(tx);
    m.sub_tab = crate::modules::docker::DockerSubTab::Containers;
    m.focus = crate::modules::docker::FocusPane::List;
    m.group_by_compose = true;
    m.containers = vec![
        docker_tree_container("blog", "web"),
        docker_tree_container("blog", "server"),
        docker_tree_container("api", "api"),
    ];
    m.container_table_state.select(Some(0));
    m
}

#[tokio::test]
async fn docker_compose_tree_groups_containers_under_directories() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let m = docker_tree_module(&tx);
    let rows = m.container_tree_rows();
    assert_eq!(rows.len(), 5);
    assert!(
        matches!(&rows[0], crate::modules::docker::ContainerTreeRow::Group { name, running: 1, total: 1, .. } if name == "api")
    );
    assert!(matches!(
        rows[1],
        crate::modules::docker::ContainerTreeRow::Container(0)
    ));
    assert!(
        matches!(&rows[2], crate::modules::docker::ContainerTreeRow::Group { name, running: 2, total: 2, .. } if name == "blog")
    );
    assert!(matches!(
        rows[3],
        crate::modules::docker::ContainerTreeRow::Container(1)
    ));
    assert!(matches!(
        rows[4],
        crate::modules::docker::ContainerTreeRow::Container(2)
    ));
    assert_eq!(m.session_container_id(), None);
}

#[tokio::test]
async fn docker_compose_tree_click_collapses_and_expands_directory() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = docker_tree_module(&tx);
    // First visible row is the "api" directory.
    m.handle_click(docker_click::ROW, 0, 0, false, &tx);
    assert_eq!(m.collapsed_projects_snapshot(), vec!["api".to_string()]);
    assert_eq!(m.container_tree_rows().len(), 4);
    m.handle_click(docker_click::ROW, 0, 0, false, &tx);
    assert!(m.collapsed_projects_snapshot().is_empty());
    assert_eq!(m.container_tree_rows().len(), 5);
}

#[tokio::test]
async fn docker_restore_session_ignores_stale_connection_name() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = DockerModule::new(&tx);
    let before = m.active_connection.clone();
    m.restore_session(None, None, false, Some("stale-podman-context"));
    assert_eq!(m.active_connection, before);
}

#[tokio::test]
async fn docker_ping_failure_falls_back_to_usable_backend() {
    use std::time::Duration;

    use crate::action::{Action, DockerAction};
    use crate::modules::docker::client::{
        BackendKind, ConnectionSource, ConnectionSpec, SCHEME_UNIX,
    };

    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut m = DockerModule::new(&tx);
    while rx.try_recv().is_ok() {}
    let dead = ConnectionSpec {
        name: "dead-socket".to_string(),
        kind: BackendKind::Docker,
        host: Some(format!("{SCHEME_UNIX}/definitely/missing/docker.sock")),
        context: None,
        tls: None,
        source: ConnectionSource::Default,
    };
    m.connections = vec![dead, ConnectionSpec::default()];
    m.active_connection = "dead-socket".to_string();
    m.update(&Action::Docker(DockerAction::Connected(false)), &tx);

    let mut saw_notify = false;
    let mut saw_switch = false;
    for _ in 0..20 {
        match tokio::time::timeout(Duration::from_millis(50), rx.recv()).await {
            Ok(Some(Action::Notify { message, .. })) if message.contains("switching to") => {
                saw_notify = true;
            }
            Ok(Some(Action::Docker(DockerAction::ConnectionChanged { name, .. })))
                if name == "default" =>
            {
                saw_switch = true;
            }
            _ => {}
        }
        if saw_notify && saw_switch {
            break;
        }
    }
    assert!(saw_notify, "no fallback notification");
    assert!(saw_switch, "no switch to the usable backend");
}

#[tokio::test]
async fn docker_compose_tree_selection_survives_refresh() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = docker_tree_module(&tx);
    m.handle_click(docker_click::ROW, 3, 0, false, &tx);
    assert_eq!(m.session_container_id().as_deref(), Some("blog-server"));
    // Simulate an automatic polling refresh with the same data.
    let snapshot = m.containers.clone();
    m.update(
        &crate::action::Action::Docker(crate::action::DockerAction::ContainersLoaded(Ok(snapshot))),
        &tx,
    );
    assert_eq!(m.session_container_id().as_deref(), Some("blog-server"));
}
