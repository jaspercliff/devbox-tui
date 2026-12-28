//! lazygit-style contextual keybinding bar shown at the bottom of the Git view.

use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::super::{GitFocus, GitModule, GitSubTab};
use crate::theme;

const KEY_NAVIGATE: &str = "j/k";
const LABEL_NAVIGATE: &str = "navigate";
const KEY_HSCROLL: &str = "←/→/$";
const LABEL_HSCROLL: &str = "hscroll";
const KEY_FOCUS: &str = "Tab";
const LABEL_FOCUS: &str = "focus";
const KEY_VIEW: &str = "[/]";
const LABEL_VIEW: &str = "view";
const KEY_REFRESH: &str = "r";
const LABEL_REFRESH: &str = "refresh";
const KEY_COMMIT: &str = "c";
const LABEL_COMMIT: &str = "commit";
const KEY_PULL: &str = "p";
const LABEL_PULL: &str = "pull";
const KEY_PUSH: &str = "P";
const LABEL_PUSH: &str = "push";
const KEY_PAGE_NEXT: &str = "n";
const KEY_PAGE_PREV: &str = "N";
const LABEL_PAGE: &str = "page";
const KEY_SPACE: &str = "Space";
const LABEL_STAGE: &str = "stage/unstage";
const KEY_STAGE_ALL: &str = "a";
const LABEL_STAGE_ALL: &str = "stage all";
const KEY_UNSTAGE_ALL: &str = "u";
const LABEL_UNSTAGE_ALL: &str = "unstage all";
const KEY_TREE: &str = "T";
const LABEL_TREE: &str = "dirs/flat";
const KEY_HUNK: &str = "h";
const LABEL_HUNK: &str = "hunk";
const KEY_BLAME: &str = "b";
const LABEL_BLAME: &str = "blame";
const KEY_EDIT: &str = "e";
const LABEL_EDIT: &str = "edit";
const KEY_DISCARD: &str = "dd/x";
const LABEL_DISCARD: &str = "discard";
const KEY_ENTER: &str = "Enter";
const LABEL_CHECKOUT: &str = "checkout";
const KEY_NEW_BRANCH: &str = "o";
const LABEL_NEW_BRANCH: &str = "new branch";
const KEY_REBASE: &str = "i";
const LABEL_REBASE: &str = "rebase";
const KEY_LOG_MODE: &str = "v";
const LABEL_LOG_MODE: &str = "list/graph";
const KEY_CHERRY_PICK: &str = "y";
const LABEL_CHERRY_PICK: &str = "cherry-pick";
const KEY_REVERT: &str = "R";
const LABEL_REVERT: &str = "revert";
const KEY_STASH: &str = "S";
const LABEL_STASH: &str = "stash";
const LABEL_APPLY: &str = "apply";
const KEY_POP: &str = "u";
const LABEL_POP: &str = "pop";
const KEY_DROP: &str = "dd/x";
const LABEL_DROP: &str = "drop";
const LABEL_SWITCH: &str = "switch";
const KEY_ADD_WORKTREE: &str = "o";
const LABEL_ADD_WORKTREE: &str = "add";
const KEY_REMOVE_WORKTREE: &str = "dd/x";
const LABEL_REMOVE_WORKTREE: &str = "remove";
const KEY_CONFLICT: &str = "C";
const LABEL_CONFLICT: &str = "resolve conflict";
const KEY_COMMIT_SUBMIT: &str = "Ctrl+S";
const LABEL_COMMIT_SUBMIT: &str = "commit";
const KEY_AI_DRAFT: &str = "Ctrl+G";
const LABEL_AI_DRAFT: &str = "ai draft";
const KEY_ESCAPE: &str = "Esc";
const LABEL_BACK: &str = "back";
const SEPARATOR: &str = " ";
const KEY_WS: &str = "w";
const LABEL_WS: &str = "ignore-ws";
const KEY_CTX: &str = "E";
const LABEL_CTX: &str = "context";
const KEY_INLINE_BLAME: &str = "B";
const LABEL_INLINE_BLAME: &str = "inline blame";
const KEY_AMEND: &str = "A";
const LABEL_AMEND: &str = "amend";
const KEY_FILTER: &str = "/";
const LABEL_FILTER: &str = "filter";
const KEY_MERGE: &str = "M";
const LABEL_MERGE: &str = "merge";
const KEY_DELETE: &str = "d";
const LABEL_DELETE: &str = "delete";
const KEY_RENAME: &str = "F2";
const LABEL_RENAME: &str = "rename";
const KEY_TAG: &str = "t";
const LABEL_TAG: &str = "tag";
const KEY_LOG_USER: &str = "a";
const LABEL_LOG_USER: &str = "user";
const KEY_LOG_BRANCH: &str = "b";
const LABEL_LOG_BRANCH: &str = "branch";
const KEY_LOG_REFLOG: &str = "H";
const LABEL_LOG_REFLOG: &str = "reflog";
const KEY_RESET: &str = "U";
const LABEL_RESET: &str = "reset";
const KEY_UNDO: &str = "u";
const LABEL_UNDO: &str = "undo";
const KEY_EXPLAIN: &str = "e";
const LABEL_EXPLAIN: &str = "explain";
const KEY_REVIEW: &str = "E";
const LABEL_REVIEW: &str = "review";
const KEY_PR: &str = "D";
const LABEL_PR: &str = "pr";
const KEY_DIFF_TREE: &str = "W";
const LABEL_DIFF_TREE: &str = "diff worktree";
const KEY_COMPARE: &str = "V";
const LABEL_COMPARE: &str = "compare";
const KEY_FILE_HISTORY: &str = "f";
const LABEL_FILE_HISTORY: &str = "file history";
const KEY_FETCH_ALL: &str = "F";
const LABEL_FETCH_ALL: &str = "fetch all";
const KEY_PULL_ALL: &str = "p";
const LABEL_PULL_ALL: &str = "pull all";
const KEY_CONFLICT_HUNK: &str = "[/]";
const LABEL_CONFLICT_HUNK: &str = "hunk";
const KEY_CONFLICT_EDIT: &str = "e";
const LABEL_CONFLICT_EDIT: &str = "edit result";
const KEY_STASH_FILES: &str = "j/k";
const LABEL_STASH_FILES: &str = "files";
const KEY_STASH_APPLY_FILE: &str = "Space";
const LABEL_STASH_APPLY_FILE: &str = "apply file";

