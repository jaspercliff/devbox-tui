use super::*;
use crate::modules::Module;
use crate::modules::git::constants::*;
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
        extra_sub_tab: GitSubTab::Log,
        log_mode: GitLogMode::List,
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
        commit_files: Vec::new(),
        commit_file_state: ListState::default(),
        commit_detail_hash: None,
        commit_meta: None,
        commit_loading: false,
        commit_files_area: ratatui::layout::Rect::ZERO,
        commit_message: String::new(),
        commit_box_area: ratatui::layout::Rect::ZERO,
        pending_commit_clear: false,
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
        detail_horizontal_scroll: 0,
        detail_area: ratatui::layout::Rect::new(0, 0, 120, 40),
        detail_viewport_rows: 20,
        detail_code_width: 60,
        detail_max_line_width: 200,
        detail_page_size: 10,
        detail_page: 0,
        detail_pages: 1,
        compare_rows: Vec::new(),
        conflict_sides: None,
        compare_render_cache: crate::modules::git::CompareRenderCache::default(),
        file_group_dirs: false,
        collapsed_dirs: Vec::new(),
        file_rows: Vec::new(),
        pending_g: false,
        pending_d: false,
        pending_ctrl_w: false,
        ai_pending: false,
        ai_request_seq: 0,
        ahead: 0,
        behind: 0,
        last_fetch: None,
        branch_rows: Vec::new(),
        branch_filter: String::new(),
        log_scope: crate::modules::git::client::LogScope::All,
        log_filter: String::new(),
        log_limit: LOG_LIMIT_DEFAULT,
        log_loading: false,
        log_request_seq: 0,
        amend: false,
        commit_history: Vec::new(),
        commit_history_idx: None,
        commit_template: None,
        ignore_ws: false,
        expanded_context: false,
        inline_blame: false,
        inline_blame_lines: Vec::new(),
        inline_blame_path: String::new(),
        stash_files: Vec::new(),
        stash_file_state: ListState::default(),
        stash_files_index: None,
        stash_include_untracked: false,
        conflict_hunk: 0,
        repo_statuses: Vec::new(),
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
    assert_eq!(GitSubTab::Log.next(), GitSubTab::Stashes);
    assert_eq!(GitSubTab::Stashes.prev(), GitSubTab::Log);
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
    m.handle_key(KeyEvent::from(KeyCode::Char('S')), &tx);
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

#[tokio::test]
async fn test_lazygit_keys_commit_pull_push_and_paging() {
    let (tx, _rx) = mpsc::unbounded_channel::<crate::action::Action>();
    let mut m = module_with_detail(35);
    m.detail_page = 2;

    // c opens the lazygit-style commit prompt; Esc closes it without leaving
    // the list.
    m.focus = GitFocus::List;
    m.handle_key(KeyEvent::from(KeyCode::Char('c')), &tx);
    assert!(matches!(m.input_mode, GitInputMode::CommitPrompt { .. }));
    assert_eq!(m.focus, GitFocus::List);
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
    m.focus = GitFocus::Detail;

    // p / P are pull / push in every focus: they must never page the detail
    // pane backwards.
    m.handle_key(KeyEvent::from(KeyCode::Char('p')), &tx);
    assert_eq!(m.detail_page, 2);
    m.handle_key(KeyEvent::from(KeyCode::Char('P')), &tx);
    assert_eq!(m.detail_page, 2);

    // Page navigation moved to n / N (and PageDown / PageUp).
    m.handle_key(KeyEvent::from(KeyCode::Char('n')), &tx);
    assert_eq!(m.detail_page, 3);
    m.handle_key(KeyEvent::from(KeyCode::Char('N')), &tx);
    assert_eq!(m.detail_page, 2);
    m.handle_key(KeyEvent::from(KeyCode::PageDown), &tx);
    assert_eq!(m.detail_page, 3);
    m.handle_key(KeyEvent::from(KeyCode::PageUp), &tx);
    assert_eq!(m.detail_page, 2);
}

