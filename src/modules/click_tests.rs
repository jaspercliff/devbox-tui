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
