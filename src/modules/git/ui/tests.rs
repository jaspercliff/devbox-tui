use ratatui::{Terminal, backend::TestBackend};
use tokio::sync::mpsc;

use super::*;
use crate::action::Action;
use crate::modules::Module;
use crate::modules::git::client::{GitCommitItem, GitStatusItem, LogRefSide};
use crate::modules::git::compare::ConflictSides;
use crate::modules::git::constants::*;
use crate::modules::git::state::{GitFocus, GitInputMode, GitLogMode, GitModule, GitSubTab};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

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
const LONG_COMMIT_PATH: &str = "src/very/long/path/to/hotfix.txt";
const LONG_COMMIT_PATH_TAIL: &str = "hotfix.txt";
const COMMIT_HASH: &str = "abc1234";
const COMMIT_SUBJECT: &str = "initial commit";
const SECOND_COMMIT_HASH: &str = "def5678";
const SECOND_COMMIT_SUBJECT: &str = "second commit";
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
const SINGLE_LINE_LOG_TERM_WIDTH: u16 = 240;
const TERM_HEIGHT: u16 = 40;
const TABBED_CODE_LINE: &str = "\tif data.spec.name ~= \"markdown-preview\" then";
const TABBED_OLD_LINE: &str = "old\tline";
const ESCAPED_CODE_LINE: &str = "a\x1b[31mb";
const EXPANDED_TABBED_CODE: &str = "    if data.spec.name";
const EXPANDED_TABBED_OLD: &str = "old line";
const SANITIZED_ESCAPED_CODE: &str = "a [31mb";
const TABBED_RESULT_LINE: &str = "\tresult line";
const EXPANDED_RESULT_LINE: &str = "    result line";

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
    let first_file = module
        .file_rows
        .iter()
        .position(|row| row.file_index().is_some())
        .unwrap_or(0);
    module.file_state.select(Some(first_file));
    module
}

fn render_lines(module: &mut GitModule) -> Vec<String> {
    render_lines_with_width(module, TERM_WIDTH)
}

fn render_lines_with_width(module: &mut GitModule, width: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, TERM_HEIGHT)).unwrap();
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
async fn test_render_compare_expands_tabs_and_strips_control_chars() {
    let mut module = demo_module();
    let diff =
        format!("@@ -1 +1 @@\n-{TABBED_OLD_LINE}\n+{TABBED_CODE_LINE}\n+{ESCAPED_CODE_LINE}\n");
    module.set_detail_text(diff);
    let text = render_lines(&mut module).join("\n");
    assert!(!text.contains(CMP_TAB_CHAR));
    assert!(!text.chars().any(|c| c.is_control() && c != '\n'));
    assert!(text.contains(EXPANDED_TABBED_CODE));
    assert!(text.contains(EXPANDED_TABBED_OLD));
    assert!(text.contains(SANITIZED_ESCAPED_CODE));
}

#[tokio::test]
async fn test_render_conflict_sanitizes_tabs_without_mutating_sides() {
    let mut module = demo_module();
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: vec![OURS_LINE.to_string()],
        result: vec![TABBED_RESULT_LINE.to_string()],
        theirs: vec![THEIRS_LINE.to_string()],
    });
    module.recalc_detail_pages();
    let text = render_lines(&mut module).join("\n");
    assert!(!text.contains(CMP_TAB_CHAR));
    assert!(text.contains(EXPANDED_RESULT_LINE));
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result[0],
        TABBED_RESULT_LINE
    );
}

#[tokio::test]
async fn test_render_worktree_error_modal_shows_reason() {
    let mut module = demo_module();
    module.input_mode = GitInputMode::WorktreeError {
        path: "/tmp/wt".to_string(),
        reason: MSG_WORKTREE_REMOVE_CURRENT_REASON.to_string(),
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_WORKTREE_REMOVE_BLOCKED.trim()));
    assert!(text.contains("/tmp/wt"));
    assert!(text.contains(MSG_WORKTREE_REMOVE_CURRENT_REASON));
    assert!(text.contains(LABEL_WORKTREE_REMOVE_CLOSE.trim()));
}