#[tokio::test]
async fn test_inline_commit_box_typing_ai_draft_and_esc() {
    use crate::action::{Action, GitAction};
    use crossterm::event::KeyModifiers;

    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Files;
    m.focus = GitFocus::List;

    // Focus the inline commit box directly (the `c` shortcut now opens the
    // commit prompt modal).
    m.focus = GitFocus::Message;

    for ch in ['f', 'i', 'x'] {
        m.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE), &tx);
    }
    m.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &tx);
    m.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE), &tx);
    assert_eq!(m.commit_message, "fix\nb");
    m.handle_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE), &tx);
    assert_eq!(m.commit_message, "fix\n");

    // Ctrl+S on an empty (whitespace only) draft reports an error and does
    // not launch a commit.
    m.commit_message.clear();
    m.handle_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE), &tx);
    m.handle_key(
        KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
        &tx,
    );
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, MSG_COMMIT_MESSAGE_EMPTY);
            assert!(is_error);
        }
        other => panic!("expected empty-message notification, got {other:?}"),
    }

    // AI draft fills the inline box while it keeps editing.
    m.ai_pending = true;
    m.ai_request_seq = 1;
    m.update(
        &Action::Git(GitAction::CommitMessageGenerated {
            seq: 1,
            result: Ok("feat: ai draft".to_string()),
        }),
        &tx,
    );
    assert_eq!(m.commit_message, "feat: ai draft");

    // Esc leaves the editor back to the list.
    m.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &tx);
    assert_eq!(m.focus, GitFocus::List);
}

#[tokio::test]
async fn test_files_commit_prompt_modal_uses_draft_and_rejects_empty() {
    use crate::action::Action;
    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Files;
    m.focus = GitFocus::List;
    m.commit_message = "draft subject".to_string();

    m.handle_key(KeyEvent::from(KeyCode::Char('c')), &tx);
    match &m.input_mode {
        GitInputMode::CommitPrompt { buffer } => assert_eq!(buffer, "draft subject"),
        other => panic!("expected commit prompt, got {other:?}"),
    }

    // Empty input confirms with an error toast instead of launching git.
    m.commit_message.clear();
    m.input_mode = GitInputMode::CommitPrompt {
        buffer: "   ".to_string(),
    };
    m.handle_key(KeyEvent::from(KeyCode::Enter), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, MSG_COMMIT_MESSAGE_EMPTY);
            assert!(is_error);
        }
        other => panic!("expected empty-message notification, got {other:?}"),
    }
}

const TREE_FILE_A: &str = "src/main.rs";
const TREE_FILE_B: &str = "src/lib/a.rs";
const TREE_FILE_C: &str = "README.md";
const CONFLICT_PATH: &str = "a.txt";
const STALE_PATH: &str = "other.txt";
const COMPARE_TEXT: &str = "@@ -1 +1 @@\n-old\n+new\n";
const TEST_COMMIT_HASH: &str = "abc1234";
const TEST_COMMIT_AUTHOR: &str = "jasper";
const TEST_COMMIT_DATE: &str = "today";
const TEST_COMMIT_SUBJECT: &str = "initial commit";

fn module_with_tree() -> GitModule {
    use crate::modules::git::client::GitStatusItem;
    let mut m = module_with_detail(1);
    m.files = vec![
        GitStatusItem {
            path: TREE_FILE_A.to_string(),
            index_status: ' ',
            worktree_status: 'M',
        },
        GitStatusItem {
            path: TREE_FILE_B.to_string(),
            index_status: 'M',
            worktree_status: ' ',
        },
        GitStatusItem {
            path: TREE_FILE_C.to_string(),
            index_status: '?',
            worktree_status: '?',
        },
    ];
    m.rebuild_file_rows();
    m.file_state.select(Some(0));
    m
}

#[tokio::test]
async fn test_directory_grouping_toggle_and_collapse() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_tree();
    // Every changed file lives in a single lazygit-style list (no Staged /
    // Unstaged sections).
    assert_eq!(m.current_list_len(), 3);
    m.handle_key(KeyEvent::from(KeyCode::Char('T')), &tx);
    assert!(m.file_group_dirs);
    // Directory rows + files in one grouped tree.
    assert_eq!(m.current_list_len(), 5);
    assert!(m.selected_file_index().is_some());

    m.file_state.select(Some(0));
    m.handle_key(KeyEvent::from(KeyCode::Enter), &tx);
    assert_eq!(m.collapsed_dirs, vec!["src/".to_string()]);
    assert_eq!(m.current_list_len(), 2);

    m.handle_key(KeyEvent::from(KeyCode::Char('T')), &tx);
    assert!(!m.file_group_dirs);
    assert_eq!(m.current_list_len(), 3);
}

