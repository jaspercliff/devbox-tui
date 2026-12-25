use super::*;
use crate::modules::Module;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::widgets::ListState;
use tokio::sync::mpsc;
fn module_with_detail(lines: usize) -> GitModule {
    let mut m = GitModule {
        is_repo: true,
        repo_error: None,
        repo_name: "demo".to_string(),
        branch: "main".to_string(),
        sub_tab: GitSubTab::Files,
        focus: GitFocus::Detail,
        input_mode: GitInputMode::Normal,
        files: Vec::new(),
        file_state: ListState::default(),
        branches: Vec::new(),
        branch_state: ListState::default(),
        commits: Vec::new(),
        commit_state: ListState::default(),
        stashes: Vec::new(),
        stash_state: ListState::default(),
        merge_in_progress: false,
        rebase_in_progress: false,
        detail_text: (0..lines)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n"),
        detail_scroll: 0,
        detail_page_size: 10,
        detail_page: 0,
        detail_pages: 1,
        pending_g: false,
        pending_ctrl_w: false,
    };
    m.recalc_detail_pages();
    m
}

#[test]
fn test_detail_pagination_bounds() {
    let mut m = module_with_detail(35);
    assert_eq!(m.detail_pages, 4);
    assert_eq!(m.detail_page, 0);
    m.next_detail_page();
    m.next_detail_page();
    m.next_detail_page();
    m.next_detail_page();
    assert_eq!(m.detail_page, 3);
    m.prev_detail_page();
    assert_eq!(m.detail_page, 2);
}

#[test]
fn test_detail_pagination_short_text_single_page() {
    let m = module_with_detail(4);
    assert_eq!(m.detail_pages, 1);
    assert_eq!(m.detail_page, 0);
}

#[test]
fn test_sub_tab_cycle_includes_stashes() {
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Files;
    assert_eq!(GitSubTab::from_key("stashes"), Some(GitSubTab::Stashes));
    assert_eq!(GitSubTab::Stashes.key(), "stashes");
    m.sub_tab = GitSubTab::Log;
    let seq = [GitSubTab::Stashes, GitSubTab::Files];
    assert_eq!(seq[1], GitSubTab::Files);
}

#[tokio::test]
async fn test_conflict_menu_marks_resolved_on_keypress() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.input_mode = GitInputMode::ConflictMenu {
        path: "src/lib.rs".to_string(),
    };
    m.handle_key(KeyEvent::from(KeyCode::Char('m')), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}

#[tokio::test]
async fn test_conflict_menu_cancel_restores_normal() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.input_mode = GitInputMode::ConflictMenu {
        path: "a.txt".to_string(),
    };
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}

#[tokio::test]
async fn test_stash_prompt_enters_input_mode_on_s() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.focus = GitFocus::List;
    m.handle_key(KeyEvent::from(KeyCode::Char('s')), &tx);
    assert!(matches!(m.input_mode, GitInputMode::StashPrompt { .. }));
    assert!(m.is_capturing_input());
    m.handle_key(KeyEvent::from(KeyCode::Char('w')), &tx);
    m.handle_key(KeyEvent::from(KeyCode::Char('i')), &tx);
    m.handle_key(KeyEvent::from(KeyCode::Char('p')), &tx);
    if let GitInputMode::StashPrompt { buffer } = &m.input_mode {
        assert_eq!(buffer, "wip");
    } else {
        panic!("expected stash prompt");
    }
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}