#[tokio::test]
async fn test_render_worktrees_marks_unmerged_branch() {
    use crate::modules::git::worktree::WorktreeItem;
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Worktrees;
    module.worktrees = vec![WorktreeItem {
        path: "/tmp/wt".to_string(),
        head: COMMIT_HASH.to_string(),
        branch: "feature".to_string(),
        is_current: false,
        is_main: false,
        is_bare: false,
        unmerged: true,
    }];
    module.worktree_state.select(Some(0));
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains("feature"));
    assert!(text.contains(LABEL_WORKTREE_UNMERGED.trim()));
}

#[tokio::test]
async fn test_render_remove_worktree_modal_offers_branch_delete() {
    let mut module = demo_module();
    module.input_mode = GitInputMode::ConfirmRemoveWorktree {
        path: "/tmp/wt".to_string(),
        branch: Some("feature".to_string()),
        unmerged: true,
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_REMOVE_WORKTREE.trim()));
    assert!(text.contains("/tmp/wt"));
    assert!(text.contains("feature"));
    assert!(text.contains("also delete branch"));
    assert!(
        text.contains(
            MSG_WORKTREE_BRANCH_UNMERGED
                .replace(PH_BRANCH, "feature")
                .as_str()
        )
    );
}

#[tokio::test]
async fn test_render_remove_worktree_and_branch_modal() {
    let mut module = demo_module();
    module.input_mode = GitInputMode::ConfirmRemoveWorktreeAndDeleteBranch {
        path: "/tmp/wt".to_string(),
        branch: "feature".to_string(),
        unmerged: true,
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_REMOVE_WORKTREE_AND_BRANCH.trim()));
    assert!(text.contains("feature"));
    assert!(text.contains("/tmp/wt"));
    assert!(text.contains(LABEL_REMOVE_AND_DELETE_CONFIRM.trim()));
    assert!(
        text.contains(
            MSG_WORKTREE_BRANCH_UNMERGED
                .replace(PH_BRANCH, "feature")
                .as_str()
        )
    );
}

#[tokio::test]
async fn test_render_branch_error_modal_shows_reason() {
    let mut module = demo_module();
    module.input_mode = GitInputMode::BranchError {
        branch: "git-lab-hotfix-branch".to_string(),
        reason: crate::modules::git::client::branch_used_by_worktree_reason(
            "/Users/jasper/code/git-lab-hotfix",
        ),
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_BRANCH_DELETE_BLOCKED.trim()));
    assert!(text.contains("git-lab-hotfix-branch"));
    assert!(text.contains("checked out in the worktree"));
    assert!(text.contains(LABEL_WORKTREE_REMOVE_CLOSE.trim()));
}

#[tokio::test]
async fn test_render_header_spinner_beside_branch() {
    use crate::modules::git::state::GitRemoteOp;

    let mut module = demo_module();
    module.branch = "feature-spin".to_string();
    module.remote_busy = Some(GitRemoteOp::Push);
    module.spinner_frame = 0;
    let header = render_lines(&mut module)
        .into_iter()
        .find(|l| l.contains("feature-spin"))
        .expect("header line missing");
    let branch_at = header.find("feature-spin").unwrap();
    let spinner_at = header
        .find(GIT_SPINNER_FRAMES[0])
        .expect("spinner frame should follow the branch");
    assert!(spinner_at > branch_at, "spinner should sit right of branch");

    module.spinner_frame = 1;
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(GIT_SPINNER_FRAMES[1]));
    assert!(!text.contains(GIT_SPINNER_FRAMES[0]));

    module.remote_busy = None;
    let text = render_lines(&mut module).join("\n");
    assert!(!GIT_SPINNER_FRAMES.iter().any(|f| text.contains(f)));
}

#[tokio::test]
async fn test_render_auth_error_modal_shows_remote_and_hint() {
    let raw = "fatal: could not read Username for 'https://gitlab.com': terminal prompts disabled";
    let (subject, reason) =
        crate::modules::git::client::auth_failure_details(raw).expect("auth failure");
    let mut module = demo_module();
    module.input_mode = GitInputMode::AuthError { subject, reason };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_GIT_AUTH_FAILED.trim()));
    assert!(text.contains("https://gitlab.com"));
    assert!(text.contains("No saved Git credentials"));
    assert!(text.contains(LABEL_WORKTREE_REMOVE_CLOSE.trim()));
}

