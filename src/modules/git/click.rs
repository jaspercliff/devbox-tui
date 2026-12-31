use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

use crate::action::Action;
use crate::modules::Module;
use crate::modules::git::constants::*;
use crate::modules::git::state::{
    ConflictPane, GitFocus, GitInputMode, GitModule, GitSubTab, click_kind::*,
};

impl GitModule {
    pub(crate) fn handle_click_event(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let key = |code: KeyCode| KeyEvent::new(code, KeyModifiers::NONE);
        let is_normal = self.input_mode == GitInputMode::Normal;

        match kind {
            SUB_TAB => {
                if !is_normal {
                    return;
                }
                let Some(tab) = GitSubTab::from_index(a) else {
                    return;
                };
                self.set_sub_tab(tab);
                self.focus = GitFocus::List;
                self.file_view = crate::modules::git::state::GitFileView::Diff;
                self.load_selected_detail(tx);
            }
            ROW => {
                if !is_normal {
                    return;
                }
                if let Some(tab) = GitSubTab::from_index(b) {
                    self.set_sub_tab(tab);
                }
                self.focus = GitFocus::List;
                let row = a as usize;
                if row >= self.current_list_len() || !self.row_selectable(row) {
                    return;
                }
                self.current_list_state_mut().select(Some(row));
                self.load_selected_detail(tx);
                if double {
                    self.handle_key(key(KeyCode::Enter), tx);
                }
            }
            PANE => {
                if !is_normal {
                    return;
                }
                let prev_tab = self.sub_tab;
                match a {
                    PANE_DETAIL => self.focus = GitFocus::Detail,
                    PANE_FILES => {
                        self.set_sub_tab(GitSubTab::Files);
                        self.focus = GitFocus::List;
                    }
                    PANE_BRANCHES => {
                        self.set_sub_tab(GitSubTab::Branches);
                        self.focus = GitFocus::List;
                    }
                    PANE_EXTRA => {
                        let tab = self.sidebar_extra_tab();
                        self.set_sub_tab(tab);
                        self.focus = GitFocus::List;
                    }
                    _ => return,
                }
                if self.sub_tab != prev_tab {
                    self.load_selected_detail(tx);
                }
            }
            CONFIRM => {
                let confirm = a == 1;
                let active = matches!(
                    self.input_mode,
                    GitInputMode::ConfirmDiscard { .. }
                        | GitInputMode::ConfirmDropStash { .. }
                        | GitInputMode::ConfirmRemoveWorktree { .. }
                        | GitInputMode::ConfirmRemoveWorktreeAndDeleteBranch { .. }
                        | GitInputMode::WorktreeError { .. }
                        | GitInputMode::BranchError { .. }
                        | GitInputMode::AuthError { .. }
                        | GitInputMode::ConfirmUndoCommit
                        | GitInputMode::ConfirmForcePush
                        | GitInputMode::ConfirmSetUpstream { .. }
                );
                if active {
                    self.handle_key(
                        key(if confirm {
                            KeyCode::Char('y')
                        } else {
                            KeyCode::Esc
                        }),
                        tx,
                    );
                }
            }
            INPUT => {
                let active = matches!(
                    self.input_mode,
                    GitInputMode::CommitPrompt { .. }
                        | GitInputMode::StashPrompt { .. }
                        | GitInputMode::NewBranchPrompt { .. }
                        | GitInputMode::RewordPrompt { .. }
                        | GitInputMode::NewWorktreePrompt { .. }
                        | GitInputMode::RenameBranchPrompt { .. }
                        | GitInputMode::NewTagPrompt { .. }
                        | GitInputMode::NewBranchFromPrompt { .. }
                );
                if active {
                    self.handle_key(key(if a == 1 { KeyCode::Enter } else { KeyCode::Esc }), tx);
                }
            }
            CONFLICT => {
                if !matches!(self.input_mode, GitInputMode::ConflictMenu { .. }) {
                    return;
                }
                let code = match a {
                    0 => KeyCode::Char('o'),
                    1 => KeyCode::Char('t'),
                    2 => KeyCode::Char('m'),
                    3 => KeyCode::Char('a'),
                    5 => KeyCode::Char('c'),
                    6 => KeyCode::Char('b'),
                    _ => KeyCode::Esc,
                };
                self.handle_key(key(code), tx);
            }
            REBASE_SELECT => {
                if !matches!(self.input_mode, GitInputMode::InteractiveRebase { .. }) {
                    return;
                }
                self.handle_key(
                    key(if a == 0 {
                        KeyCode::Char('k')
                    } else {
                        KeyCode::Char('j')
                    }),
                    tx,
                );
            }
            REBASE_ACTION => {
                if !matches!(self.input_mode, GitInputMode::InteractiveRebase { .. }) {
                    return;
                }
                let code = match REBASE_ACTION_ORDER.get(a as usize).copied() {
                    Some(REBASE_ACTION_PICK) => KeyCode::Char('p'),
                    Some(REBASE_ACTION_REWORD) => KeyCode::Char('r'),
                    Some(REBASE_ACTION_SQUASH) => KeyCode::Char('s'),
                    Some(REBASE_ACTION_FIXUP) => KeyCode::Char('f'),
                    Some(REBASE_ACTION_EDIT) => KeyCode::Char('e'),
                    Some(REBASE_ACTION_DROP) => KeyCode::Char('d'),
                    _ => KeyCode::Esc,
                };
                self.handle_key(key(code), tx);
            }
            REBASE_MOVE => {
                let code = if a == 0 {
                    KeyCode::Char('K')
                } else {
                    KeyCode::Char('J')
                };
                self.handle_key(key(code), tx);
            }
            REBASE_SUBMIT => {
                self.handle_key(key(if a == 1 { KeyCode::Enter } else { KeyCode::Esc }), tx);
            }
            FILE_VIEW => {
                let code = match a {
                    0 => KeyCode::Char('d'),
                    1 => KeyCode::Char('h'),
                    _ => KeyCode::Char('b'),
                };
                self.handle_key(key(code), tx);
            }
            HUNK_LINE => {
                let current = match &self.file_view {
                    crate::modules::git::state::GitFileView::HunkStage { line_idx, .. } => {
                        *line_idx
                    }
                    _ => return,
                };
                let delta = (a as isize) - (current as isize);
                let code = if delta >= 0 {
                    KeyCode::Char('j')
                } else {
                    KeyCode::Char('k')
                };
                for _ in 0..delta.abs() {
                    self.handle_key(key(code), tx);
                }
            }
            COMMIT_FILE => {
                if !is_normal || self.sub_tab != GitSubTab::Log {
                    return;
                }
                self.focus = GitFocus::Detail;
                self.select_commit_file(a as usize);
            }
            CONFLICT_LINE => {
                if !is_normal || self.sub_tab != GitSubTab::Files || self.conflict_sides.is_none() {
                    return;
                }
                let Some(pane) = ConflictPane::from_index(a) else {
                    return;
                };
                self.select_conflict_row(pane, b as usize);
            }
            CONFLICT_APPLY => {
                if !is_normal || self.sub_tab != GitSubTab::Files || self.conflict_sides.is_none() {
                    return;
                }
                self.apply_conflict_arrow(a as usize, b);
            }
            CONFLICT_APPLY_RESOLVED => {
                if !is_normal || self.sub_tab != GitSubTab::Files || self.conflict_sides.is_none() {
                    return;
                }
                self.apply_resolved_conflict_arrow(a as usize, b);
            }
            COMMIT_BOX => {
                if !is_normal || self.sub_tab != GitSubTab::Files {
                    return;
                }
                self.cancel_ai();
                self.prefill_commit_template();
                self.focus = GitFocus::Message;
            }
            STASH_FILE => {
                if !is_normal || self.sub_tab != GitSubTab::Stashes {
                    return;
                }
                self.focus = GitFocus::Detail;
                self.select_stash_file(a as usize);
            }
            WORKTREE_SWITCH => {
                let active =
                    self.input_mode == GitInputMode::Normal && self.sub_tab == GitSubTab::Worktrees;
                if active {
                    self.worktree_state.select(Some(a as usize));
                    self.handle_key(key(KeyCode::Enter), tx);
                }
            }
            _ => {}
        }
    }
}
