use ratatui::{Terminal, backend::TestBackend};
use tokio::sync::mpsc;

use super::*;
use crate::modules::git::client::{GitCommitItem, GitStatusItem};
use crate::modules::git::compare::ConflictSides;
use crate::modules::git::constants::*;
use crate::modules::git::state::{GitLogMode, GitModule, GitSubTab};

const SAMPLE_DIFF: &str = "\
diff --git a/src/main.rs b/src/main.rs
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,4 @@
 fn main() {
-    let x = 1;
+    let x = 2;
+    let y = 3;
 }
";
const FILE_MAIN: &str = "src/main.rs";
const FILE_LIB: &str = "src/lib/a.rs";
const FILE_ROOT: &str = "README.md";
const DIR_SRC: &str = "src/";
const COMMIT_HASH: &str = "abc1234";
const COMMIT_SUBJECT: &str = "initial commit";
const COMMIT_AUTHOR: &str = "jasper";
const COMMIT_DATE: &str = "today";
const OURS_LINE: &str = "ours line";
const RESULT_LINE: &str = "result line";
const THEIRS_LINE: &str = "theirs line";
const OLD_CODE: &str = "let x = 1;";
const NEW_CODE: &str = "let x = 2;";
const LOG_TITLE: &str = "Commit Log";
const BRANCH_TITLE: &str = "Branches";
const LONG_CODE_PREFIX: &str = "const VERY_LONG_PREFIX = ";
const LONG_CODE_SUFFIX: &str = " ; // trailing content beyond the pane";
const TERM_WIDTH: u16 = 160;
const TERM_HEIGHT: u16 = 40;

fn demo_module() -> GitModule {
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut module = GitModule::new(&tx);
    module.is_repo = true;
    module.files = vec![
        GitStatusItem {
            path: FILE_MAIN.to_string(),
            index_status: ' ',
            worktree_status: 'M',
        },
        GitStatusItem {
            path: FILE_LIB.to_string(),
            index_status: 'M',
            worktree_status: ' ',
        },
        GitStatusItem {
            path: FILE_ROOT.to_string(),
            index_status: '?',
            worktree_status: '?',
        },
    ];
    module.rebuild_file_rows();
    module.file_state.select(Some(0));
    module
}

fn render_lines(module: &mut GitModule) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(TERM_WIDTH, TERM_HEIGHT)).unwrap();
    terminal
        .draw(|frame| render_git(module, frame, frame.area()))
        .unwrap();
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
async fn test_render_files_two_column_compare() {
    let mut module = demo_module();
    module.set_detail_text(SAMPLE_DIFF.to_string());
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_TITLE_BEFORE));
    assert!(text.contains(CMP_TITLE_AFTER));
    assert!(text.contains(OLD_CODE));
    assert!(text.contains(NEW_CODE));
    assert!(text.contains(CMP_TITLE_COMPARE));
}

#[tokio::test]
async fn test_render_conflict_three_columns() {
    let mut module = demo_module();
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: vec![OURS_LINE.to_string()],
        result: vec![
            CMP_CONFLICT_MARK_OURS.to_string(),
            RESULT_LINE.to_string(),
            CMP_CONFLICT_MARK_SEP.to_string(),
            CMP_CONFLICT_MARK_THEIRS.to_string(),
        ],
        theirs: vec![THEIRS_LINE.to_string()],
    });
    module.recalc_detail_pages();
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_TITLE_OURS));
    assert!(text.contains(CMP_TITLE_RESULT));
    assert!(text.contains(CMP_TITLE_THEIRS));
    assert!(text.contains(CMP_TITLE_CONFLICT));
    assert!(text.contains(OURS_LINE));
    assert!(text.contains(THEIRS_LINE));
    assert!(text.contains(CMP_CONFLICT_MARK_OURS));
}