#[tokio::test]
async fn test_render_new_choice_menu_offers_branch_and_worktree() {
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Branches;
    module.input_mode = GitInputMode::NewChoiceMenu;
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_NEW_CHOICE.trim()));
    assert!(text.contains(LABEL_NEW_CHOICE_BRANCH));
    assert!(text.contains(LABEL_NEW_CHOICE_WORKTREE));
    assert!(text.contains(NEW_CHOICE_HINT.trim()));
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
async fn test_render_commit_files_pane_is_narrow_and_scrolls_horizontally() {
    use crate::modules::git::client::CommitFileItem;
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
    module.commit_files = vec![CommitFileItem {
        path: LONG_COMMIT_PATH.to_string(),
        status: COMMIT_STATUS_MODIFIED,
        patch: SAMPLE_DIFF.to_string(),
    }];
    module.commit_file_state.select(Some(0));
    module.set_detail_text(SAMPLE_DIFF.to_string());

    let text = render_lines(&mut module).join("\n");
    assert!(
        !text.contains(LONG_COMMIT_PATH_TAIL),
        "long path should be clipped in the narrow pane:\n{text}"
    );
    let max = module.max_commit_files_hscroll();
    assert!(max > 0, "long path should be horizontally scrollable");
    assert!(text.contains(CMP_HSCROLL_ARROW_RIGHT));

    module.scroll_commit_files_horizontal(max as isize);
    let scrolled = render_lines(&mut module).join("\n");
    assert!(
        scrolled.contains(LONG_COMMIT_PATH_TAIL),
        "tail should appear after scrolling:\n{scrolled}"
    );
}

#[tokio::test]
async fn test_render_directory_grouped_files() {
    let mut module = demo_module();
    module.restore_tree(true, vec![]);
    let first_file = module
        .file_rows
        .iter()
        .position(|row| row.file_index().is_some())
        .unwrap_or(0);
    module.file_state.select(Some(first_file));
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LABEL_UNSTAGED_CHANGES));
    assert!(text.contains(LABEL_STAGED_CHANGES));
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
async fn test_render_log_does_not_widen_sidebar() {
    let sidebar_width = |lines: &[String]| -> usize {
        let row = lines
            .iter()
            .find(|l| l.contains(LABEL_CHANGED_FILES))
            .expect("sidebar title row missing");
        row.chars()
            .enumerate()
            .filter(|(_, c)| *c == '╭')
            .nth(1)
            .map(|(idx, _)| idx)
            .expect("sidebar boundary missing")
    };

    let mut module = demo_module();
    module.set_detail_text(SAMPLE_DIFF.to_string());
    module.sub_tab = GitSubTab::Files;
    module.extra_sub_tab = GitSubTab::Log;
    let files_sidebar = sidebar_width(&render_lines(&mut module));

    module.sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::List;
    module.commits = vec![GitCommitItem {
        hash: COMMIT_HASH.to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.commit_state.select(Some(0));
    let log_sidebar = sidebar_width(&render_lines(&mut module));

    assert_eq!(
        files_sidebar, log_sidebar,
        "switching to Log must keep the sidebar width unchanged"
    );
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
        pane: crate::modules::git::state::ConflictPane::Result,
        buffer: OURS_LINE.to_string(),
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(TITLE_CONFLICT_EDIT_RESULT.trim()));
    assert!(text.contains(OURS_LINE));
}

#[tokio::test]
async fn test_render_log_title_shows_local_remote_hint() {
    use crate::modules::git::graph::GraphRow;

    let mut module = demo_module();
    module.sub_tab = GitSubTab::Log;
    module.extra_sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::Graph;
    module.graph = vec![GraphRow {
        graph: "*".to_string(),
        hash: COMMIT_HASH.to_string(),
        refs: "(HEAD -> main)".to_string(),
        author: COMMIT_AUTHOR.to_string(),
        date: COMMIT_DATE.to_string(),
        subject: COMMIT_SUBJECT.to_string(),
    }];
    module.graph_state.select(Some(0));

    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LOG_REF_HINT_LOCAL.trim()));

    module.log_ref_side = LogRefSide::Remote;
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(LOG_REF_HINT_REMOTE.trim()));
}