#[tokio::test]
async fn test_conflict_sides_loaded_only_for_selected_file() {
    use crate::action::{Action, GitAction};
    use crate::modules::git::compare::ConflictSides;
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.files = vec![crate::modules::git::client::GitStatusItem {
        path: CONFLICT_PATH.to_string(),
        index_status: 'U',
        worktree_status: 'U',
    }];
    m.rebuild_file_rows();
    m.file_state.select(Some(0));
    let sides = ConflictSides {
        path: CONFLICT_PATH.to_string(),
        ours: vec!["ours".to_string()],
        result: vec!["a".to_string(), "b".to_string(), "c".to_string()],
        theirs: vec!["theirs".to_string()],
    };
    m.update(
        &Action::Git(GitAction::ConflictSidesLoaded {
            path: CONFLICT_PATH.to_string(),
            result: Ok(sides.clone()),
        }),
        &tx,
    );
    assert_eq!(m.conflict_sides, Some(sides.clone()));
    assert_eq!(m.visible_line_count(), 3);

    m.update(
        &Action::Git(GitAction::ConflictSidesLoaded {
            path: STALE_PATH.to_string(),
            result: Err("stale".to_string()),
        }),
        &tx,
    );
    assert_eq!(m.conflict_sides, Some(sides));
}

#[test]
fn test_set_detail_text_builds_compare_rows() {
    let mut m = module_with_detail(1);
    m.set_detail_text(COMPARE_TEXT.to_string());
    assert_eq!(m.compare_rows.len(), 2);
    assert_eq!(m.visible_line_count(), 2);
    assert_eq!(
        m.compare_rows[1].kind,
        crate::modules::git::compare::CompareRowKind::Modified
    );
}

#[test]
fn test_detail_horizontal_scroll_keys_and_mouse() {
    use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.focus = GitFocus::Detail;
    assert_eq!(m.detail_horizontal_scroll, 0);

    m.handle_key(KeyEvent::from(KeyCode::Right), &tx);
    assert_eq!(m.detail_horizontal_scroll, CMP_HSCROLL_STEP);
    m.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT), &tx);
    assert_eq!(
        m.detail_horizontal_scroll,
        CMP_HSCROLL_STEP + CMP_HSCROLL_PAGE_STEP
    );
    m.handle_key(KeyEvent::from(KeyCode::Left), &tx);
    assert_eq!(m.detail_horizontal_scroll, CMP_HSCROLL_PAGE_STEP);
    m.handle_key(KeyEvent::from(KeyCode::Char('0')), &tx);
    assert_eq!(m.detail_horizontal_scroll, 0);

    let wheel = |kind| MouseEvent {
        kind,
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    };
    m.handle_mouse(wheel(MouseEventKind::ScrollRight), &tx);
    assert_eq!(m.detail_horizontal_scroll, CMP_HSCROLL_MOUSE_STEP);
    m.handle_mouse(wheel(MouseEventKind::ScrollLeft), &tx);
    assert_eq!(m.detail_horizontal_scroll, 0);

    m.focus = GitFocus::List;
    m.handle_key(KeyEvent::from(KeyCode::Right), &tx);
    assert_eq!(m.detail_horizontal_scroll, 0);
}

#[test]
fn test_sidebar_extra_tab_defaults_to_log() {
    let mut m = module_with_detail(1);
    assert_eq!(m.sidebar_extra_tab(), GitSubTab::Log);
    m.set_sub_tab(GitSubTab::Branches);
    assert_eq!(m.sidebar_extra_tab(), GitSubTab::Log);
    m.set_sub_tab(GitSubTab::Log);
    assert_eq!(m.sidebar_extra_tab(), GitSubTab::Log);
    m.set_sub_tab(GitSubTab::Stashes);
    assert_eq!(m.sidebar_extra_tab(), GitSubTab::Stashes);
    m.set_sub_tab(GitSubTab::Worktrees);
    assert_eq!(m.sidebar_extra_tab(), GitSubTab::Worktrees);
}

