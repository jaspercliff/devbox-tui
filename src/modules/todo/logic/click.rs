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
            BOARD_SUBTASK => {
                if self.modal != TodoModal::None {
                    return;
                }
                self.focus = TodoFocus::List;
                self.space_pending = false;
                let (item_row, subtask_row) = unpack_board_subtask(b);
                let idx = a as usize;
                if idx < TodoColumn::ALL.len() {
                    self.board_column = TodoColumn::ALL[idx];
                }
                let len = self.column_items(self.board_column).len();
                let item_row = item_row.min(len.saturating_sub(1));
                self.board_selected = item_row;
                let target = self
                    .column_items(self.board_column)
                    .get(item_row)
                    .and_then(|item| {
                        item.subtasks
                            .get(subtask_row)
                            .map(|subtask| (item.id, subtask.title.clone()))
                    });
                match target {
                    Some((id, title)) => {
                        self.selected_subtask = Some(subtask_row);
                        if double {
                            self.modal = TodoModal::SubtaskInput {
                                id,
                                edit_index: Some(subtask_row),
                                insert_at: None,
                                origin: SubtaskInputOrigin::Board {
                                    selected_subtask: Some(subtask_row),
                                },
                                buffer: title,
                            };
                        }
                    }
                    None => self.selected_subtask = None,
                }
            }
            BOARD_SUBTASK_TOGGLE => {
                if self.modal != TodoModal::None {
                    return;
                }
                self.focus = TodoFocus::List;
                self.space_pending = false;
                let (item_row, subtask_row) = unpack_board_subtask(b);
                let idx = a as usize;
                if idx < TodoColumn::ALL.len() {
                    self.board_column = TodoColumn::ALL[idx];
                }
                let items = self.column_items(self.board_column);
                let len = items.len();
                let item_row = item_row.min(len.saturating_sub(1));
                let id = items
                    .get(item_row)
                    .filter(|item| subtask_row < item.subtasks.len())
                    .map(|item| item.id);
                self.board_selected = item_row;
                if let Some(id) = id {
                    self.selected_subtask = Some(subtask_row);
                    self.toggle_subtask(id, subtask_row, tx);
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
                self.selected_subtask = None;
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
                TodoModal::SnoozePicker { id, .. } => {
                    self.modal = TodoModal::SnoozePicker {
                        id: *id,
                        selected: a as usize,
                    };
                    self.handle_modal_key(enter_key(), tx);
                }
                TodoModal::MovePicker { ids, .. } => {
                    self.modal = TodoModal::MovePicker {
                        ids: ids.clone(),
                        selected: a as usize,
                    };
                    self.handle_modal_key(enter_key(), tx);
                }
                TodoModal::DuePicker { ids, .. } => {
                    self.modal = TodoModal::DuePicker {
                        ids: ids.clone(),
                        selected: a as usize,
                    };
                    self.handle_modal_key(enter_key(), tx);
                }
                TodoModal::Subtasks { id, .. } => {
                    self.modal = TodoModal::Subtasks {
                        id: *id,
                        selected: a as usize,
                    };
                    self.handle_modal_key(enter_key(), tx);
                }
                TodoModal::BranchName { .. } => {
                    self.select_branch_candidate(a as usize);
                }
                _ => {}
            },
            BRANCH_PREFIX => {
                self.select_branch_prefix(a as usize);
            }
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