#[tokio::test]
async fn test_render_log_list_rows_are_single_line() {
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Log;
    module.extra_sub_tab = GitSubTab::Log;
    module.log_mode = GitLogMode::List;
    module.commits = vec![
        GitCommitItem {
            hash: COMMIT_HASH.to_string(),
            author: COMMIT_AUTHOR.to_string(),
            date: COMMIT_DATE.to_string(),
            subject: COMMIT_SUBJECT.to_string(),
        },
        GitCommitItem {
            hash: SECOND_COMMIT_HASH.to_string(),
            author: COMMIT_AUTHOR.to_string(),
            date: COMMIT_DATE.to_string(),
            subject: SECOND_COMMIT_SUBJECT.to_string(),
        },
    ];
    module.commit_state.select(Some(0));
    let lines = render_lines_with_width(&mut module, SINGLE_LINE_LOG_TERM_WIDTH);
    let second_at = lines
        .iter()
        .position(|l| l.contains(SECOND_COMMIT_SUBJECT))
        .expect("second commit row missing");
    assert!(second_at > 0, "second commit has no preceding row");
    let first_row = &lines[second_at - 1];
    assert!(
        first_row.contains(COMMIT_HASH)
            && first_row.contains(COMMIT_SUBJECT)
            && first_row.contains(COMMIT_AUTHOR)
            && first_row.contains(COMMIT_DATE),
        "commit row should be one line with hash, subject, author and date:\n{first_row}"
    );
}

#[tokio::test]
async fn test_render_long_remote_branches_keep_unique_tail_visible() {
    use crate::modules::git::client::{BranchKind, GitBranchItem};

    let mut module = demo_module();
    let branch = |name: &str| GitBranchItem {
        name: name.to_string(),
        is_current: false,
        kind: BranchKind::Remote,
        upstream: String::new(),
        ahead: 0,
        behind: 0,
        gone: false,
    };
    module.sub_tab = GitSubTab::Branches;
    module.branches = vec![
        branch("github/dependabot/github_actions/actions/checkout-5"),
        branch("github/dependabot/github_actions/actions/setup-node-5"),
    ];
    module.rebuild_branch_rows();

    let text = render_lines(&mut module).join("\n");
    assert!(
        text.contains(TRUNCATION_ELLIPSIS),
        "missing ellipsis:\n{text}"
    );
    assert!(text.contains("checkout-5"), "unique tail hidden:\n{text}");
    assert!(text.contains("setup-node-5"), "unique tail hidden:\n{text}");
    assert!(!text.contains("github/dependabot/github_actions/actions/checkout-5"));
}

#[test]
fn test_truncate_middle_keeps_path_head_and_tail() {
    let name = "github/dependabot/github_actions/actions/checkout-5";
    let short = super::main::truncate_middle(name, 29);
    assert!(short.chars().count() <= 29);
    assert!(short.starts_with("github/"));
    assert!(short.ends_with("/actions/checkout-5"));
    assert!(short.contains(TRUNCATION_ELLIPSIS));
    assert_eq!(super::main::truncate_middle("main", 8), "main");
    assert_eq!(super::main::truncate_middle(name, 0), "");
}