#[test]
fn test_secondary_tab_remembered_and_detail_scroll_reset() {
    use crate::modules::Module;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.scroll_detail_horizontal(20);
    m.set_sub_tab(GitSubTab::Stashes);
    assert_eq!(m.extra_sub_tab, GitSubTab::Stashes);
    m.set_detail_text(COMPARE_TEXT.to_string());
    assert_eq!(m.detail_horizontal_scroll, 0);

    m.handle_click(
        crate::modules::git::click_kind::PANE,
        crate::modules::git::click_kind::PANE_BRANCHES,
        0,
        false,
        &tx,
    );
    assert_eq!(m.sub_tab, GitSubTab::Branches);
    assert_eq!(m.focus, GitFocus::List);
    m.handle_click(
        crate::modules::git::click_kind::PANE,
        crate::modules::git::click_kind::PANE_EXTRA,
        0,
        false,
        &tx,
    );
    // Log is the permanent bottom sidebar pane, so clicking it from Branches
    // focuses Log rather than restoring the previously visited Stashes tab.
    assert_eq!(m.sub_tab, GitSubTab::Log);
}

#[test]
fn test_detail_scroll_clamps_to_viewport_and_content() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(10);
    m.focus = GitFocus::Detail;
    m.set_detail_viewport(ratatui::layout::Rect::new(40, 0, 120, 5), 4, 20);
    assert_eq!(m.detail_page_size, 4 * CMP_DETAIL_PAGE_FACTOR);
    assert_eq!(m.detail_pages, 2);

    m.scroll_detail_vertical(100);
    assert_eq!(m.detail_scroll, 4);
    m.scroll_detail_vertical(-100);
    assert_eq!(m.detail_scroll, 0);

    m.set_detail_max_line_width(50);
    m.scroll_detail_horizontal(100);
    assert_eq!(m.detail_horizontal_scroll, 30);
    m.handle_key(KeyEvent::from(KeyCode::Char('0')), &tx);
    assert_eq!(m.detail_horizontal_scroll, 0);
    m.handle_key(KeyEvent::from(KeyCode::Char('$')), &tx);
    assert_eq!(m.detail_horizontal_scroll, 30);
    m.handle_key(KeyEvent::from(KeyCode::End), &tx);
    assert_eq!(m.detail_horizontal_scroll, 30);
    m.handle_key(KeyEvent::from(KeyCode::Home), &tx);
    assert_eq!(m.detail_horizontal_scroll, 0);
}

#[test]
fn test_mouse_wheel_routes_by_pointer_position() {
    use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(12);
    m.focus = GitFocus::List;
    m.set_detail_viewport(ratatui::layout::Rect::new(40, 0, 120, 20), 4, 60);
    m.set_detail_max_line_width(200);
    let wheel = |kind, column, row| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    m.handle_mouse(wheel(MouseEventKind::ScrollRight, 80, 5), &tx);
    assert_eq!(m.focus, GitFocus::Detail);
    assert_eq!(m.detail_horizontal_scroll, CMP_HSCROLL_MOUSE_STEP);
    m.handle_mouse(wheel(MouseEventKind::ScrollDown, 80, 5), &tx);
    assert_eq!(m.detail_scroll, 1);
    m.handle_mouse(wheel(MouseEventKind::ScrollLeft, 80, 5), &tx);
    assert_eq!(m.detail_horizontal_scroll, 0);

    m.handle_mouse(wheel(MouseEventKind::ScrollDown, 10, 5), &tx);
    assert_eq!(m.focus, GitFocus::List);
    assert_eq!(m.detail_scroll, 1);
    assert_eq!(m.detail_horizontal_scroll, 0);
}

#[test]
fn test_session_snapshot_preserves_sidebar_and_detail_scroll() {
    let mut m = module_with_detail(20);
    m.extra_sub_tab = GitSubTab::Worktrees;
    m.file_state.select(Some(3));
    m.branch_state.select(Some(1));
    m.detail_scroll = 2;
    m.detail_horizontal_scroll = 7;
    m.detail_page = 1;

    let snapshot = m.session_snapshot();
    let mut restored = module_with_detail(1);
    restored.restore_session_snapshot(&snapshot);
    assert_eq!(restored.sub_tab.key(), snapshot.sub_tab);
    assert_eq!(restored.extra_sub_tab, GitSubTab::Worktrees);
    assert_eq!(restored.file_state.selected(), Some(3));
    assert_eq!(restored.branch_state.selected(), Some(1));
    assert_eq!(restored.detail_scroll, 2);
    assert_eq!(restored.detail_horizontal_scroll, 7);
    assert_eq!(restored.detail_page, 1);
}

#[test]
fn test_compare_cache_invalidated_on_detail_change() {
    let mut m = module_with_detail(1);
    m.set_detail_text(COMPARE_TEXT.to_string());
    assert!(m.compare_render_cache.panes.is_empty());
    m.compare_render_cache.page = Some(0);
    m.compare_render_cache.page_size = 10;
    m.set_detail_text(COMPARE_TEXT.to_string());
    assert!(m.compare_render_cache.panes.is_empty());
    assert_eq!(m.compare_render_cache.page, None);
}

