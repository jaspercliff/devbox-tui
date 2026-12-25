use super::super::{click_kind::*, *};

impl TodoModule {
    pub(crate) fn handle_click_event(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let enter_key = || KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let esc_key = || KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);

        match kind {
            SIDEBAR => {
                if self.modal != TodoModal::None {
                    return;
                }
                let prev = self.sidebar_selected;
                self.focus = TodoFocus::Sidebar;
                self.space_pending = false;
                self.select_sidebar(a as usize);
                // Clicking the already selected collection enters its board/list.
                if double || a as usize == prev {
                    self.focus = TodoFocus::List;
                }
            }
            BOARD_COL => {
                if self.modal != TodoModal::None {
                    return;
                }
                self.focus = TodoFocus::List;
                self.space_pending = false;
                self.switch_board_column(a as usize);
            }
            BOARD_ITEM => {
                if self.modal != TodoModal::None {
                    return;
                }
                self.focus = TodoFocus::List;
                self.space_pending = false;
                let idx = a as usize;
                if idx < TodoColumn::ALL.len() {
                    self.board_column = TodoColumn::ALL[idx];
                }
                let len = self.column_items(self.board_column).len();
                self.board_selected = (b as usize).min(len.saturating_sub(1));
                if double
                    && let Some(id) = self.selected_item_id()
                    && let Some(title) = self.item_title(id)
                {
                    self.modal = TodoModal::Edit { id, buffer: title };
                }
            }
            LIST_ITEM => {
                if self.modal != TodoModal::None || !self.in_archive_view() {
                    return;
                }
                self.focus = TodoFocus::List;
                let len = self.visible_items().len();
                self.list_selected = (a as usize).min(len.saturating_sub(1));
                if double {
                    self.restore_selected(tx);
                }
            }
            MODAL_OPTION => match &self.modal {
                TodoModal::TagPicker { .. } => {
                    self.modal = TodoModal::TagPicker {
                        selected: a as usize,
                    };
                    self.handle_modal_key(enter_key(), tx);
                }
                TodoModal::ReminderPicker { id, .. } => {
                    self.modal = TodoModal::ReminderPicker {
                        id: *id,
                        selected: a as usize,
                    };
                    self.handle_modal_key(enter_key(), tx);
                }
                _ => {}
            },
            CONFIRM => {
                if a == 1 {
                    self.handle_modal_key(enter_key(), tx);
                } else {
                    self.handle_modal_key(esc_key(), tx);
                }
            }
            INPUT if double => {
                self.handle_modal_key(enter_key(), tx);
            }
            _ => {}
        }
    }
}