#[tokio::test]
async fn test_render_branch_checked_out_in_worktree_gets_marker() {
    use crate::modules::git::client::{BranchKind, GitBranchItem};
    use crate::modules::git::worktree::WorktreeItem;

    let mut module = demo_module();
    let branch = |name: &str, is_current: bool| GitBranchItem {
        name: name.to_string(),
        is_current,
        kind: BranchKind::Local,
        upstream: String::new(),
        ahead: 0,
        behind: 0,
        gone: false,
    };
    module.sub_tab = GitSubTab::Branches;
    module.branches = vec![
        branch("main", true),
        branch("jasper/knifefish", false),
        branch("feature", false),
    ];
    module.worktrees = vec![
        WorktreeItem {
            path: "/repo/.git".to_string(),
            head: COMMIT_HASH.to_string(),
            branch: "main".to_string(),
            is_current: true,
            is_main: true,
            is_bare: false,
            unmerged: false,
        },
        WorktreeItem {
            path: "/repo/.worktrees/knifefish".to_string(),
            head: COMMIT_HASH.to_string(),
            branch: "jasper/knifefish".to_string(),
            is_current: false,
            is_main: false,
            is_bare: false,
            unmerged: false,
        },
    ];
    module.rebuild_branch_rows();

    let lines = render_lines(&mut module);
    let text = lines.join("\n");
    let worktree_row = lines
        .iter()
        .find(|line| line.contains("jasper/knifefish"))
        .expect("worktree branch row missing");
    assert!(
        worktree_row.contains(BRANCH_WORKTREE_SUFFIX.trim()),
        "row: {worktree_row}\ntext:\n{text}"
    );
    let main_row = lines
        .iter()
        .find(|line| line.contains("main") && line.contains(BRANCH_CURRENT_TAG.trim()))
        .expect("current branch row missing");
    assert!(!main_row.contains(BRANCH_WORKTREE_SUFFIX.trim()));
    let feature_row = lines
        .iter()
        .find(|line| line.contains("feature"))
        .expect("feature row missing");
    assert!(!feature_row.contains(BRANCH_WORKTREE_SUFFIX.trim()));
}

#[tokio::test]
async fn test_render_conflict_middle_final_result_and_hint() {
    let mut module = demo_module();
    let final_line = "final merged line";
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: vec![OURS_LINE.to_string()],
        result: vec![OURS_LINE.to_string(), final_line.to_string()],
        theirs: vec![THEIRS_LINE.to_string()],
    });
    module.recalc_detail_pages();
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_TITLE_RESULT));
    assert!(text.contains(final_line));
    assert!(text.contains(CMP_CONFLICT_KEY_HINT.trim()));
    assert!(!text.contains(CMP_CONFLICT_MARK_OURS));
}

#[tokio::test]
async fn test_click_conflict_pane_places_cursor() {
    use crate::modules::git::click_kind;
    use crate::modules::git::state::ConflictPane;
    let (tx, _rx) = mpsc::unbounded_channel::<Action>();
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Files;
    // A click on the file row leaves focus on the list; the conflict view is
    // still displayed and its lines must react to clicks.
    module.focus = GitFocus::List;
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: vec![
            OURS_LINE.to_string(),
            RESULT_LINE.to_string(),
            THEIRS_LINE.to_string(),
        ],
        result: vec![
            "<<<<<<< HEAD".to_string(),
            OURS_LINE.to_string(),
            "=======".to_string(),
            THEIRS_LINE.to_string(),
            ">>>>>>> feat".to_string(),
        ],
        theirs: vec![
            THEIRS_LINE.to_string(),
            OURS_LINE.to_string(),
            RESULT_LINE.to_string(),
        ],
    });
    module.recalc_detail_pages();
    let lines = render_lines(&mut module);
    assert!(lines.join("\n").contains(CMP_TITLE_THEIRS.trim()));

    // Locate the registered hit for Theirs line row 1 on the rendered screen.
    let (hit_x, hit_y) = (0..TERM_WIDTH)
        .flat_map(|x| (0..TERM_HEIGHT).map(move |y| (x, y)))
        .find(|&(x, y)| {
            crate::click::hit(x, y)
                == Some(crate::click::Click::Module(click_kind::CONFLICT_LINE, 2, 1))
        })
        .expect("theirs line row should be clickable");

    module.handle_click(click_kind::CONFLICT_LINE, 2, 1, false, &tx);
    assert_eq!(module.focus, GitFocus::Detail);
    assert_eq!(module.conflict_pane, ConflictPane::Theirs);
    assert_eq!(module.conflict_cursor, 1);
    assert!(hit_x < TERM_WIDTH && hit_y < TERM_HEIGHT);

    // `v` no longer starts a line selection; `h` still takes Ours for the
    // active conflict hunk.
    module.handle_key(KeyEvent::from(KeyCode::Char('v')), &tx);
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![
            "<<<<<<< HEAD".to_string(),
            OURS_LINE.to_string(),
            "=======".to_string(),
            THEIRS_LINE.to_string(),
            ">>>>>>> feat".to_string()
        ]
    );
    module.handle_key(KeyEvent::from(KeyCode::Char('h')), &tx);
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![OURS_LINE.to_string()]
    );
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_TITLE_CONFLICT));
}

