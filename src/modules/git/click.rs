use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

use crate::action::Action;
use crate::modules::Module;

use super::state::{GitFocus, GitInputMode, GitModule, GitSubTab, click_kind::*};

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
                    1 => GitSubTab::Branches,
                    2 => GitSubTab::Log,
                    3 => GitSubTab::Stashes,
                    _ => GitSubTab::Files,
                };
                self.focus = GitFocus::List;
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
                    GitInputMode::ConfirmDiscard { .. } | GitInputMode::ConfirmDropStash { .. }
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
                );
                if active {
                    self.handle_key(
                        key(if a == 1 { KeyCode::Enter } else { KeyCode::Esc }),
                        tx,
                    );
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
                    _ => KeyCode::Esc,
                };
                self.handle_key(key(code), tx);
            }
            _ => {}
        }
    }
}
