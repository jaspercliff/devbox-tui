use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

use crate::action::Action;
use crate::modules::Module;

use super::state::{click_kind::*, UtilsFocus, UtilsModule, UtilsSubTab};

impl UtilsModule {
    pub(crate) fn handle_click_event(
        &mut self,
        kind: u16,
        a: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.port_confirm.is_some() {
            if kind == CONFIRM {
                self.handle_key(
                    KeyEvent::new(
                        if a == 1 {
                            KeyCode::Char('y')
                        } else {
                            KeyCode::Esc
                        },
                        KeyModifiers::NONE,
                    ),
                    tx,
                );
            }
            return;
        }
        if self.insert_mode || self.port_filter_mode {
            return;
        }
        match kind {
            SUB_TAB => {
                let tab = match a {
                    1 => UtilsSubTab::Base64,
                    2 => UtilsSubTab::Diff,
                    3 => UtilsSubTab::Jwt,
                    4 => UtilsSubTab::KillPort,
                    _ => UtilsSubTab::Json,
                };
                self.sub_tab = tab;
                self.focus = UtilsFocus::InputA;
                match tab {
                    UtilsSubTab::Diff => self.recompute_diff(),
                    UtilsSubTab::Jwt => self.run_jwt_decode(),
                    UtilsSubTab::KillPort => self.refresh_ports(tx),
                    UtilsSubTab::Json => self.run_json_format(false),
                    UtilsSubTab::Base64 => {}
                }
            }
            PANE | PANE_EDIT => {
                let focus = match a {
                    2 if self.sub_tab == UtilsSubTab::Diff => UtilsFocus::DiffOutput,
                    1 => UtilsFocus::InputBOrOutput,
                    _ => UtilsFocus::InputA,
                };
                self.focus = focus;
                if kind == PANE_EDIT
                    && double
                    && matches!(
                        (self.sub_tab, focus),
                        (UtilsSubTab::Json, UtilsFocus::InputA)
                            | (UtilsSubTab::Base64, UtilsFocus::InputA)
                            | (UtilsSubTab::Jwt, UtilsFocus::InputA)
                            | (
                                UtilsSubTab::Diff,
                                UtilsFocus::InputA | UtilsFocus::InputBOrOutput
                            )
                    )
                {
                    self.insert_mode = true;
                }
            }
            ROW => {
                if self.sub_tab != UtilsSubTab::KillPort {
                    return;
                }
                let row = a as usize;
                if row < self.port_processes.len() {
                    self.port_table_state.select(Some(row));
                    if double {
                        self.handle_key(
                            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
                            tx,
                        );
                    }
                }
            }
            _ => {}
        }
    }
}