#[tokio::test]
async fn test_render_conflict_arrows_apply_hunks_by_click() {
    use crate::modules::git::click_kind;
    let (tx, _rx) = mpsc::unbounded_channel::<Action>();
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Files;
    module.focus = GitFocus::Detail;
    let second_theirs = "theirs second";
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: vec![OURS_LINE.to_string(), RESULT_LINE.to_string()],
        result: vec![
            "<<<<<<< HEAD".to_string(),
            OURS_LINE.to_string(),
            "=======".to_string(),
            THEIRS_LINE.to_string(),
            ">>>>>>> feat".to_string(),
            "middle".to_string(),
            "<<<<<<< HEAD".to_string(),
            RESULT_LINE.to_string(),
            "=======".to_string(),
            second_theirs.to_string(),
            ">>>>>>> feat".to_string(),
        ],
        theirs: vec![THEIRS_LINE.to_string(), second_theirs.to_string()],
    });
    module.recalc_detail_pages();
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_CONFLICT_APPLY_OURS));
    assert!(text.contains(CMP_CONFLICT_APPLY_THEIRS));
    assert!(text.contains(CMP_CONFLICT_KEY_HINT.trim()));
    let arrow_rows: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(CMP_CONFLICT_APPLY_OURS))
        .collect();
    assert_eq!(arrow_rows.len(), 2, "one arrow row per conflict hunk");
    assert!(arrow_rows.iter().all(|line| {
        line.contains(CMP_CONFLICT_MARK_OURS) && line.contains(CMP_CONFLICT_APPLY_THEIRS)
    }));
    assert!(
        !text.contains(&format!(
            "{CMP_CONFLICT_APPLY_OURS}{CMP_CONFLICT_APPLY_THEIRS}"
        )),
        "arrows must sit on the result pane borders, not inside the code"
    );

    let find_hit = |kind: u16, hunk: u16, side: u16| {
        (0..TERM_WIDTH)
            .flat_map(|x| (0..TERM_HEIGHT).map(move |y| (x, y)))
            .find(|&(x, y)| {
                crate::click::hit(x, y) == Some(crate::click::Click::Module(kind, hunk, side))
            })
    };
    let ours_hit = find_hit(click_kind::CONFLICT_APPLY, 0, CONFLICT_SIDE_OURS)
        .expect("ours arrow on hunk 1 should be clickable");
    let theirs_hit = find_hit(click_kind::CONFLICT_APPLY, 1, CONFLICT_SIDE_THEIRS)
        .expect("theirs arrow on hunk 2 should be clickable");
    assert!(ours_hit.0 < theirs_hit.0 || ours_hit.1 != theirs_hit.1);

    // Click Ours arrow on hunk 1, then Theirs arrow on the remaining hunk.
    module.handle_click(
        click_kind::CONFLICT_APPLY,
        0,
        CONFLICT_SIDE_OURS,
        false,
        &tx,
    );
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![
            OURS_LINE.to_string(),
            "middle".to_string(),
            "<<<<<<< HEAD".to_string(),
            RESULT_LINE.to_string(),
            "=======".to_string(),
            second_theirs.to_string(),
            ">>>>>>> feat".to_string()
        ]
    );
    render_lines(&mut module);
    module.handle_click(
        click_kind::CONFLICT_APPLY,
        0,
        CONFLICT_SIDE_THEIRS,
        false,
        &tx,
    );
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![
            OURS_LINE.to_string(),
            "middle".to_string(),
            second_theirs.to_string()
        ]
    );
    let text = render_lines(&mut module).join("\n");
    let resolved_arrow_rows = text
        .lines()
        .filter(|line| line.contains(CMP_CONFLICT_APPLY_OURS))
        .count();
    assert_eq!(
        resolved_arrow_rows, 2,
        "resolved hunks keep their side arrows for switching"
    );
}