/// Render one line of `(key, label)` chips, clipped by ratatui to `area`.
pub fn render_key_bar(module: &GitModule, frame: &mut Frame, area: Rect) {
    // The lazygit commit / pull / push trio comes first so it stays visible
    // even on narrow terminals where the rest of the bar is clipped.
    let mut bindings: Vec<(&str, &str)> = vec![
        (KEY_COMMIT, LABEL_COMMIT),
        (KEY_PULL, LABEL_PULL),
        (KEY_PUSH, LABEL_PUSH),
        (KEY_NAVIGATE, LABEL_NAVIGATE),
        (KEY_FOCUS, LABEL_FOCUS),
        (KEY_VIEW, LABEL_VIEW),
    ];
    match module.sub_tab {
        GitSubTab::Files => {
            bindings.extend([
                (KEY_SPACE, LABEL_STAGE),
                (KEY_STAGE_ALL, LABEL_STAGE_ALL),
                (KEY_UNSTAGE_ALL, LABEL_UNSTAGE_ALL),
                (KEY_TREE, LABEL_TREE),
                (KEY_HUNK, LABEL_HUNK),
                (KEY_BLAME, LABEL_BLAME),
                (KEY_WS, LABEL_WS),
                (KEY_CTX, LABEL_CTX),
                (KEY_INLINE_BLAME, LABEL_INLINE_BLAME),
                (KEY_AMEND, LABEL_AMEND),
                (KEY_EDIT, LABEL_EDIT),
                (KEY_DISCARD, LABEL_DISCARD),
            ]);
        }
        GitSubTab::Branches => {
            bindings.extend([
                (KEY_SPACE, LABEL_CHECKOUT),
                (KEY_NEW_BRANCH, LABEL_NEW_BRANCH),
                (KEY_MERGE, LABEL_MERGE),
                (KEY_REBASE, LABEL_REBASE),
                (KEY_DELETE, LABEL_DELETE),
                (KEY_RENAME, LABEL_RENAME),
                (KEY_TAG, LABEL_TAG),
                (KEY_FILTER, LABEL_FILTER),
            ]);
        }
        GitSubTab::Log => {
            bindings.extend([
                (KEY_LOG_MODE, LABEL_LOG_MODE),
                (KEY_FILTER, LABEL_FILTER),
                (KEY_LOG_USER, LABEL_LOG_USER),
                (KEY_LOG_BRANCH, LABEL_LOG_BRANCH),
                (KEY_LOG_REFLOG, LABEL_LOG_REFLOG),
                (KEY_FILE_HISTORY, LABEL_FILE_HISTORY),
                (KEY_REBASE, LABEL_REBASE),
                (KEY_CHERRY_PICK, LABEL_CHERRY_PICK),
                (KEY_REVERT, LABEL_REVERT),
                (KEY_RESET, LABEL_RESET),
                (KEY_UNDO, LABEL_UNDO),
                (KEY_EXPLAIN, LABEL_EXPLAIN),
                (KEY_REVIEW, LABEL_REVIEW),
                (KEY_PR, LABEL_PR),
                (KEY_DIFF_TREE, LABEL_DIFF_TREE),
                (KEY_COMPARE, LABEL_COMPARE),
                (KEY_EDIT, LABEL_EDIT),
            ]);
        }
        GitSubTab::Stashes => {
            if module.focus == GitFocus::Detail && !module.stash_files.is_empty() {
                bindings.extend([
                    (KEY_STASH_FILES, LABEL_STASH_FILES),
                    (KEY_STASH_APPLY_FILE, LABEL_STASH_APPLY_FILE),
                ]);
            } else {
                bindings.extend([
                    (KEY_STASH, LABEL_STASH),
                    (KEY_ENTER, LABEL_APPLY),
                    (KEY_POP, LABEL_POP),
                    (KEY_DROP, LABEL_DROP),
                ]);
            }
        }
        GitSubTab::Worktrees => {
            bindings.extend([
                (KEY_ENTER, LABEL_SWITCH),
                (KEY_ADD_WORKTREE, LABEL_ADD_WORKTREE),
                (KEY_REMOVE_WORKTREE, LABEL_REMOVE_WORKTREE),
                (KEY_FETCH_ALL, LABEL_FETCH_ALL),
                (KEY_PULL_ALL, LABEL_PULL_ALL),
            ]);
        }
    }
    if module.sub_tab == GitSubTab::Files
        && module.focus == GitFocus::Detail
        && module.conflict_sides.is_some()
    {
        bindings.extend([
            (KEY_CONFLICT_HUNK, LABEL_CONFLICT_HUNK),
            (KEY_CONFLICT_EDIT, LABEL_CONFLICT_EDIT),
        ]);
    }
    if module.conflicted_count() > 0 {
        bindings.push((KEY_CONFLICT, LABEL_CONFLICT));
    }
    if module.focus == GitFocus::Detail {
        bindings.push((KEY_HSCROLL, LABEL_HSCROLL));
    }
    if module.focus == GitFocus::Message {
        bindings.push((KEY_COMMIT_SUBMIT, LABEL_COMMIT_SUBMIT));
        bindings.push((KEY_AI_DRAFT, LABEL_AI_DRAFT));
        bindings.push((KEY_ESCAPE, LABEL_BACK));
    }
    if module.focus == GitFocus::Detail && module.detail_pages > 1 {
        bindings.push((KEY_PAGE_NEXT, LABEL_PAGE));
        bindings.push((KEY_PAGE_PREV, LABEL_PAGE));
    }
    bindings.push((KEY_REFRESH, LABEL_REFRESH));

    let mut spans: Vec<Span<'static>> = Vec::new();
    for (key, label) in bindings {
        spans.push(Span::styled(
            format!("{SEPARATOR}{key}{SEPARATOR}"),
            theme::pill_style(false),
        ));
        spans.push(Span::styled(
            format!("{label}{SEPARATOR}"),
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::BOLD),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}
