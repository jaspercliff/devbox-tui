use super::*;

impl TodoModule {
    /// Move the targeted todo(s) into `collection` (`None` = uncategorized).
    pub(crate) fn move_targets_to_collection(
        &mut self,
        ids: &[u64],
        target: Option<&str>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let snapshot = self.store.clone();
        let mut moved = 0usize;
        let mut first_title: Option<String> = None;
        for item in &mut self.store.items {
            if ids.contains(&item.id) && item.collection.as_deref() != target {
                item.collection = target.map(str::to_string);
                moved += 1;
                if first_title.is_none() {
                    first_title = Some(item.title.clone());
                }
            }
        }
        if moved == 0 {
            Self::notify(tx, MSG_MOVE_ALREADY_THERE.to_string(), false);
            return;
        }
        self.push_undo_snapshot(snapshot);
        if let Some(name) = target {
            self.store.last_collection = Some(name.to_string());
        }
        self.clear_multi();
        self.persist();
        // Keep the board selection valid if items left the current collection.
        self.sync_board_to_visible();
        let target_label = target.unwrap_or(MSG_MOVE_UNCATEGORIZED);
        let message = if moved == 1 {
            format!(
                "{MSG_MOVE_SINGLE_PREFIX}{}{MSG_MOVE_SINGLE_MIDDLE}{target_label}'",
                first_title.unwrap_or_default()
            )
        } else {
            format!("{MSG_MOVE_BATCH_PREFIX}{moved}{MSG_MOVE_BATCH_MIDDLE}{target_label}")
        };
        Self::notify(tx, message, false);
    }