#[tokio::test]
async fn test_resolved_conflict_hunk_keeps_arrows_and_merges_both_sides() {
    use crate::modules::git::click_kind;
    let (tx, _rx) = mpsc::unbounded_channel::<Action>();
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Files;
    module.focus = GitFocus::Detail;
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: vec![OURS_LINE.to_string()],
        result: vec![
            "<<<<<<< HEAD".to_string(),
            OURS_LINE.to_string(),
            "=======".to_string(),
            THEIRS_LINE.to_string(),
            ">>>>>>> feat".to_string(),
        ],
        theirs: vec![THEIRS_LINE.to_string()],
    });
    module.recalc_detail_pages();
    render_lines(&mut module);
    module.handle_click(
        click_kind::CONFLICT_APPLY,
        0,
        CONFLICT_SIDE_OURS,
        false,
        &tx,
    );
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![OURS_LINE.to_string()]
    );

    // The resolved hunk still renders both arrows and the right arrow stays
    // clickable to merge Theirs on top of Ours without undo.
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_CONFLICT_APPLY_OURS));
    assert!(text.contains(CMP_CONFLICT_APPLY_THEIRS));
    let theirs_hit = (0..TERM_WIDTH)
        .flat_map(|x| (0..TERM_HEIGHT).map(move |y| (x, y)))
        .find(|&(x, y)| {
            crate::click::hit(x, y)
                == Some(crate::click::Click::Module(
                    click_kind::CONFLICT_APPLY_RESOLVED,
                    0,
                    CONFLICT_SIDE_THEIRS,
                ))
        })
        .expect("resolved hunk keeps a clickable theirs arrow");
    assert!(theirs_hit.0 < TERM_WIDTH && theirs_hit.1 < TERM_HEIGHT);

    // Clicking the other side keeps both sides (Ours first, then Theirs).
    module.handle_click(
        click_kind::CONFLICT_APPLY_RESOLVED,
        0,
        CONFLICT_SIDE_THEIRS,
        false,
        &tx,
    );
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![OURS_LINE.to_string(), THEIRS_LINE.to_string()]
    );
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains(CMP_CONFLICT_APPLY_OURS));
    assert!(text.contains(CMP_CONFLICT_APPLY_THEIRS));

    // Clicking an applied side again removes only that side.
    module.handle_click(
        click_kind::CONFLICT_APPLY_RESOLVED,
        0,
        CONFLICT_SIDE_OURS,
        false,
        &tx,
    );
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![THEIRS_LINE.to_string()]
    );

    // Clicking the remaining side off restores the unresolved conflict block.
    module.handle_click(
        click_kind::CONFLICT_APPLY_RESOLVED,
        0,
        CONFLICT_SIDE_THEIRS,
        false,
        &tx,
    );
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![
            "<<<<<<< HEAD".to_string(),
            OURS_LINE.to_string(),
            "=======".to_string(),
            THEIRS_LINE.to_string(),
            ">>>>>>> feat".to_string(),
        ]
    );

    // `u` walks back through each toggle.
    module.handle_key(KeyEvent::from(KeyCode::Char('u')), &tx);
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![THEIRS_LINE.to_string()]
    );
    module.handle_key(KeyEvent::from(KeyCode::Char('u')), &tx);
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![OURS_LINE.to_string(), THEIRS_LINE.to_string()]
    );
    module.handle_key(KeyEvent::from(KeyCode::Char('u')), &tx);
    assert_eq!(
        module.conflict_sides.as_ref().unwrap().result,
        vec![OURS_LINE.to_string()]
    );
}