#[tokio::test]
async fn test_log_pane_visible_by_default_without_log_tab() {
    const LOG_TAB_LABEL: &str = "Log";
    let mut module = demo_module();
    assert_eq!(module.sub_tab, GitSubTab::Files);
    module.log_mode = GitLogMode::List;
    module.commits = vec![GitCommitItem {
        hash: COMMIT_HASH.to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.commit_state.select(Some(0));
    let lines = render_lines(&mut module);
    let header = lines[..3].join("\n");
    assert!(
        !header.contains(&format!(" {LOG_TAB_LABEL} ")),
        "header should not render a Log tab: {header}"
    );
    let text = lines.join("\n");
    assert!(text.contains(LOG_TITLE));
    assert!(text.contains(COMMIT_SUBJECT));
}

#[tokio::test]
async fn test_render_log_uses_stacked_sidebar() {
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Log;
    module.extra_sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::List;
    module.commits = vec![GitCommitItem {
        hash: COMMIT_HASH.to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.commit_state.select(Some(0));
    module.set_detail_text(SAMPLE_DIFF.to_string());
    let lines = render_lines(&mut module);
    let compare_at = lines.iter().position(|l| l.contains(CMP_TITLE_COMPARE));
    let log_at = lines.iter().position(|l| l.contains(LOG_TITLE));
    assert!(compare_at.is_some() && log_at.is_some());
    assert!(compare_at < log_at);
    assert!(lines.iter().any(|l| l.contains(OLD_CODE)));
}

#[tokio::test]
async fn test_render_log_detail_lists_commit_files_and_shows_selected_diff() {
    use crate::modules::Module;
    use crate::modules::git::click_kind;
    use crate::modules::git::client::CommitFileItem;
    use crate::modules::git::state::GitFocus;

    let long_text = "@@ -0,0 +1 @@\n+added line\n";
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Log;
    module.extra_sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::List;
    module.commits = vec![GitCommitItem {
        hash: COMMIT_HASH.to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.commit_state.select(Some(0));
    module.commit_files = vec![
        CommitFileItem {
            path: FILE_MAIN.to_string(),
            status: COMMIT_STATUS_MODIFIED,
            patch: SAMPLE_DIFF.to_string(),
        },
        CommitFileItem {
            path: FILE_LIB.to_string(),
            status: COMMIT_STATUS_ADDED,
            patch: long_text.to_string(),
        },
    ];
    module.commit_file_state.select(Some(0));
    module.set_detail_text(SAMPLE_DIFF.to_string());

    crate::click::clear();
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LABEL_LOG_FILES));
    assert!(text.contains(FILE_MAIN));
    assert!(text.contains(FILE_LIB));
    assert!(text.contains(CMP_TITLE_COMPARE));
    assert!(text.contains(OLD_CODE));

    // The second changed-file row registers a COMMIT_FILE click target in the
    // left sub-pane of the Log detail (below the commit header).
    match crate::click::hit(56, 9) {
        Some(crate::click::Click::Module(kind, a, _)) => {
            assert_eq!(kind, click_kind::COMMIT_FILE);
            assert_eq!(a, 1);
        }
        other => panic!("expected COMMIT_FILE hit, got {other:?}"),
    }

    let (tx, _rx) = mpsc::unbounded_channel();
    module.handle_click(click_kind::COMMIT_FILE, 1, 0, false, &tx);
    assert_eq!(module.focus, GitFocus::Detail);
    assert_eq!(module.commit_file_state.selected(), Some(1));
    let clicked = render_lines(&mut module).join("\n");
    assert!(clicked.contains("added line"));
    assert!(!clicked.contains(OLD_CODE));
    crate::click::clear();
}

#[tokio::test]
async fn test_render_directory_grouped_files() {
    let mut module = demo_module();
    module.restore_tree(true, vec![]);
    module.file_state.select(Some(0));
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TREE_DIR_EXPANDED));
    assert!(text.contains(DIR_SRC));
    assert!(text.contains(TREE_MODE_GROUPED));
    assert!(text.contains(FILE_ROOT));
}

#[tokio::test]
async fn test_render_stacked_sidebar_and_wide_compare() {
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Log;
    module.extra_sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::List;
    module.commits = vec![GitCommitItem {
        hash: COMMIT_HASH.to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.commit_state.select(Some(0));
    module.set_detail_text(SAMPLE_DIFF.to_string());
    let lines = render_lines(&mut module);

    let files_at = lines
        .iter()
        .position(|l| l.contains(LABEL_CHANGED_FILES))
        .unwrap();
    let branches_at = lines
        .iter()
        .position(|l| l.contains(&format!("{BRANCH_TITLE} {CMP_TITLE_SEP}")))
        .unwrap();
    let log_at = lines
        .iter()
        .position(|l| l.contains(&format!("{LOG_TITLE} {CMP_TITLE_SEP}")))
        .unwrap();
    let compare_at = lines
        .iter()
        .position(|l| l.contains(CMP_TITLE_COMPARE))
        .unwrap();
    assert!(files_at < branches_at);
    assert!(branches_at < log_at);
    // The Log detail renders the commit header above the diff, so the compare
    // pane starts below the stacked sidebar titles.
    assert!(compare_at > files_at);
    assert!(
        lines[compare_at + 1].contains(CMP_TITLE_BEFORE),
        "row: {}",
        lines[compare_at + 1]
    );
    assert!(lines[compare_at + 1].contains(CMP_TITLE_AFTER));
}

#[tokio::test]
async fn test_render_compare_horizontal_scroll_reveals_tail_and_keeps_gutter() {
    let long_line = format!("{LONG_CODE_PREFIX}{}{LONG_CODE_SUFFIX}", "x".repeat(60));
    let diff = format!("@@ -1 +1 @@\n-{long_line}\n+{long_line}\n");
    let mut module = demo_module();
    module.set_detail_text(diff);
    module.focus = crate::modules::git::state::GitFocus::Detail;

    let initial = render_lines(&mut module).join("\n");
    assert!(initial.contains(LONG_CODE_PREFIX));
    assert!(!initial.contains(LONG_CODE_SUFFIX.trim()));

    module.scroll_detail_horizontal(80);
    let scrolled = render_lines(&mut module).join("\n");
    assert!(scrolled.contains(LONG_CODE_SUFFIX.trim()));
    assert!(!scrolled.contains(LONG_CODE_PREFIX));
    assert!(scrolled.contains(CMP_GUTTER_SEPARATOR));
}

#[tokio::test]
async fn test_render_compare_uses_page_cache_and_scroll_indicator() {
    let long_line = format!("{LONG_CODE_PREFIX}{}{LONG_CODE_SUFFIX}", "x".repeat(60));
    let diff = format!("@@ -1 +1 @@\n-{long_line}\n+{long_line}\n");
    let mut module = demo_module();
    module.set_detail_text(diff);
    module.focus = crate::modules::git::state::GitFocus::Detail;

    let initial = render_lines(&mut module).join("\n");
    assert_eq!(module.compare_render_cache.panes.len(), 2);
    let cached_page = module.compare_render_cache.page;
    assert!(module.detail_max_line_width > module.detail_code_width);
    assert!(initial.contains(CMP_HSCROLL_COL_PREFIX));
    assert!(initial.contains(CMP_HSCROLL_ARROW_RIGHT));

    module.scroll_detail_horizontal(80);
    let scrolled = render_lines(&mut module).join("\n");
    assert_eq!(module.compare_render_cache.page, cached_page);
    assert!(scrolled.contains(CMP_HSCROLL_ARROW_LEFT));
    assert!(scrolled.contains(LONG_CODE_SUFFIX.trim()));
}

#[tokio::test]
async fn test_render_blame_pane_supports_horizontal_scroll() {
    use crate::modules::git::blame::BlameLine;
    use crate::modules::git::state::GitFileView;

    let long_line = format!("{LONG_CODE_PREFIX}{}{LONG_CODE_SUFFIX}", "y".repeat(160));
    let mut module = demo_module();
    module.file_view = GitFileView::Blame {
        path: FILE_MAIN.to_string(),
        lines: vec![BlameLine {
            hash: "abcdef123456".to_string(),
            line_no: 1,
            author: "jasper".to_string(),
            date: "2026-01-01".to_string(),
            summary: "init".to_string(),
            content: long_line,
        }],
        scroll: 0,
        selected: 0,
    };
    module.focus = crate::modules::git::state::GitFocus::Detail;
    let initial = render_lines(&mut module).join("\n");
    assert!(initial.contains(LONG_CODE_PREFIX));
    assert!(!initial.contains(LONG_CODE_SUFFIX.trim()));

    module.scroll_detail_horizontal(200);
    let scrolled = render_lines(&mut module).join("\n");
    assert!(scrolled.contains(LONG_CODE_SUFFIX.trim()));
}

#[tokio::test]
async fn test_ai_commit_draft_single_line_long_input_stays_editable() {
    use crate::action::{Action, GitAction};
    use crate::modules::Module;
    use crate::modules::ai::constants::AI_COMMIT_SUBJECT_MAX_WIDTH;
    use crate::modules::ai::prompts::{display_width, sanitize_commit_message};
    use crate::modules::git::state::GitInputMode;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut m = demo_module();
    m.input_mode = GitInputMode::CommitPrompt {
        buffer: String::new(),
    };
    m.ai_pending = true;
    m.ai_request_seq = 1;
    let raw = format!("feat: {}\n\n正文不应进入单行弹窗", "a".repeat(80));
    let draft = sanitize_commit_message(&raw);
    m.update(
        &Action::Git(GitAction::CommitMessageGenerated {
            seq: 1,
            result: Ok(draft),
        }),
        &tx,
    );
    let filled = match &m.input_mode {
        GitInputMode::CommitPrompt { buffer } => buffer.clone(),
        _ => panic!("commit prompt closed after AI reply"),
    };
    assert!(
        !filled.contains('\n'),
        "draft must be a single subject line"
    );
    assert!(display_width(&filled) <= AI_COMMIT_SUBJECT_MAX_WIDTH);

    // Typing after generation still appends to the draft, and the typed text
    // plus cursor stay visible.
    m.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE), &tx);
    let text = render_lines(&mut m).join("\n");
    assert!(
        text.contains("x▏"),
        "typed character or cursor hidden:\n{text}"
    );

    // Once the input grows past the row, leading text collapses behind `…`
    // while the newest characters and cursor remain visible.
    for _ in 0..8 {
        m.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
    }
    let text = render_lines(&mut m).join("\n");
    assert!(text.contains('…'), "overflow marker missing:\n{text}");
    assert!(
        text.contains("y▏"),
        "typed character or cursor hidden:\n{text}"
    );
}

#[tokio::test]
async fn test_render_files_commit_box_shows_draft_and_cursor() {
    use crate::modules::git::state::GitFocus;

    let mut module = demo_module();
    module.set_detail_text(SAMPLE_DIFF.to_string());
    module.focus = GitFocus::Message;
    module.commit_message = "feat: idea-like commit box".to_string();
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LABEL_COMMIT_MESSAGE));
    assert!(text.contains("feat: idea-like commit box"));
    assert!(text.contains(COMMIT_BOX_CURSOR));
    assert!(text.contains("Ctrl+S") || text.contains(COMMIT_BOX_HINT));
    // The diff stays visible above the commit box in the Commit view.
    assert!(text.contains(CMP_TITLE_COMPARE));
    assert!(text.contains(OLD_CODE));
}

