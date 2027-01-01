use super::*;

impl TodoModule {
    pub(crate) fn reminder_option_count(has_reminder: bool) -> usize {
        REMINDER_CLEAR + usize::from(has_reminder)
    }

    pub(crate) fn open_reminder_picker(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.in_archive_view() {
            Self::notify(tx, MSG_ARCHIVED_REMINDER_DENIED.to_string(), true);
            return;
        }
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_ITEMS_IN_LIST.to_string(), true);
            return;
        };
        self.modal = TodoModal::ReminderPicker { id, selected: 0 };
    }

    pub(crate) fn open_snooze_picker(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        };
        let has_reminder = self
            .store
            .items
            .iter()
            .find(|i| i.id == id)
            .is_some_and(|i| i.remind_at.is_some());
        if !has_reminder {
            Self::notify(tx, MSG_REMINDER_NONE.to_string(), true);
            return;
        }
        self.modal = TodoModal::SnoozePicker { id, selected: 0 };
    }

    /// Open the collection picker for the targeted todo(s).
    pub(crate) fn open_move_picker(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.modal = TodoModal::MovePicker { ids, selected: 0 };
    }

    /// Collection targets offered by the move picker: `None` (uncategorized)
    /// followed by user collections, repository collections and their nested
    /// sub-collections.
    pub(crate) fn move_targets(&self) -> Vec<Option<String>> {
        let mut targets: Vec<Option<String>> = vec![None];
        targets.extend(self.store.collections.iter().cloned().map(Some));
        for repo in &self.store.repo_collections {
            targets.push(Some(repo.clone()));
            if let Some(names) = self.store.repo_sub_collections.get(repo) {
                targets.extend(names.iter().cloned().map(Some));
            }
        }
        targets
    }

    /// Open the due-date picker for the targeted todo(s).
    pub(crate) fn open_due_picker(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.modal = TodoModal::DuePicker { ids, selected: 0 };
    }

    /// Open the notes editor for the selected todo.
    pub(crate) fn open_notes_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        };
        let buffer = self
            .store
            .items
            .iter()
            .find(|i| i.id == id)
            .and_then(|i| i.notes.clone())
            .unwrap_or_default();
        self.modal = TodoModal::Notes { id, buffer };
    }

    /// Open the subtask manager for the selected todo.
    pub(crate) fn open_subtasks(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        };
        self.modal = TodoModal::Subtasks { id, selected: 0 };
    }

    /// Open the read-only detail modal for the selected todo.
    pub(crate) fn open_detail(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        };
        self.modal = TodoModal::Detail { id, scroll: 0 };
    }

    pub(crate) fn open_import_markdown(&mut self) {
        self.modal = TodoModal::ImportMarkdown {
            buffer: String::new(),
        };
    }

    pub(crate) fn open_export_markdown(&mut self) {
        self.modal = TodoModal::ExportMarkdown {
            buffer: "todos.md".to_string(),
        };
    }
}