#[tokio::test]
async fn test_render_conflict_stays_three_pane_after_undo() {
    let (tx, _rx) = mpsc::unbounded_channel::<Action>();
    let mut module = demo_module();
    module.sub_tab = GitSubTab::Files;
    module.focus = GitFocus::Detail;
    let ours = vec![OURS_LINE.to_string()];
    let theirs = vec![THEIRS_LINE.to_string()];
    let original = vec![
        "<<<<<<< HEAD".to_string(),
        OURS_LINE.to_string(),
        "=======".to_string(),
        THEIRS_LINE.to_string(),
        ">>>>>>> feat".to_string(),
    ];
    module.conflict_sides = Some(ConflictSides {
        path: FILE_MAIN.to_string(),
        ours: ours.clone(),
        result: original,
        theirs: theirs.clone(),
    });
    module.recalc_detail_pages();
    let before = render_lines(&mut module).join("\n");
    assert!(before.contains(CMP_TITLE_CONFLICT));

    // Resolve the only hunk, then undo: the screen must fall back to the
    // three-pane conflict view instead of the plain side-by-side comparison.
    module.handle_key(KeyEvent::from(KeyCode::Char('h')), &tx);
    let resolved = render_lines(&mut module).join("\n");
    assert!(resolved.contains(CMP_TITLE_CONFLICT));
    assert!(resolved.contains(CMP_CONFLICT_READY_LABEL.trim()));
    module.handle_key(KeyEvent::from(KeyCode::Char('u')), &tx);
    let after_undo = render_lines(&mut module).join("\n");
    assert!(after_undo.contains(CMP_TITLE_CONFLICT));
    assert!(after_undo.contains(CMP_TITLE_OURS.trim()));
    assert!(after_undo.contains(CMP_TITLE_THEIRS.trim()));
    assert!(!after_undo.contains(CMP_TITLE_COMPARE));
    let sides = module.conflict_sides.as_ref().expect("conflict view kept");
    assert_eq!(sides.result.len(), 5);
    assert_eq!(sides.ours, ours);
    assert_eq!(sides.theirs, theirs);
}

#[tokio::test]
async fn test_render_conflict_modal_offers_accept_both() {
    let mut module = demo_module();
    module.input_mode = crate::modules::git::state::GitInputMode::ConflictMenu {
        path: FILE_MAIN.to_string(),
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains("Accept Both"));
    assert!(text.contains("Accept Ours"));
    assert!(text.contains("Accept Theirs"));
}

#[tokio::test]
async fn test_error_modal_y_copies_reason_and_stays_open() {
    use crate::modules::utils::tools::{MSG_ERROR_COPIED, MSG_ERROR_COPY_FAILED_PREFIX};

    let mut module = demo_module();
    let (tx, mut rx) = mpsc::unbounded_channel();
    module.input_mode = GitInputMode::BranchError {
        branch: "feature".to_string(),
        reason: "branch is checked out in another worktree".to_string(),
    };
    let text = render_lines(&mut module).join("\n");
    assert!(text.contains("· y"));

    module.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
    assert!(matches!(
        module.input_mode,
        GitInputMode::BranchError { .. }
    ));
    match rx.try_recv() {
        Ok(Action::Notify { message, .. }) => assert!(
            message == MSG_ERROR_COPIED || message.starts_with(MSG_ERROR_COPY_FAILED_PREFIX),
            "unexpected notification: {message}"
        ),
        other => panic!("expected copy notification, got {other:?}"),
    }
}

#[tokio::test]
async fn test_repo_error_y_copies_message() {
    use crate::modules::utils::tools::{MSG_ERROR_COPIED, MSG_ERROR_COPY_FAILED_PREFIX};

    let mut module = demo_module();
    let (tx, mut rx) = mpsc::unbounded_channel();
    module.is_repo = false;
    module.repo_error = Some("fatal: not a git repository".to_string());
    module.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
    match rx.try_recv() {
        Ok(Action::Notify { message, .. }) => assert!(
            message == MSG_ERROR_COPIED || message.starts_with(MSG_ERROR_COPY_FAILED_PREFIX),
            "unexpected notification: {message}"
        ),
        other => panic!("expected copy notification, got {other:?}"),
    }
    assert!(!module.is_repo);
}
