use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

use crate::action::Action;
use crate::modules::Module;
use crate::modules::git::constants::*;
use crate::modules::git::state::{GitFocus, GitInputMode, GitModule, GitSubTab, click_kind::*};

impl GitModule {
    pub(crate) fn handle_click_event(
        &mut self,
        kind: u16,
        a: u16,
        _b: u16,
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
                self.sub_tab = match a {
                    0 => GitSubTab::Files,
                    1 => GitSubTab::Branches,
                    2 => GitSubTab::Log,
                    3 => GitSubTab::Graph,
                    4 => GitSubTab::Stashes,
                    _ => GitSubTab::Worktrees,
                };
                self.focus = GitFocus::List;
                self.file_view = crate::modules::git::state::GitFileView::Diff;
                self.load_selected_detail(tx);
            }
            ROW => {
                if !is_normal {
                    return;
                }
                self.focus = GitFocus::List;
                let row = a as usize;
                if row >= self.current_list_len() {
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
                self.focus = if a == 1 {
                    GitFocus::Detail
                } else {
                    GitFocus::List
                };
            }
            CONFIRM => {
                let confirm = a == 1;
                let active = matches!(
                    self.input_mode,
                    GitInputMode::ConfirmDiscard { .. }
                        | GitInputMode::ConfirmDropStash { .. }
                        | GitInputMode::ConfirmRemoveWorktree { .. }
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