#[tokio::test]
async fn test_ctrl_h_cycles_sidebar_panes() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    let ctrl_h = KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL);
    m.focus = GitFocus::Detail;
    m.handle_key(ctrl_h, &tx);
    assert_eq!(m.focus, GitFocus::List);
    assert_eq!(m.sub_tab, GitSubTab::Files);
    m.handle_key(ctrl_h, &tx);
    assert_eq!(m.sub_tab, GitSubTab::Branches);
    m.handle_key(ctrl_h, &tx);
    assert_eq!(m.sub_tab, GitSubTab::Log);
    m.handle_key(ctrl_h, &tx);
    assert_eq!(m.sub_tab, GitSubTab::Files);
}

#[tokio::test]
async fn test_number_tabs_and_dd_discard() {
    use crate::modules::git::client::GitStatusItem;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.handle_key(KeyEvent::from(KeyCode::Char('3')), &tx);
    assert_eq!(m.sub_tab, GitSubTab::Log);
    m.handle_key(KeyEvent::from(KeyCode::Char('4')), &tx);
    assert_eq!(m.sub_tab, GitSubTab::Stashes);
    m.handle_key(KeyEvent::from(KeyCode::Char('5')), &tx);
    assert_eq!(m.sub_tab, GitSubTab::Worktrees);
    m.handle_key(KeyEvent::from(KeyCode::Char('1')), &tx);
    assert_eq!(m.sub_tab, GitSubTab::Files);

    m.files = vec![GitStatusItem {
        path: "a.txt".to_string(),
        index_status: ' ',
        worktree_status: 'M',
    }];
    m.rebuild_file_rows();
    m.file_state.select(Some(0));
    m.handle_key(KeyEvent::from(KeyCode::Char('d')), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
    m.handle_key(KeyEvent::from(KeyCode::Char('d')), &tx);
    assert!(matches!(m.input_mode, GitInputMode::ConfirmDiscard { .. }));
}

#[tokio::test]
async fn test_log_mode_toggle_keeps_selected_commit_hash() {
    use crate::modules::git::graph::GraphRow;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Log;
    m.log_mode = GitLogMode::List;
    m.commits = vec![crate::modules::git::client::GitCommitItem {
        hash: "aaa1111".to_string(),
        author: "jasper".to_string(),
        date: "today".to_string(),
        subject: "first".to_string(),
    }];
    m.graph = vec![
        GraphRow {
            graph: "*".to_string(),
            hash: "bbb2222".to_string(),
            refs: "(HEAD -> main)".to_string(),
            author: "jasper".to_string(),
            date: "today".to_string(),
            subject: "latest".to_string(),
        },
        GraphRow {
            graph: "*".to_string(),
            hash: "aaa1111".to_string(),
            refs: String::new(),
            author: "jasper".to_string(),
            date: "today".to_string(),
            subject: "first".to_string(),
        },
    ];
    m.commit_state.select(Some(0));
    m.commit_detail_hash = Some("aaa1111".to_string());

    m.handle_key(KeyEvent::from(KeyCode::Char('v')), &tx);
    assert_eq!(m.log_mode, GitLogMode::Graph);
    assert_eq!(m.selected_commit_hash().as_deref(), Some("aaa1111"));
    assert_eq!(m.graph_state.selected(), Some(1));

    m.handle_key(KeyEvent::from(KeyCode::Char('v')), &tx);
    assert_eq!(m.log_mode, GitLogMode::List);
    assert_eq!(m.selected_commit_hash().as_deref(), Some("aaa1111"));
    assert_eq!(m.commit_state.selected(), Some(0));
}

#[tokio::test]
async fn test_commit_file_click_and_keys_show_selected_file_diff() {
    use crate::modules::git::client::CommitFileItem;

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Log;
    m.log_mode = GitLogMode::List;
    m.commit_files = vec![
        CommitFileItem {
            path: "src/a.rs".to_string(),
            status: COMMIT_STATUS_MODIFIED,
            patch: "@@ -1 +1 @@\n-old\n+new\n".to_string(),
        },
        CommitFileItem {
            path: "src/b.rs".to_string(),
            status: COMMIT_STATUS_ADDED,
            patch: "@@ -0,0 +1 @@\n+hello\n".to_string(),
        },
    ];
    m.commit_file_state.select(Some(0));
    m.set_detail_text(m.commit_files[0].patch.clone());

    m.handle_click(
        crate::modules::git::click_kind::COMMIT_FILE,
        1,
        0,
        false,
        &tx,
    );
    assert_eq!(m.focus, GitFocus::Detail);
    assert_eq!(m.commit_file_state.selected(), Some(1));
    assert!(m.detail_text.contains("+hello"));
    assert!(!m.detail_text.contains("+new"));

    m.handle_key(KeyEvent::from(KeyCode::Char('k')), &tx);
    assert_eq!(m.commit_file_state.selected(), Some(0));
    assert!(m.detail_text.contains("+new"));

    m.handle_key(KeyEvent::from(KeyCode::Char('j')), &tx);
    assert_eq!(m.commit_file_state.selected(), Some(1));
    assert!(m.detail_text.contains("+hello"));
}

#[tokio::test]
async fn test_commit_detail_ignores_stale_hash_and_keeps_file_selection_on_refresh() {
    use crate::action::{Action, GitAction};
    use crate::modules::Module;
    use crate::modules::git::client::{CommitDetail, CommitFileItem, GitCommitItem};

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Log;
    m.commits = vec![GitCommitItem {
        hash: TEST_COMMIT_HASH.to_string(),
        author: TEST_COMMIT_AUTHOR.to_string(),
        date: TEST_COMMIT_DATE.to_string(),
        subject: TEST_COMMIT_SUBJECT.to_string(),
    }];
    m.commit_state.select(Some(0));

    let file_a = CommitFileItem {
        path: "a.rs".to_string(),
        status: COMMIT_STATUS_MODIFIED,
        patch: "@@ -1 +1 @@\n-a\n+b\n".to_string(),
    };
    let file_b = CommitFileItem {
        path: "b.rs".to_string(),
        status: COMMIT_STATUS_MODIFIED,
        patch: "@@ -1 +1 @@\n-c\n+d\n".to_string(),
    };
    let detail = CommitDetail {
        meta: crate::modules::git::client::CommitMeta::default(),
        files: vec![file_a, file_b],
    };

    // Stale response for another commit must be ignored.
    m.update(
        &Action::Git(GitAction::CommitDetailLoaded {
            hash: "other99".to_string(),
            result: Ok(detail.clone()),
        }),
        &tx,
    );
    assert!(m.commit_files.is_empty());

    m.update(
        &Action::Git(GitAction::CommitDetailLoaded {
            hash: TEST_COMMIT_HASH.to_string(),
            result: Ok(detail.clone()),
        }),
        &tx,
    );
    assert_eq!(m.commit_files.len(), 2);
    assert_eq!(m.commit_file_state.selected(), Some(0));
    assert!(m.detail_text.contains("+b"));

    // Pick the second file, then apply a refresh of the same commit: the
    // selected file is preserved.
    m.select_commit_file(1);
    assert!(m.detail_text.contains("+d"));
    m.update(
        &Action::Git(GitAction::CommitDetailLoaded {
            hash: TEST_COMMIT_HASH.to_string(),
            result: Ok(detail),
        }),
        &tx,
    );
    assert_eq!(m.commit_file_state.selected(), Some(1));
    assert!(m.detail_text.contains("+d"));
}

#[test]
fn test_session_log_frame_snapshot_and_legacy_graph_migration() {
    let mut m = module_with_detail(1);
    m.sub_tab = GitSubTab::Log;
    m.extra_sub_tab = GitSubTab::Log;
    m.log_mode = GitLogMode::Graph;
    let snapshot = m.session_snapshot();
    assert!(snapshot.log_graph);

    let mut restored = module_with_detail(1);
    restored.restore_session_snapshot(&snapshot);
    assert_eq!(restored.sub_tab, GitSubTab::Log);
    assert_eq!(restored.log_mode, GitLogMode::Graph);

    // Old sessions had a standalone "graph" tab and six selection slots.
    let legacy = crate::modules::git::GitSessionSnapshot {
        sub_tab: LEGACY_TAB_KEY_GRAPH.to_string(),
        focus: FOCUS_KEY_LIST.to_string(),
        extra_sub_tab: LEGACY_TAB_KEY_GRAPH.to_string(),
        log_graph: false,
        selections: vec![1, 2, 3, 4, 5, 0],
        detail_scroll: 0,
        detail_horizontal_scroll: 0,
        detail_page: 0,
    };
    restored.restore_session_snapshot(&legacy);
    assert_eq!(restored.sub_tab, GitSubTab::Log);
    assert_eq!(restored.extra_sub_tab, GitSubTab::Log);
    assert_eq!(restored.log_mode, GitLogMode::Graph);
    assert_eq!(restored.file_state.selected(), Some(1));
    assert_eq!(restored.branch_state.selected(), Some(2));
    assert_eq!(restored.commit_state.selected(), Some(3));
    assert_eq!(restored.stash_state.selected(), Some(5));
    assert_eq!(restored.worktree_state.selected(), Some(0));
}

#[tokio::test]
async fn test_select_branch_and_file_from_telescope() {
    use crate::modules::git::client::{GitBranchItem, GitStatusItem};

    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.files = vec![
        GitStatusItem {
            path: "a.rs".to_string(),
            index_status: ' ',
            worktree_status: 'M',
        },
        GitStatusItem {
            path: "b.rs".to_string(),
            index_status: ' ',
            worktree_status: 'M',
        },
    ];
    m.branches = vec![
        GitBranchItem {
            name: "main".to_string(),
            is_current: true,
            kind: crate::modules::git::client::BranchKind::Local,
            upstream: String::new(),
            ahead: 0,
            behind: 0,
            gone: false,
        },
        GitBranchItem {
            name: "feat/x".to_string(),
            is_current: false,
            kind: crate::modules::git::client::BranchKind::Local,
            upstream: String::new(),
            ahead: 0,
            behind: 0,
            gone: false,
        },
    ];
    m.select_branch("feat/x");
    assert_eq!(m.sub_tab, GitSubTab::Branches);
    assert_eq!(
        m.selected_branch().map(|b| b.name),
        Some("feat/x".to_string())
    );
    m.select_file("b.rs", &tx);
    assert_eq!(m.sub_tab, GitSubTab::Files);
    assert_eq!(m.selected_file().map(|f| f.path), Some("b.rs".to_string()));
}

#[tokio::test]
async fn test_branch_filter_groups_and_live_prompt() {
    use crate::modules::git::client::{BranchKind, GitBranchItem};
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    let branch = |name: &str, is_current: bool, kind: BranchKind| GitBranchItem {
        name: name.to_string(),
        is_current,
        kind,
        upstream: String::new(),
        ahead: 0,
        behind: 0,
        gone: false,
    };
    m.branches = vec![
        branch("main", true, BranchKind::Local),
        branch("feat/x", false, BranchKind::Local),
        branch("origin/main", false, BranchKind::Remote),
        branch("v1.0.0", false, BranchKind::Tag),
    ];
    m.sub_tab = GitSubTab::Branches;
    m.focus = GitFocus::List;
    m.rebuild_branch_rows();
    // Local section + 2 local, Remote section + 1, Tags section + 1.
    assert_eq!(m.branch_rows.len(), 7);
    assert_eq!(
        m.selected_branch().map(|b| b.name),
        Some("main".to_string())
    );

    m.handle_key(KeyEvent::from(KeyCode::Char('/')), &tx);
    assert!(matches!(
        m.input_mode,
        GitInputMode::FilterPrompt {
            target: FilterTarget::Branch,
            ..
        }
    ));
    for ch in "origin".chars() {
        m.handle_key(KeyEvent::from(KeyCode::Char(ch)), &tx);
    }
    assert_eq!(m.branch_filter, "origin");
    assert_eq!(m.branch_rows.len(), 2);
    assert_eq!(
        m.selected_branch().map(|b| b.name),
        Some("origin/main".to_string())
    );
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert!(m.branch_filter.is_empty());
    assert_eq!(m.branch_rows.len(), 7);
}

#[tokio::test]
async fn test_commit_box_history_amend_and_branch_prompt_keys() {
    use crate::modules::git::client::{BranchKind, GitBranchItem};
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.commit_history = vec!["first message".to_string(), "second message".to_string()];
    m.focus = GitFocus::Message;
    m.handle_key(KeyEvent::from(KeyCode::Up), &tx);
    assert_eq!(m.commit_message, "first message");
    m.handle_key(KeyEvent::from(KeyCode::Up), &tx);
    assert_eq!(m.commit_message, "second message");
    m.handle_key(KeyEvent::from(KeyCode::Down), &tx);
    assert_eq!(m.commit_message, "first message");

    m.focus = GitFocus::List;
    m.handle_key(KeyEvent::from(KeyCode::Char('A')), &tx);
    assert!(m.amend);

    m.sub_tab = GitSubTab::Branches;
    m.branches = vec![GitBranchItem {
        name: "main".to_string(),
        is_current: true,
        kind: BranchKind::Local,
        upstream: String::new(),
        ahead: 0,
        behind: 0,
        gone: false,
    }];
    m.rebuild_branch_rows();
    m.handle_key(KeyEvent::from(KeyCode::Char('t')), &tx);
    assert!(matches!(
        m.input_mode,
        GitInputMode::NewTagPrompt { ref base, .. } if base.as_deref() == Some("main")
    ));
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    m.handle_key(KeyEvent::from(KeyCode::F(2)), &tx);
    assert!(matches!(
        m.input_mode,
        GitInputMode::RenameBranchPrompt { .. }
    ));
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
}

#[tokio::test]
async fn test_gitignore_target_uses_file_or_dir_row_and_reports_empty() {
    use crate::action::Action;
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_tree();
    assert_eq!(m.selected_gitignore_path().as_deref(), Some(TREE_FILE_A));

    m.handle_key(KeyEvent::from(KeyCode::Char('T')), &tx);
    m.file_state.select(Some(0));
    assert_eq!(m.selected_gitignore_path().as_deref(), Some("src/"));

    let (empty_tx, mut rx) = mpsc::unbounded_channel();
    let mut empty = module_with_detail(1);
    empty.focus = GitFocus::List;
    empty.handle_key(KeyEvent::from(KeyCode::Char('i')), &empty_tx);
    match rx.try_recv() {
        Ok(Action::Notify { message, is_error }) => {
            assert_eq!(message, ERR_NO_FILE_SELECTED);
            assert!(is_error);
        }
        other => panic!("expected Notify, got {other:?}"),
    }
}

#[tokio::test]
async fn test_dir_stage_decision_for_space_key() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_tree();
    m.handle_key(KeyEvent::from(KeyCode::Char('T')), &tx);
    // src/ mixes an unstaged and a staged file, so Space stages the folder.
    assert_eq!(m.dir_all_staged("src/"), Some(false));

    for file in &mut m.files {
        if file.path.starts_with("src/") {
            file.index_status = 'M';
            file.worktree_status = ' ';
        }
    }
    // Everything under src/ is staged, so Space unstages the folder.
    assert_eq!(m.dir_all_staged("src/"), Some(true));

    m.files[0].index_status = 'U';
    m.files[0].worktree_status = 'U';
    assert_eq!(m.dir_all_staged("src/"), None);
}

