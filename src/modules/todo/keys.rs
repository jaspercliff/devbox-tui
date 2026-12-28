use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
use crate::modules::todo::git_bridge;

fn wrap_index(current: usize, len: usize, dir: i32) -> usize {
    if len == 0 {
        return 0;
    }
    ((current as i32 + dir).rem_euclid(len as i32)) as usize
}

fn next_candidate(current: Option<usize>, len: usize, dir: i32) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = match current {
        Some(idx) => (idx as i32 + dir).clamp(0, len as i32 - 1),
        None if dir > 0 => 0,
        None => len as i32 - 1,
    };
    Some(next as usize)
}

impl TodoModule {
    pub(super) fn handle_modal_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        if self.modal == TodoModal::None {
            return false;
        }
        let modal = std::mem::replace(&mut self.modal, TodoModal::None);
        match modal {
            TodoModal::None => false,
            TodoModal::New { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.add_todo(buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::New { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::New { buffer };
                    }
                    _ => self.modal = TodoModal::New { buffer },
                }
                true
            }
            TodoModal::Edit { id, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.rename_todo(id, buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::Edit { id, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::Edit { id, buffer };
                    }
                    _ => self.modal = TodoModal::Edit { id, buffer },
                }
                true
            }
            TodoModal::NewCollection { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.add_collection(buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::NewCollection { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::NewCollection { buffer };
                    }
                    _ => self.modal = TodoModal::NewCollection { buffer },
                }
                true
            }
            TodoModal::RenameCollection { old, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.rename_collection(&old, buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::RenameCollection { old, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::RenameCollection { old, buffer };
                    }
                    _ => self.modal = TodoModal::RenameCollection { old, buffer },
                }
                true
            }
            TodoModal::Tags { ids, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        if ids.len() == 1 {
                            self.set_tags(ids[0], &buffer, tx);
                        } else {
                            self.add_tags_to_targets(&ids, &buffer, tx);
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::Tags { ids, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::Tags { ids, buffer };
                    }
                    _ => self.modal = TodoModal::Tags { ids, buffer },
                }
                true
            }
            TodoModal::ReminderPicker { id, mut selected } => {
                let has_reminder = self
                    .store
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .is_some_and(|i| i.remind_at.is_some());
                let option_count = Self::reminder_option_count(has_reminder);
                selected = selected.min(option_count.saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(option_count.saturating_sub(1));
                        self.modal = TodoModal::ReminderPicker { id, selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::ReminderPicker { id, selected };
                    }
                    KeyCode::Enter => {
                        if selected < REMINDER_PRESETS.len() {
                            if let Some(stamp) = preset_reminder_stamp(selected) {
                                self.set_reminder(id, Some(stamp), tx);
                            }
                        } else if selected == REMINDER_PRESETS.len() {
                            // Custom time input, prefilled with the current reminder or now + 1h.
                            let buffer = self
                                .store
                                .items
                                .iter()
                                .find(|i| i.id == id)
                                .and_then(|i| i.remind_at.clone())
                                .unwrap_or_else(|| {
                                    (chrono::Local::now().naive_local()
                                        + chrono::Duration::hours(1))
                                    .format(DATE_TIME_FMT)
                                    .to_string()
                                });
                            self.modal = TodoModal::ReminderInput { id, buffer };
                        } else if selected == REMINDER_REPEAT_DAILY {
                            self.set_reminder_repeat(id, Some(ReminderRepeat::Daily), tx);
                        } else if selected == REMINDER_REPEAT_WEEKLY {
                            self.set_reminder_repeat(id, Some(ReminderRepeat::Weekly), tx);
                        } else if selected == REMINDER_REPEAT_WEEKDAYS {
                            self.set_reminder_repeat(id, Some(ReminderRepeat::Weekdays), tx);
                        } else if selected == REMINDER_REPEAT_MONTHLY {
                            self.set_reminder_repeat(id, Some(ReminderRepeat::Monthly), tx);
                        } else if selected == REMINDER_CLEAR {
                            self.set_reminder_repeat(id, None, tx);
                            self.set_reminder(id, None, tx);
                        }
                    }
                    _ => self.modal = TodoModal::ReminderPicker { id, selected },
                }
                true
            }
            TodoModal::ReminderInput { id, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => match parse_reminder_input(&buffer) {
                        Ok(dt) => {
                            let stamp = dt.format(DATE_TIME_FMT).to_string();
                            self.set_reminder(id, Some(stamp), tx);
                        }
                        Err(msg) => {
                            Self::notify(tx, msg, true);
                            self.modal = TodoModal::ReminderInput { id, buffer };
                        }
                    },
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::ReminderInput { id, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::ReminderInput { id, buffer };
                    }
                    _ => self.modal = TodoModal::ReminderInput { id, buffer },
                }
                true
            }
            TodoModal::SnoozePicker { id, mut selected } => {
                let count = SNOOZE_PRESETS.len();
                selected = selected.min(count.saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(count - 1);
                        self.modal = TodoModal::SnoozePicker { id, selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::SnoozePicker { id, selected };
                    }
                    KeyCode::Enter => self.snooze_reminder(id, selected, tx),
                    _ => self.modal = TodoModal::SnoozePicker { id, selected },
                }
                true
            }
            TodoModal::ConfirmDelete {
                id,
                title,
                from_archive,
            } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        let _ = (title, from_archive);
                        self.delete_selected(id, tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => {
                        self.modal = TodoModal::ConfirmDelete {
                            id,
                            title,
                            from_archive,
                        }
                    }
                }
                true
            }
            TodoModal::ConfirmDeleteBatch { ids } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.delete_batch(&ids, tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = TodoModal::ConfirmDeleteBatch { ids },
                }
                true
            }
            TodoModal::ConfirmDeleteCollection { name } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.delete_collection(&name, tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = TodoModal::ConfirmDeleteCollection { name },
                }
                true
            }
            TodoModal::ConfirmClearArchive => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.clear_archive(tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = TodoModal::ConfirmClearArchive,
                }
                true
            }
            TodoModal::Filter {
                mut buffer,
                original,
            } => {
                if key.code == KeyCode::Char('s') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    self.save_filter_view("", &buffer, tx);
                    self.modal = TodoModal::Filter { buffer, original };
                    return true;
                }
                match key.code {
                    KeyCode::Esc => {
                        // Cancel: restore the filter that was active before `/`.
                        self.apply_filter(original);
                    }
                    KeyCode::Enter => {
                        self.apply_filter(buffer.clone());
                        if !self.filter.is_empty() {
                            Self::notify(
                                tx,
                                format!(
                                    "{MSG_FILTER_APPLIED_PREFIX}{}{MSG_FILTER_APPLIED_SUFFIX}",
                                    self.filter
                                ),
                                false,
                            );
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.apply_filter(buffer.clone());
                        self.modal = TodoModal::Filter { buffer, original };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.apply_filter(buffer.clone());
                        self.modal = TodoModal::Filter { buffer, original };
                    }
                    _ => self.modal = TodoModal::Filter { buffer, original },
                }
                true
            }
            TodoModal::TagPicker { mut selected } => {
                let mut tags = vec![SIDEBAR_ALL_KEY.to_string()];
                tags.extend(self.available_tags());
                selected = selected.min(tags.len().saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(tags.len().saturating_sub(1));
                        self.modal = TodoModal::TagPicker { selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::TagPicker { selected };
                    }
                    KeyCode::Enter => {
                        let tag = tags
                            .get(selected)
                            .cloned()
                            .unwrap_or_else(|| SIDEBAR_ALL_KEY.to_string());
                        if tag == SIDEBAR_ALL_KEY {
                            self.apply_tag_filter(None);
                            Self::notify(tx, MSG_TAG_FILTER_CLEARED.to_string(), false);
                        } else {
                            self.apply_tag_filter(Some(tag.clone()));
                            Self::notify(
                                tx,
                                format!("{MSG_TAG_FILTER_APPLIED_PREFIX}#{tag}"),
                                false,
                            );
                        }
                    }
                    _ => self.modal = TodoModal::TagPicker { selected },
                }
                true
            }
            TodoModal::ExportMarkdown { mut buffer } => {
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && key.code == KeyCode::Char(EXPORT_COPY_KEY)
                {
                    self.copy_markdown_to_clipboard(tx);
                    self.modal = TodoModal::ExportMarkdown { buffer };
                    return true;
                }
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let path = buffer.clone();
                        self.export_markdown(&path, tx);
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::ExportMarkdown { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::ExportMarkdown { buffer };
                    }
                    _ => self.modal = TodoModal::ExportMarkdown { buffer },
                }
                true
            }
            TodoModal::ImportMarkdown { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let path = buffer.clone();
                        self.import_markdown(&path, tx);
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::ImportMarkdown { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::ImportMarkdown { buffer };
                    }
                    _ => self.modal = TodoModal::ImportMarkdown { buffer },
                }
                true
            }
            TodoModal::ImportPreview {
                path,
                entries,
                duplicates,
                mut selected,
            } => {
                selected = selected.min(entries.len().saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.confirm_import(tx),
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(entries.len().saturating_sub(1));
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                    }
                    _ => {}
                }
                if matches!(self.modal, TodoModal::ImportPreview { .. }) {
                    self.modal = TodoModal::ImportPreview {
                        path,
                        entries,
                        duplicates,
                        selected,
                    };
                }
                true
            }
            TodoModal::ReminderList { mut selected } => {
                let (missed, upcoming) = self.reminder_list_entries();
                let ids: Vec<u64> = missed.into_iter().chain(upcoming).collect();
                selected = selected.min(ids.len().saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(ids.len().saturating_sub(1));
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                    }
                    KeyCode::Char('d') => self.dismiss_missed_reminders(tx),
                    KeyCode::Enter => {
                        if let Some(id) = ids.get(selected).copied() {
                            self.jump_to_item(id, tx);
                        }
                    }
                    _ => {}
                }
                if matches!(self.modal, TodoModal::ReminderList { .. }) {
                    self.modal = TodoModal::ReminderList { selected };
                }
                true
            }
            TodoModal::BranchName {
                id,
                prefixes,
                mut prefix_index,
                mut buffer,
                candidates,
                mut selected,
                create_repo,
            } => {
                macro_rules! keep_modal {
                    () => {
                        self.modal = TodoModal::BranchName {
                            id,
                            prefixes: prefixes.clone(),
                            prefix_index,
                            buffer: buffer.clone(),
                            candidates: candidates.clone(),
                            selected,
                            create_repo,
                        }
                    };
                }
                if crate::modules::ai::is_trigger_key(&key) {
                    self.request_ai_branch_name(id, prefixes.clone(), tx);
                    keep_modal!();
                    return true;
                }
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Left | KeyCode::BackTab => {
                        prefix_index = wrap_index(prefix_index, prefixes.len(), -1);
                        keep_modal!();
                    }
                    KeyCode::Right | KeyCode::Tab => {
                        prefix_index = wrap_index(prefix_index, prefixes.len(), 1);
                        keep_modal!();
                    }
                    KeyCode::Up | KeyCode::Down => {
                        let dir = if key.code == KeyCode::Up { -1 } else { 1 };
                        selected = next_candidate(selected, candidates.len(), dir);
                        if let Some(idx) = selected
                            && let Some(candidate) = candidates.get(idx)
                        {
                            buffer = candidate.clone();
                        }
                        keep_modal!();
                    }
                    KeyCode::Enter => {
                        match git_bridge::branch_from_parts(&prefixes, prefix_index, &buffer) {
                            Ok(name) => self.finalize_branch(id, name, create_repo, tx),
                            Err(msg) => {
                                Self::notify(tx, msg.to_string(), true);
                                keep_modal!();
                            }
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        selected = None;
                        keep_modal!();
                    }
                    KeyCode::Char(c) if git_bridge::is_branch_input_char(c) => {
                        buffer.push(c);
                        selected = None;
                        keep_modal!();
                    }
                    _ => keep_modal!(),
                }
                if !matches!(self.modal, TodoModal::BranchName { .. }) {
                    self.cancel_ai();
                }
                true
            }
            TodoModal::MovePicker { ids, mut selected } => {
                let count = self.move_targets().len();
                selected = selected.min(count.saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(count.saturating_sub(1));
                        self.modal = TodoModal::MovePicker { ids, selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::MovePicker { ids, selected };
                    }
                    KeyCode::Enter => {
                        let target = self.move_targets().get(selected).cloned().flatten();
                        self.move_targets_to_collection(&ids, target.as_deref(), tx);
                    }
                    _ => self.modal = TodoModal::MovePicker { ids, selected },
                }
                true
            }
            TodoModal::DuePicker { ids, mut selected } => {
                let has_due = self
                    .store
                    .items
                    .iter()
                    .any(|i| ids.contains(&i.id) && i.due_at.is_some());
                let option_count = DUE_CLEAR_INDEX + usize::from(has_due);
                selected = selected.min(option_count.saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(option_count.saturating_sub(1));
                        self.modal = TodoModal::DuePicker { ids, selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::DuePicker { ids, selected };
                    }
                    KeyCode::Enter => {
                        if selected < DUE_PRESETS.len() {
                            if let Some(date) = due_preset_date(selected) {
                                self.set_due_targets(&ids, Some(date), tx);
                            }
                        } else if selected == DUE_CUSTOM_INDEX {
                            self.modal = TodoModal::DueInput {
                                ids: ids.clone(),
                                buffer: String::new(),
                            };
                        } else if selected == DUE_CLEAR_INDEX {
                            self.set_due_targets(&ids, None, tx);
                        }
                    }
                    _ => self.modal = TodoModal::DuePicker { ids, selected },
                }
                true
            }
            TodoModal::DueInput { ids, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        if buffer.trim().is_empty() {
                            self.set_due_targets(&ids, None, tx);
                            return true;
                        }
                        match parse_due_input(&buffer) {
                            Ok(date) => self.set_due_targets(&ids, Some(date), tx),
                            Err(msg) => {
                                Self::notify(tx, msg, true);
                                self.modal = TodoModal::DueInput { ids, buffer };
                            }
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::DueInput { ids, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::DueInput { ids, buffer };
                    }
                    _ => self.modal = TodoModal::DueInput { ids, buffer },
                }
                true
            }
            TodoModal::Notes { id, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.set_notes(id, &buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::Notes { id, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::Notes { id, buffer };
                    }
                    _ => self.modal = TodoModal::Notes { id, buffer },
                }
                true
            }
            TodoModal::Subtasks { id, mut selected } => {
                let Some((len, subtasks)) = self
                    .store
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| (i.subtasks.len(), i.subtasks.clone()))
                else {
                    return true;
                };
                // Row 0 is the parent todo itself (`own`); rows 1..=len are
                // its subtasks (`selected - 1` indexes the subtask array).
                selected = selected.min(len);
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(len);
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        if selected == 0 {
                            self.toggle_parent_status(id, tx);
                        } else {
                            self.toggle_subtask(id, selected - 1, tx);
                        }
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Char('a') => {
                        self.modal = TodoModal::SubtaskInput {
                            id,
                            edit_index: None,
                            insert_at: None,
                            origin: SubtaskInputOrigin::Modal { selected },
                            buffer: String::new(),
                        };
                    }
                    KeyCode::Char('o') => {
                        // Insert at the selected row's position: after `own`
                        // that is the front of the list, after a subtask row
                        // `selected` that is its own 0-based index + 1.
                        self.modal = TodoModal::SubtaskInput {
                            id,
                            edit_index: None,
                            insert_at: Some(selected),
                            origin: SubtaskInputOrigin::Modal { selected },
                            buffer: String::new(),
                        };
                    }
                    KeyCode::Char('i') => {
                        if selected >= 1 {
                            let buffer = subtasks
                                .get(selected - 1)
                                .map(|s| s.title.clone())
                                .unwrap_or_default();
                            self.modal = TodoModal::SubtaskInput {
                                id,
                                edit_index: Some(selected - 1),
                                insert_at: None,
                                origin: SubtaskInputOrigin::Modal { selected },
                                buffer,
                            };
                        } else {
                            Self::notify(tx, MSG_SUBTASK_OWN_IMMUTABLE.to_string(), false);
                            self.modal = TodoModal::Subtasks { id, selected };
                        }
                    }
                    KeyCode::Char('x') | KeyCode::Delete => {
                        if selected >= 1 {
                            let remaining = self.delete_subtask(id, selected - 1, tx);
                            selected = selected.min(remaining);
                        } else {
                            Self::notify(tx, MSG_SUBTASK_OWN_IMMUTABLE.to_string(), false);
                        }
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Char('J') => {
                        if selected >= 1 {
                            let from = selected - 1;
                            let to = (from + 1).min(len - 1);
                            if let Some(next) = self.reorder_subtask(id, from, to, tx) {
                                selected = next + 1;
                            }
                        }
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Char('K') => {
                        if selected >= 1 {
                            let from = selected - 1;
                            let to = from.saturating_sub(1);
                            if let Some(next) = self.reorder_subtask(id, from, to, tx) {
                                selected = next + 1;
                            }
                        }
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Char('P') => {
                        if selected >= 1 {
                            if self.promote_subtask(id, selected - 1, tx).is_some() {
                                self.modal = TodoModal::None;
                                return true;
                            }
                        } else {
                            Self::notify(tx, MSG_SUBTASK_OWN_IMMUTABLE.to_string(), true);
                        }
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    KeyCode::Char('y') => {
                        self.copy_subtasks_to_clipboard(id, tx);
                        self.modal = TodoModal::Subtasks { id, selected };
                    }
                    _ => self.modal = TodoModal::Subtasks { id, selected },
                }
                true
            }
            TodoModal::SubtaskInput {
                id,
                edit_index,
                insert_at,
                origin,
                mut buffer,
            } => {
                match key.code {
                    KeyCode::Esc => match origin {
                        SubtaskInputOrigin::Modal { selected } => {
                            self.modal = TodoModal::Subtasks { id, selected };
                        }
                        SubtaskInputOrigin::Board { selected_subtask } => {
                            self.selected_subtask = selected_subtask;
                        }
                    },
                    KeyCode::Enter => {
                        if let Some(saved) =
                            self.save_subtask(id, edit_index, insert_at, &buffer, tx)
                        {
                            match origin {
                                SubtaskInputOrigin::Modal { .. } => {
                                    self.modal = TodoModal::Subtasks {
                                        id,
                                        selected: saved + 1,
                                    };
                                }
                                SubtaskInputOrigin::Board { .. } => {
                                    self.selected_subtask = Some(saved);
                                }
                            }
                        } else {
                            self.modal = TodoModal::SubtaskInput {
                                id,
                                edit_index,
                                insert_at,
                                origin,
                                buffer,
                            };
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::SubtaskInput {
                            id,
                            edit_index,
                            insert_at,
                            origin,
                            buffer,
                        };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::SubtaskInput {
                            id,
                            edit_index,
                            insert_at,
                            origin,
                            buffer,
                        };
                    }
                    _ => {
                        self.modal = TodoModal::SubtaskInput {
                            id,
                            edit_index,
                            insert_at,
                            origin,
                            buffer,
                        }
                    }
                }
                true
            }
            TodoModal::Detail { id, mut scroll } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        scroll = scroll.saturating_add(1);
                        self.modal = TodoModal::Detail { id, scroll };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        scroll = scroll.saturating_sub(1);
                        self.modal = TodoModal::Detail { id, scroll };
                    }
                    _ => self.modal = TodoModal::Detail { id, scroll },
                }
                true
            }
        }
    }

    /// `Space` leader actions shared by the board and the archive list.
    /// Returns `true` when the key was consumed.
    pub(super) fn handle_leader_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
        archive: bool,
    ) -> bool {
        match key.code {
            KeyCode::Char('h') | KeyCode::Left if !archive => self.move_selected(-1, tx),
            KeyCode::Char('l') | KeyCode::Right if !archive => self.move_selected(1, tx),
            KeyCode::Char('j') | KeyCode::Down if !archive => self.move_selected_vertical(1, tx),
            KeyCode::Char('k') | KeyCode::Up if !archive => self.move_selected_vertical(-1, tx),
            KeyCode::Char('a') if !archive => self.archive_selected(tx),
            KeyCode::Char('A') if !archive => self.archive_all_done(tx),
            KeyCode::Char('r') if !archive => self.open_reminder_picker(tx),
            KeyCode::Char('R') if !archive => self.cycle_reminder_repeat(tx),
            KeyCode::Char(LEADER_SNOOZE) if !archive => self.open_snooze_picker(tx),
            KeyCode::Char('t') => self.edit_selected_tags(tx),
            KeyCode::Char('T') => self.open_tag_picker(),
            KeyCode::Char('e') => self.open_export_markdown(),
            KeyCode::Char(LEADER_IMPORT) => self.open_import_markdown(),
            KeyCode::Char(LEADER_REMINDERS) => self.open_reminder_list(),
            KeyCode::Char(LEADER_SELECT_ALL_COLUMN) if !archive => {
                self.select_all_in_column(tx);
            }
            KeyCode::Char(LEADER_SORT) if !archive => self.cycle_board_sort(tx),
            KeyCode::Char(LEADER_COLLAPSE_SUBTASKS) if !archive => {
                self.toggle_collapse_current(tx);
            }
            KeyCode::Char(LEADER_PROMOTE_SUBTASK) if !archive => match self.focused_subtask() {
                Some((id, idx)) => {
                    self.promote_subtask(id, idx, tx);
                }
                None => Self::notify(tx, MSG_SUBTASK_NO_SELECTION.to_string(), true),
            },
            KeyCode::Char(LEADER_SUBTASK_UP) if !archive => match self.focused_subtask() {
                Some((id, idx)) => {
                    if let Some(next) = self.move_subtask(id, idx, -1, tx) {
                        self.selected_subtask = Some(next);
                    }
                }
                None => Self::notify(tx, MSG_SUBTASK_NO_SELECTION.to_string(), true),
            },
            KeyCode::Char(LEADER_SUBTASK_DOWN) if !archive => match self.focused_subtask() {
                Some((id, idx)) => {
                    if let Some(next) = self.move_subtask(id, idx, 1, tx) {
                        self.selected_subtask = Some(next);
                    }
                }
                None => Self::notify(tx, MSG_SUBTASK_NO_SELECTION.to_string(), true),
            },
            KeyCode::Char('v') => self.toggle_archive_view(),
            KeyCode::Char(c) if c == KEY_BRANCH => self.open_branch_dialog(false, tx),
            KeyCode::Char(c) if c == KEY_BRANCH_DIALOG => self.open_branch_dialog(true, tx),
            KeyCode::Char(c) if c == LEADER_FROM_BRANCH => self.create_todo_from_branch(tx),
            KeyCode::Char(LEADER_MOVE) if !archive => self.open_move_picker(tx),
            KeyCode::Char(LEADER_PRIORITY) if !archive => {
                let ids = self.target_ids();
                self.cycle_priority_targets(&ids, tx);
            }
            KeyCode::Char(LEADER_DUE) if !archive => self.open_due_picker(tx),
            KeyCode::Char(LEADER_DETAIL) => self.open_detail(tx),
            KeyCode::Char(LEADER_NOTES) if !archive => self.open_notes_editor(tx),
            KeyCode::Char(LEADER_SUBTASKS) if !archive => self.open_subtasks(tx),
            KeyCode::Char(LEADER_TASK_REPEAT) if !archive => self.cycle_task_repeat(tx),
            KeyCode::Char('x') => self.request_delete_targets(tx),
            KeyCode::Char('c') if archive && self.archived_count() > 0 => {
                self.modal = TodoModal::ConfirmClearArchive;
            }
            _ => {}
        }
        true
    }

    pub(super) fn edit_selected_tags(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let buffer = if ids.len() == 1 {
            self.store
                .items
                .iter()
                .find(|i| i.id == ids[0])
                .map(|i| i.tags.join(", "))
                .unwrap_or_default()
        } else {
            String::new()
        };
        self.modal = TodoModal::Tags { ids, buffer };
    }

    fn delete_sidebar_entry(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        match self.current_entry() {
            SidebarEntry::Collection(name) => {
                self.modal = TodoModal::ConfirmDeleteCollection { name };
            }
            SidebarEntry::RepoCollection(_) => {
                Self::notify(tx, MSG_REPO_COLLECTION_MANAGED.to_string(), true);
            }
            _ => Self::notify(tx, MSG_ALL_ARCHIVE_LOCKED_DELETE.to_string(), true),
        }
    }

    /// `dd`: delete immediately (undoable via `u`), batch-aware.
    fn delete_targets_direct(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        if ids.len() == 1 {
            self.delete_selected(ids[0], tx);
        } else {
            self.delete_batch(&ids, tx);
        }
    }

    pub(super) fn handle_sidebar_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.select_sidebar(0);
            }
            return;
        }
        if self.pending_d {
            self.pending_d = false;
            if key.code == KeyCode::Char('d') {
                self.delete_sidebar_entry(tx);
            }
            return;
        }
        if self.space_pending {
            self.space_pending = false;
            self.handle_leader_key(key, tx, self.in_archive_view());
            return;
        }
        let entries_len = self.sidebar_entries().len();
        match key.code {
            KeyCode::Char('/') => self.open_filter(),
            KeyCode::Esc => self.clear_filter(tx),
            KeyCode::Char('j') | KeyCode::Down => {
                self.select_sidebar((self.sidebar_selected + 1).min(entries_len - 1));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.select_sidebar(self.sidebar_selected.saturating_sub(1));
            }
            KeyCode::Char('n') => {
                self.select_sidebar((self.sidebar_selected + 1).min(entries_len - 1));
            }
            KeyCode::Char('N') => {
                self.select_sidebar(self.sidebar_selected.saturating_sub(1));
            }
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => self.select_sidebar(entries_len.saturating_sub(1)),
            KeyCode::Char(' ') => self.space_pending = true,
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter | KeyCode::Tab => {
                self.focus = TodoFocus::List;
                self.space_pending = false;
            }
            KeyCode::Char('o') => {
                self.modal = TodoModal::NewCollection {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('i') => match self.current_entry() {
                SidebarEntry::Collection(name) => {
                    self.modal = TodoModal::RenameCollection {
                        buffer: name.clone(),
                        old: name,
                    };
                }
                SidebarEntry::RepoCollection(_) => {
                    Self::notify(tx, MSG_REPO_COLLECTION_MANAGED.to_string(), true);
                }
                _ => Self::notify(tx, MSG_ALL_ARCHIVE_LOCKED_RENAME.to_string(), true),
            },
            KeyCode::Char('d') => self.pending_d = true,
            KeyCode::Char('x') => self.delete_sidebar_entry(tx),
            KeyCode::Char('u') => self.undo_last(tx),
            _ => {}
        }
    }

    pub(super) fn toggle_archive_view(&mut self) {
        self.clear_multi();
        if self.in_archive_view() {
            self.select_sidebar(0);
        } else {
            let archive = self
                .sidebar_entries()
                .iter()
                .position(|entry| matches!(entry, SidebarEntry::Archive))
                .unwrap_or(0);
            self.select_sidebar(archive);
        }
        self.focus = TodoFocus::List;
        self.space_pending = false;
    }

    pub(super) fn handle_board_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.board_selected = 0;
                self.selected_subtask = None;
            }
            return;
        }
        if self.pending_d {
            self.pending_d = false;
            if key.code == KeyCode::Char('d') {
                self.delete_targets_direct(tx);
            }
            return;
        }
        if self.space_pending {
            self.space_pending = false;
            self.handle_leader_key(key, tx, false);
            return;
        }
        // Normalize a stale inline subtask cursor before dispatching.
        self.selected_subtask = self.selected_subtask_index();
        if let Some(sub_idx) = self.selected_subtask
            && self.handle_board_subtask_key(sub_idx, key, tx)
        {
            return;
        }
        let col_len = self.column_items(self.board_column).len();
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if shift && col_len > 0 {
                    let next = (self.board_selected + 1).min(col_len - 1);
                    self.shift_select_to(next, tx);
                    return;
                }
                // Enter the selected todo's subtasks first; when the todo has
                // none, move on to the next todo in the column.
                if self.selected_subtask_count() > 0 {
                    self.selected_subtask = Some(0);
                } else if col_len > 0 {
                    self.board_selected = (self.board_selected + 1).min(col_len - 1);
                    self.selected_subtask = None;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if shift && col_len > 0 {
                    self.shift_select_to(self.board_selected.saturating_sub(1), tx);
                    return;
                }
                self.board_selected = self.board_selected.saturating_sub(1);
                self.selected_subtask = None;
            }
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => {
                self.board_selected = col_len.saturating_sub(1);
                self.selected_subtask = None;
            }
            KeyCode::Char('l') | KeyCode::Right => {
                let next = (self.board_column.index() + 1).min(TodoColumn::ALL.len() - 1);
                self.switch_board_column(next);
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.switch_board_column(self.board_column.index().saturating_sub(1));
            }
            KeyCode::Char(KEY_MULTI) => self.toggle_multi_selected(tx),
            KeyCode::Char(' ') => {
                self.space_pending = true;
                let hint = if self.multi_selected.is_empty() {
                    LEADER_HINT_FULL
                } else {
                    MSG_BATCH_HINT
                };
                Self::notify(tx, hint.trim_start().to_string(), false);
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.clear_multi();
                self.selected_subtask = None;
                self.focus = TodoFocus::Sidebar;
            }
            KeyCode::Char('o') => {
                self.modal = TodoModal::New {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('i') | KeyCode::Enter => {
                if let Some(id) = self.selected_item_id()
                    && let Some(title) = self.item_title(id)
                {
                    self.modal = TodoModal::Edit { id, buffer: title };
                }
            }
            KeyCode::Char('/') => self.open_filter(),
            KeyCode::Esc => {
                if !self.multi_selected.is_empty() {
                    self.clear_multi();
                    Self::notify(tx, MSG_MULTI_CLEARED.to_string(), false);
                } else {
                    self.clear_filter(tx);
                }
            }
            KeyCode::Char('n') => {
                if col_len > 0 {
                    self.board_selected = (self.board_selected + 1).min(col_len - 1);
                    self.selected_subtask = None;
                }
            }
            KeyCode::Char('N') => {
                self.board_selected = self.board_selected.saturating_sub(1);
                self.selected_subtask = None;
            }
            KeyCode::Char('d') => self.pending_d = true,
            KeyCode::Char('x') | KeyCode::Delete => self.request_delete_targets(tx),
            KeyCode::Char('u') => self.undo_last(tx),
            _ => {}
        }
    }

    /// Number of subtasks owned by the currently selected board todo.
    fn selected_subtask_count(&self) -> usize {
        self.selected_item_id()
            .and_then(|id| self.store.items.iter().find(|i| i.id == id))
            .map(|i| i.subtasks.len())
            .unwrap_or(0)
    }

    /// Keys while an inline subtask row is focused. Returns `true` when the
    /// key was handled here; returning `false` has already cleared
    /// `selected_subtask` so the key falls through to the parent todo.
    fn handle_board_subtask_key(
        &mut self,
        sub_idx: usize,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        let col_len = self.column_items(self.board_column).len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                let len = self.selected_subtask_count();
                if sub_idx + 1 < len {
                    self.selected_subtask = Some(sub_idx + 1);
                } else if self.board_selected + 1 < col_len {
                    self.board_selected += 1;
                    self.selected_subtask = None;
                } else {
                    self.selected_subtask = Some(sub_idx);
                }
                true
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.selected_subtask = if sub_idx == 0 {
                    None
                } else {
                    Some(sub_idx - 1)
                };
                true
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some(id) = self.selected_item_id() {
                    self.toggle_subtask(id, sub_idx, tx);
                }
                true
            }
            KeyCode::Char('i') => {
                if let Some(id) = self.selected_item_id() {
                    let title = self
                        .store
                        .items
                        .iter()
                        .find(|i| i.id == id)
                        .and_then(|i| i.subtasks.get(sub_idx))
                        .map(|s| s.title.clone())
                        .unwrap_or_default();
                    self.modal = TodoModal::SubtaskInput {
                        id,
                        edit_index: Some(sub_idx),
                        insert_at: None,
                        origin: SubtaskInputOrigin::Board {
                            selected_subtask: Some(sub_idx),
                        },
                        buffer: title,
                    };
                }
                true
            }
            KeyCode::Char('o') => {
                if let Some(id) = self.selected_item_id() {
                    self.modal = TodoModal::SubtaskInput {
                        id,
                        edit_index: None,
                        insert_at: Some(sub_idx + 1),
                        origin: SubtaskInputOrigin::Board {
                            selected_subtask: Some(sub_idx),
                        },
                        buffer: String::new(),
                    };
                }
                true
            }
            KeyCode::Char('x') | KeyCode::Delete => {
                if let Some(id) = self.selected_item_id() {
                    let remaining = self.delete_subtask(id, sub_idx, tx);
                    self.selected_subtask = if remaining == 0 {
                        None
                    } else {
                        Some(sub_idx.min(remaining - 1))
                    };
                }
                true
            }
            KeyCode::Esc => {
                self.selected_subtask = None;
                true
            }
            KeyCode::Char('d') => true,
            _ => {
                self.selected_subtask = None;
                false
            }
        }
    }

    /// Switch the board column while keeping the selection index within range.
    pub(super) fn switch_board_column(&mut self, idx: usize) {
        let idx = idx.min(TodoColumn::ALL.len() - 1);
        self.board_column = TodoColumn::ALL[idx];
        let col_len = self.column_items(self.board_column).len();
        self.board_selected = self.board_selected.min(col_len.saturating_sub(1));
        self.selected_subtask = None;
        self.multi_anchor = None;
    }

    pub(super) fn handle_list_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if !self.in_archive_view() {
            return self.handle_board_key(key, tx);
        }
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.list_selected = 0;
            }
            return;
        }
        if self.pending_d {
            self.pending_d = false;
            if key.code == KeyCode::Char('d') {
                self.delete_targets_direct(tx);
            }
            return;
        }
        if self.space_pending {
            self.space_pending = false;
            self.handle_leader_key(key, tx, true);
            return;
        }
        let len = self.visible_items().len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if len > 0 {
                    self.list_selected = (self.list_selected + 1).min(len - 1);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.list_selected = self.list_selected.saturating_sub(1);
            }
            KeyCode::Char('n') => {
                if len > 0 {
                    self.list_selected = (self.list_selected + 1).min(len - 1);
                }
            }
            KeyCode::Char('N') => {
                self.list_selected = self.list_selected.saturating_sub(1);
            }
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => self.list_selected = len.saturating_sub(1),
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Tab | KeyCode::BackTab => {
                self.focus = TodoFocus::Sidebar;
                self.space_pending = false;
            }
            KeyCode::Char(' ') => self.space_pending = true,
            KeyCode::Char('o') => {
                self.modal = TodoModal::New {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('i') | KeyCode::Enter | KeyCode::Char('u') => {
                self.restore_selected(tx);
            }
            KeyCode::Char('d') => self.pending_d = true,
            KeyCode::Char('x') | KeyCode::Delete => self.request_delete_targets(tx),
            KeyCode::Char('/') => self.open_filter(),
            KeyCode::Esc => self.clear_filter(tx),
            _ => {}
        }
    }
}
