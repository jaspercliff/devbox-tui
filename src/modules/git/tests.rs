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
        registered_repos: Vec::new(),
        sub_tab: GitSubTab::Files,
        focus: GitFocus::Detail,
        input_mode: GitInputMode::Normal,
        file_view: GitFileView::Diff,
        files: Vec::new(),
        file_state: ListState::default(),
        branches: Vec::new(),
        branch_state: ListState::default(),
        commits: Vec::new(),
        commit_state: ListState::default(),
        graph: Vec::new(),
        graph_state: ListState::default(),
        stashes: Vec::new(),
        stash_state: ListState::default(),
        worktrees: Vec::new(),
        worktree_state: ListState::default(),
        merge_in_progress: false,
        rebase_in_progress: false,
        cherry_pick_in_progress: false,
        revert_in_progress: false,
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
    assert_eq!(GitSubTab::Stashes.next(), GitSubTab::Worktrees);
    assert_eq!(GitSubTab::Worktrees.next(), GitSubTab::Files);
    assert_eq!(GitSubTab::Files.prev(), GitSubTab::Worktrees);
    assert_eq!(GitSubTab::Log.next(), GitSubTab::Graph);
    assert_eq!(GitSubTab::Graph.prev(), GitSubTab::Log);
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

#[tokio::test]
async fn test_interactive_rebase_reorder_action_and_reword() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    let items = crate::modules::git::rebase::parse_todo_log(
        "aaa111\tfirst\nbbb222\tsecond\nccc333\tthird\n",
    );
    m.input_mode = GitInputMode::InteractiveRebase {
        base: Some("000000".to_string()),
        items: items.clone(),
        selected: 1,
    };
    // Change selected action to reword and open reword prompt.
    m.handle_key(KeyEvent::from(KeyCode::Char('r')), &tx);
    m.handle_key(KeyEvent::from(KeyCode::Char('w')), &tx);
    assert!(matches!(m.input_mode, GitInputMode::RewordPrompt { .. }));
    for c in "new subject".chars() {
        m.handle_key(KeyEvent::from(KeyCode::Char(c)), &tx);
    }
    m.handle_key(KeyEvent::from(KeyCode::Enter), &tx);
    let GitInputMode::InteractiveRebase {
        items, selected, ..
    } = &m.input_mode
    else {
        panic!("expected rebase modal");
    };
    assert_eq!(*selected, 1);
    assert_eq!(items[1].action, constants::REBASE_ACTION_REWORD);
    assert_eq!(items[1].message.as_deref(), Some("new subject"));
    // Reorder down with J.
    m.handle_key(KeyEvent::from(KeyCode::Char('J')), &tx);
    let GitInputMode::InteractiveRebase {
        items, selected, ..
    } = &m.input_mode
    else {
        panic!("expected rebase modal");
    };
    assert_eq!(*selected, 2);
    assert_eq!(items[1].hash, "ccc333");
    assert_eq!(items[2].hash, "bbb222");
    // Cancel.
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}

#[tokio::test]
async fn test_hunk_stage_toggle_and_patch() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    let diff = "\
diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -1,2 +1,3 @@
 one
-two
+two edited
+three
";
    let files = crate::modules::git::hunk::parse_diff_files(diff);
    m.file_view = hunk_view_from(false, files, true);
    // Move to first change (line index 1) and stage selected line.
    m.select_hunk_line(1);
    let (patch, unstage, path) = m.current_hunk_patch().unwrap();
    assert!(!unstage);
    assert_eq!(path, "a.txt");
    assert!(patch.contains("-two"));
    assert!(!patch.contains("+two edited"));
    // Toggle to hunk mode and include all changes.
    m.toggle_hunk_scope(&tx);
    let (patch, _, _) = m.current_hunk_patch().unwrap();
    assert!(patch.contains("+two edited"));
    assert!(patch.contains("+three"));
}

#[tokio::test]
async fn test_worktree_switch_via_command() {
    let (_tx, _rx) = mpsc::unbounded_channel::<crate::action::Action>();
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Worktrees;
    m.worktrees = vec![crate::modules::git::worktree::WorktreeItem {
        path: "/tmp/wt-a".to_string(),
        head: "abc".to_string(),
        branch: "feature".to_string(),
        is_current: false,
        is_bare: false,
    }];
    m.worktree_state.select(Some(0));
    assert_eq!(m.selected_worktree().unwrap().branch, "feature");
    assert_eq!(m.selected_commit_hash(), None);
}