#[tokio::test]
async fn test_diff_toggles_viewer_scroll_and_reset_menu_close() {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = module_with_detail(1);
    m.handle_key(KeyEvent::from(KeyCode::Char('w')), &tx);
    assert!(m.ignore_ws);
    m.handle_key(KeyEvent::from(KeyCode::Char('E')), &tx);
    assert!(m.expanded_context);
    m.handle_key(KeyEvent::from(KeyCode::Char('B')), &tx);
    assert!(m.inline_blame);

    m.input_mode = GitInputMode::Viewer {
        title: "Diff".to_string(),
        text: "line1\nline2\nline3".to_string(),
        scroll: 0,
    };
    m.handle_key(KeyEvent::from(KeyCode::Char('j')), &tx);
    m.handle_key(KeyEvent::from(KeyCode::Char('j')), &tx);
    assert!(matches!(
        m.input_mode,
        GitInputMode::Viewer { scroll: 2, .. }
    ));
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);

    m.sub_tab = GitSubTab::Log;
    m.focus = GitFocus::List;
    m.log_mode = GitLogMode::List;
    m.commits = vec![crate::modules::git::client::GitCommitItem {
        hash: "abc1234".to_string(),
        author: "tester".to_string(),
        date: "today".to_string(),
        subject: "demo".to_string(),
    }];
    m.commit_state.select(Some(0));
    m.handle_key(KeyEvent::from(KeyCode::Char('U')), &tx);
    assert!(matches!(
        m.input_mode,
        GitInputMode::ResetMenu { ref hash } if hash == "abc1234"
    ));
    m.handle_key(KeyEvent::from(KeyCode::Esc), &tx);
    assert_eq!(m.input_mode, GitInputMode::Normal);
}