#[tokio::test]
async fn test_click_commit_box_focuses_inline_editor() {
    use crate::modules::Module;
    use crate::modules::git::click_kind;
    use crate::modules::git::state::GitFocus;

    let mut module = demo_module();
    module.set_detail_text(SAMPLE_DIFF.to_string());
    crate::click::clear();
    let _ = render_lines(&mut module);
    let (tx, _rx) = mpsc::unbounded_channel();
    module.handle_click(click_kind::COMMIT_BOX, 0, 0, false, &tx);
    assert_eq!(module.focus, GitFocus::Message);
    crate::click::clear();
}

#[tokio::test]
async fn test_render_log_graph_rows_and_commit_header() {
    use crate::modules::git::client::CommitMeta;
    use crate::modules::git::graph::GraphRow;

    let mut module = demo_module();
    module.sub_tab = GitSubTab::Log;
    module.extra_sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::Graph;
    module.graph = vec![GraphRow {
        graph: "*".to_string(),
        hash: COMMIT_HASH.to_string(),
        refs: "(HEAD -> main, origin/main)".to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.graph_state.select(Some(0));
    module.commit_meta = Some(CommitMeta {
        hash: COMMIT_HASH.to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        message: format!("{COMMIT_SUBJECT}\n\nbody detail line"),
    });
    module.commit_files = vec![crate::modules::git::client::CommitFileItem {
        path: FILE_MAIN.to_string(),
        status: COMMIT_STATUS_MODIFIED,
        patch: SAMPLE_DIFF.to_string(),
    }];
    module.commit_file_state.select(Some(0));
    module.set_detail_text(SAMPLE_DIFF.to_string());

    let text = render_lines(&mut module).join("\n");
    // IDEA-style log list: graph lane, branch pills, author and date.
    assert!(text.contains(COMMIT_SUBJECT));
    assert!(text.contains(COMMIT_AUTHOR));
    assert!(text.contains(COMMIT_DATE));
    assert!(text.contains("main"));
    assert!(text.contains("origin/main"));
    // Commit header above the changed files and diff.
    assert!(text.contains(LABEL_COMMIT_HEADER));
    assert!(text.contains("body detail line"));
    assert!(text.contains(LABEL_LOG_FILES));
    assert!(text.contains(CMP_TITLE_COMPARE));
    assert!(text.contains(OLD_CODE));
}

#[tokio::test]
async fn test_render_branches_grouped_sections_and_filter_badge() {
    use crate::modules::git::client::{BranchKind, GitBranchItem};
    let mut module = demo_module();
    let branch = |name: &str, is_current: bool, kind: BranchKind| GitBranchItem {
        name: name.to_string(),
        is_current,
        kind,
        upstream: String::new(),
        ahead: 0,
        behind: 0,
        gone: false,
    };
    module.branches = vec![
        branch("main", true, BranchKind::Local),
        branch("origin/main", false, BranchKind::Remote),
        branch("v1.0.0", false, BranchKind::Tag),
    ];
    module.sub_tab = GitSubTab::Branches;
    module.rebuild_branch_rows();
    module.branch_filter = "origin".to_string();
    module.rebuild_branch_rows();
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(BRANCH_SECTION_REMOTE));
    assert!(text.contains("origin/main"));
    assert!(!text.contains("v1.0.0"));
    assert!(text.contains(BRANCH_FILTER_PREFIX));
    assert!(text.contains("origin"));
}

#[tokio::test]
async fn test_render_stash_files_split_and_patch() {
    use crate::modules::git::client::{CommitFileItem, GitStashItem};
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Stashes;
    module.extra_sub_tab = GitSubTab::Stashes;
    module.stashes = vec![GitStashItem {
        index: 0,
        message: "WIP demo".to_string(),
    }];
    module.stash_state.select(Some(0));
    module.stash_files = vec![CommitFileItem {
        path: FILE_MAIN.to_string(),
        status: COMMIT_STATUS_MODIFIED,
        patch: SAMPLE_DIFF.to_string(),
    }];
    module.stash_files_index = Some(0);
    module.stash_file_state.select(Some(0));
    module.set_detail_text(SAMPLE_DIFF.to_string());
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LABEL_STASH_FILES));
    assert!(text.contains(FILE_MAIN));
    assert!(text.contains(OLD_CODE));
}

#[tokio::test]
async fn test_render_commit_box_amend_and_inline_blame_bar() {
    let mut module = demo_module();
    module.amend = true;
    module.inline_blame = true;
    module.set_detail_text(SAMPLE_DIFF.to_string());
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LABEL_AMEND.trim()));
    assert!(text.contains(INLINE_BLAME_PREFIX));
    assert!(text.contains(COMMIT_BOX_HINT_AMEND));
}

#[tokio::test]
async fn test_render_viewer_modal_and_conflict_edit_modal() {
    use crate::modules::git::state::GitInputMode;
    let mut module = demo_module();
    module.input_mode = GitInputMode::Viewer {
        title: MSG_DIFF_WITH_WORKING.to_string(),
        text: "diff line one\ndiff line two".to_string(),
        scroll: 0,
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(MSG_DIFF_WITH_WORKING));
    assert!(text.contains("diff line one"));
    assert!(text.contains(VIEWER_HINT.trim()));

    module.input_mode = GitInputMode::ConflictEdit {
        path: FILE_MAIN.to_string(),
        buffer: OURS_LINE.to_string(),
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_CONFLICT_EDIT.trim()));
    assert!(text.contains(OURS_LINE));
}