    /// Cycle priority for the targeted todo(s).
    pub(crate) fn cycle_priority_targets(
        &mut self,
        ids: &[u64],
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let mut first_result = None;
        let mut changed = 0usize;
        let snapshot = self.store.clone();
        for item in &mut self.store.items {
            if !ids.contains(&item.id) {
                continue;
            }
            item.priority = Priority::next(item.priority);
            changed += 1;
            if first_result.is_none() {
                first_result = Some(item.priority);
            }
        }
        if changed == 0 {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.push_undo_snapshot(snapshot);
        self.persist();
        let label = first_result
            .flatten()
            .map(Priority::label)
            .unwrap_or(PRIORITY_NONE_LABEL);
        let message = if changed == 1 {
            format!("{MSG_PRIORITY_PREFIX}{label}")
        } else {
            format!(
                "{MSG_PRIORITY_PREFIX}{MSG_PRIORITY_BATCH_PREFIX}{changed}{MSG_PRIORITY_BATCH_SUFFIX}{label}）"
            )
        };
        Self::notify(tx, message, false);
    }

    pub(crate) fn set_priority_targets(
        &mut self,
        ids: &[u64],
        priority: Option<Priority>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let snapshot = self.store.clone();
        let mut changed = 0usize;
        for item in &mut self.store.items {
            if ids.contains(&item.id) && item.priority != priority {
                item.priority = priority;
                changed += 1;
            }
        }
        if changed == 0 {
            return;
        }
        self.push_undo_snapshot(snapshot);
        self.persist();
        Self::notify(
            tx,
            format!(
                "{MSG_PRIORITY_PREFIX}{}",
                priority.map(Priority::label).unwrap_or(PRIORITY_NONE_LABEL)
            ),
            false,
        );
    }

    /// Set or clear the due date for the targeted todo(s).
    pub(crate) fn set_due_targets(
        &mut self,
        ids: &[u64],
        due: Option<NaiveDate>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let value = due.map(format_due);
        let snapshot = self.store.clone();
        let mut changed = 0usize;
        for item in &mut self.store.items {
            if ids.contains(&item.id) && item.due_at != value {
                item.due_at = value.clone();
                changed += 1;
            }
        }
        if changed == 0 {
            return;
        }
        self.push_undo_snapshot(snapshot);
        self.persist();
        let message = match &value {
            Some(date) => format!("{MSG_DUE_PREFIX}{date}"),
            None => MSG_DUE_CLEARED.to_string(),
        };
        Self::notify(tx, message, false);
    }

    /// Save notes for one todo; empty input clears them.
    pub(crate) fn set_notes(&mut self, id: u64, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let value = {
            let trimmed = raw.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        };
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        if self.store.items[index].notes == value {
            return;
        }
        self.record_undo();
        self.store.items[index].notes = value;
        self.persist();
        let message = if self.store.items[index].notes.is_some() {
            MSG_NOTES_SAVED
        } else {
            MSG_NOTES_CLEARED
        };
        Self::notify(tx, message.to_string(), false);
    }

    /// Add a subtask or rename an existing one, then return to the list.
    /// Save a subtask edit or insertion. `insert_at` is the target subtask
    /// index for new rows (`None` appends). Returns the resulting subtask index
    /// (so the caller can keep the saved row selected), or `None` on failure.
    pub(crate) fn save_subtask(
        &mut self,
        id: u64,
        edit_index: Option<usize>,
        insert_at: Option<usize>,
        raw: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> Option<usize> {
        let title = raw.trim().to_string();
        if title.is_empty() {
            Self::notify(tx, MSG_SUBTASK_TITLE_EMPTY.to_string(), true);
            return None;
        }
        let index = self.store.items.iter().position(|i| i.id == id)?;
        match edit_index {
            Some(sub_idx) => {
                if sub_idx >= self.store.items[index].subtasks.len() {
                    return None;
                }
                if self.store.items[index].subtasks[sub_idx].title == title {
                    return Some(sub_idx);
                }
                self.record_undo();
                self.store.items[index].subtasks[sub_idx].title = title;
                self.persist();
                Self::notify(tx, MSG_SUBTASK_UPDATED.to_string(), false);
                Some(sub_idx)
            }
            None => {
                let len = self.store.items[index].subtasks.len();
                let position = insert_at.map(|at| at.min(len)).unwrap_or(len);
                self.record_undo();
                self.store.items[index]
                    .subtasks
                    .insert(position, Subtask { title, done: false });
                self.persist();
                Self::notify(tx, MSG_SUBTASK_ADDED.to_string(), false);
                Some(position)
            }
        }
    }

    /// True when `item` has at least one subtask and all of them are done.
    pub(in crate::modules::todo::logic) fn all_subtasks_done(item: &TodoItem) -> bool {
        !item.subtasks.is_empty() && item.subtasks.iter().all(|s| s.done)
    }

    /// Unified parent/subtask status synchronization. `was_all_done` captures
    /// the state before the subtask edit so a parent manually completed while
    /// some subtasks were unchecked is not reopened by unticking one of them.
    /// Returns `(new_status, next_repeat_title)` when the parent changed.
    pub(crate) fn sync_parent_from_subtasks(
        &mut self,
        id: u64,
        was_all_done: bool,
    ) -> Option<(TodoStatus, Option<String>)> {
        let index = self.store.items.iter().position(|i| i.id == id)?;
        let item = &self.store.items[index];
        if item.is_archived() || item.subtasks.is_empty() {
            return None;
        }
        let all_done = Self::all_subtasks_done(item);
        let target = if all_done && item.status != TodoStatus::Done {
            Some(TodoStatus::Done)
        } else if was_all_done && !all_done && item.status == TodoStatus::Done {
            Some(TodoStatus::InProgress)
        } else {
            None
        }?;
        let (_, spawned) = self.apply_status_change(id, target);
        if !self.in_archive_view() {
            self.follow_board_item(id);
        }
        Some((target, spawned))
    }

    pub(crate) fn toggle_subtask(
        &mut self,
        id: u64,
        sub_idx: usize,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        if sub_idx >= self.store.items[index].subtasks.len() {
            return;
        }
        let was_all_done = Self::all_subtasks_done(&self.store.items[index]);
        self.record_undo();
        let done = !self.store.items[index].subtasks[sub_idx].done;
        self.store.items[index].subtasks[sub_idx].done = done;
        let title = self.store.items[index].title.clone();
        let mut message = format!(
            "{}{MSG_SUBTASK_STATUS_PREFIX}{title}{MSG_ARROW}{}",
            if done {
                MSG_DONE_LABEL
            } else {
                MSG_UNDONE_LABEL
            },
            if done {
                STATUS_DONE_ICON
            } else {
                STATUS_TODO_ICON
            }
        );
        if let Some((status, spawned)) = self.sync_parent_from_subtasks(id, was_all_done) {
            if status == TodoStatus::Done {
                message.push_str(MSG_SUBTASKS_ALL_DONE_SUFFIX);
            } else {
                message.push_str(MSG_SUBTASK_REOPENED_SUFFIX);
            }
            if let Some(next) = spawned {
                message.push_str(&format!(
                    "{MSG_REPEAT_NEXT_CREATED_PREFIX}{next}{MSG_REPEAT_NEXT_CREATED_SUFFIX}"
                ));
            }
        }
        self.persist();
        Self::notify(tx, message, false);
    }

    /// Toggle a todo between Done and InProgress (used by the `own` row of the
    /// subtask manager). Normal Done transitions also spawn the next repeat.
    pub(crate) fn toggle_parent_status(&mut self, id: u64, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.store.items.iter().find(|i| i.id == id) else {
            return;
        };
        let title = item.title.clone();
        let next = if item.status == TodoStatus::Done {
            TodoStatus::InProgress
        } else {
            TodoStatus::Done
        };
        self.record_undo();
        let (_, spawned) = self.apply_status_change(id, next);
        if !self.in_archive_view() {
            self.follow_board_item(id);
        }
        let mut message = format!("'{title}' → {}", next.label());
        if let Some(spawned) = spawned {
            message.push_str(&format!(
                "{MSG_REPEAT_NEXT_CREATED_PREFIX}{spawned}{MSG_REPEAT_NEXT_CREATED_SUFFIX}"
            ));
        }
        self.persist();
        Self::notify(tx, message, false);
    }

    /// Delete one subtask; re-syncs the parent status and returns the updated
    /// subtask count.
    pub(crate) fn delete_subtask(
        &mut self,
        id: u64,
        sub_idx: usize,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> usize {
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return 0;
        };
        if sub_idx >= self.store.items[index].subtasks.len() {
            return self.store.items[index].subtasks.len();
        }
        let was_all_done = Self::all_subtasks_done(&self.store.items[index]);
        self.record_undo();
        self.store.items[index].subtasks.remove(sub_idx);
        let remaining = self.store.items[index].subtasks.len();
        let mut message = MSG_SUBTASK_DELETED.to_string();
        if let Some((status, spawned)) = self.sync_parent_from_subtasks(id, was_all_done) {
            if status == TodoStatus::Done {
                message.push_str(MSG_SUBTASKS_ALL_DONE_SUFFIX);
            } else {
                message.push_str(MSG_SUBTASK_REOPENED_SUFFIX);
            }
            if let Some(next) = spawned {
                message.push_str(&format!(
                    "{MSG_REPEAT_NEXT_CREATED_PREFIX}{next}{MSG_REPEAT_NEXT_CREATED_SUFFIX}"
                ));
            }
        }
        self.persist();
        Self::notify(tx, message, false);
        remaining
    }

    /// Fold/unfold inline subtasks of the selected todo (`F`).
    pub(crate) fn toggle_collapse_current(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        };
        let collapsed = if let Some(pos) = self.collapsed_todos.iter().position(|x| *x == id) {
            self.collapsed_todos.remove(pos);
            false
        } else {
            self.collapsed_todos.push(id);
            self.selected_subtask = None;
            true
        };
        Self::notify(
            tx,
            if collapsed {
                MSG_SUBTASKS_COLLAPSED
            } else {
                MSG_SUBTASKS_EXPANDED
            }
            .to_string(),
            false,
        );
    }
}
