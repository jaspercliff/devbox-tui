use super::*;

impl TodoModule {
    pub(crate) fn in_archive_view(&self) -> bool {
        matches!(self.current_entry(), SidebarEntry::Archive)
    }

    /// True when the right-hand side is rendered as the three-column status board
    /// (All and custom collections). The archive stays a flat list.
    pub fn is_board(&self) -> bool {
        !self.in_archive_view()
    }

    /// Push a snapshot onto the undo stack, trimming by both count and total
    /// serialized size so huge stores cannot keep 30 multi-megabyte copies.
    pub(crate) fn push_undo_snapshot(&mut self, snapshot: TodoStore) {
        let size = serde_json::to_vec(&snapshot).map(|v| v.len()).unwrap_or(0);
        self.undo.push(snapshot);
        self.undo_sizes.push(size);
        self.undo_bytes = self.undo_bytes.saturating_add(size);
        while self.undo.len() > UNDO_LIMIT
            || (self.undo_bytes > UNDO_MAX_BYTES && self.undo.len() > 1)
        {
            self.undo.remove(0);
            let removed = self.undo_sizes.remove(0);
            self.undo_bytes = self.undo_bytes.saturating_sub(removed);
        }
    }

    /// Snapshot the store so `u` can undo the next mutation (multi-step stack).
    pub(crate) fn record_undo(&mut self) {
        let snapshot = self.store.clone();
        self.push_undo_snapshot(snapshot);
    }

    /// Restore the most recent snapshot (`u`).
    pub(crate) fn undo_last(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(previous) = self.undo.pop() else {
            Self::notify(tx, MSG_NO_UNDO.to_string(), true);
            return;
        };
        if let Some(size) = self.undo_sizes.pop() {
            self.undo_bytes = self.undo_bytes.saturating_sub(size);
        }
        self.store = previous;
        self.clear_multi();
        self.drag = None;
        self.selected_subtask = None;
        self.modal = TodoModal::None;
        self.persist();
        Self::notify(tx, MSG_UNDO_DONE.to_string(), false);
    }

    /// Items targeted by a direct action key: multi-selection if any, else the
    /// currently selected todo.
    pub(crate) fn target_ids(&self) -> Vec<u64> {
        let ids: Vec<u64> = self
            .multi_selected
            .iter()
            .copied()
            .filter(|id| self.store.items.iter().any(|i| i.id == *id))
            .collect();
        if !ids.is_empty() {
            return ids;
        }
        self.selected_item_id().into_iter().collect()
    }

    pub(crate) fn is_multi_selected(&self, id: u64) -> bool {
        self.multi_selected.contains(&id)
    }

    pub(crate) fn prune_multi(&mut self) {
        self.multi_selected
            .retain(|id| self.store.items.iter().any(|i| i.id == *id));
    }

    pub(crate) fn clear_multi(&mut self) {
        self.multi_selected.clear();
        self.multi_anchor = None;
    }

    /// Select every todo in the active board column (`S`).
    pub(crate) fn select_all_in_column(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.multi_anchor = Some(0);
        let ids: Vec<u64> = self
            .column_items(self.board_column)
            .into_iter()
            .filter(|item| !item.is_archived())
            .map(|item| item.id)
            .collect();
        for id in ids {
            if !self.multi_selected.contains(&id) {
                self.multi_selected.push(id);
            }
        }
        Self::notify(
            tx,
            format!(
                "{MSG_MULTI_SELECTED_PREFIX}{}{MSG_MULTI_SELECTED_SUFFIX}",
                self.multi_selected.len()
            ),
            false,
        );
    }

    /// Extend the multi-selection from `multi_anchor` to `row` (Shift+Up/Down).
    pub(crate) fn shift_select_to(&mut self, row: usize, tx: &mpsc::UnboundedSender<Action>) {
        let anchor = self.multi_anchor.unwrap_or(self.board_selected);
        self.multi_anchor = Some(anchor);
        let items = self.column_items(self.board_column);
        if items.is_empty() {
            return;
        }
        let row = row.min(items.len() - 1);
        let (lo, hi) = (anchor.min(row), anchor.max(row));
        let ids: Vec<u64> = items
            .iter()
            .skip(lo)
            .take(hi - lo + 1)
            .filter(|item| !item.is_archived())
            .map(|item| item.id)
            .collect();
        for id in ids {
            if !self.multi_selected.contains(&id) {
                self.multi_selected.push(id);
            }
        }
        self.board_selected = row;
        self.selected_subtask = None;
        Self::notify(
            tx,
            format!(
                "{MSG_MULTI_SELECTED_PREFIX}{}{MSG_MULTI_SELECTED_SUFFIX}",
                self.multi_selected.len()
            ),
            false,
        );
    }

    /// Toggle the selected todo in the multi-selection set (`v`).
    pub(crate) fn toggle_multi_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        };
        if let Some(pos) = self.multi_selected.iter().position(|x| *x == id) {
            self.multi_selected.remove(pos);
        } else {
            self.multi_anchor = Some(self.board_selected);
            self.multi_selected.push(id);
            if let Some(item) = self.store.items.iter().find(|i| i.id == id)
                && item.is_archived()
            {
                self.multi_selected.retain(|x| *x != id);
                Self::notify(tx, MSG_BATCH_SELECT_ARCHIVED_DENIED.to_string(), true);
                return;
            }
        }
        if self.multi_selected.is_empty() {
            Self::notify(tx, MSG_MULTI_CLEARED.to_string(), false);
        } else {
            Self::notify(
                tx,
                format!(
                    "{MSG_MULTI_SELECTED_PREFIX}{}{MSG_MULTI_SELECTED_SUFFIX}",
                    self.multi_selected.len()
                ),
                false,
            );
        }
    }

    /// Items shown in column `col` for the current sidebar entry, ordered by
    /// the active read-only sort view (manual order is preserved as the tie
    /// breaker and for [`BoardSort::Manual`]).
    pub fn column_items(&self, col: TodoColumn) -> Vec<&TodoItem> {
        let mut items: Vec<&TodoItem> = self
            .visible_items()
            .into_iter()
            .filter(|i| i.status == col.status())
            .collect();
        match self.board_sort {
            BoardSort::Manual => {}
            BoardSort::Priority => {
                items.sort_by_key(|i| match i.priority {
                    Some(Priority::High) => 0u8,
                    Some(Priority::Medium) => 1,
                    Some(Priority::Low) => 2,
                    None => 3,
                });
            }
            BoardSort::Due => {
                items.sort_by_key(|i| {
                    i.due_at
                        .as_deref()
                        .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok())
                        .map_or((1u8, NaiveDate::MAX), |d| (0, d))
                });
            }
            BoardSort::Created => {
                items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            }
        }
        items
    }

    /// Index of the selected item in [`Self::visible_items`] (board mode maps via column).
    pub(crate) fn selected_visible_index(&self) -> Option<usize> {
        let items = self.visible_items();
        if self.in_archive_view() {
            return (!items.is_empty()).then(|| self.list_selected.min(items.len() - 1));
        }
        // Resolve through the rendered (possibly sorted) column so selection
        // stays on the same todo while a read-only sort view is active.
        let selected_id = self
            .column_items(self.board_column)
            .get(self.board_selected)
            .map(|item| item.id)?;
        items.iter().position(|item| item.id == selected_id)
    }

    pub(crate) fn clamp_selections(&mut self) {
        let entries_len = self.sidebar_entries().len();
        if entries_len == 0 {
            self.sidebar_selected = 0;
        } else {
            self.sidebar_selected = self.sidebar_selected.min(entries_len - 1);
        }
        let len = self.visible_items().len();
        if len == 0 {
            self.list_selected = 0;
        } else {
            self.list_selected = self.list_selected.min(len - 1);
        }
        let col_len = self.column_items(self.board_column).len();
        if col_len == 0 {
            self.board_selected = 0;
        } else {
            self.board_selected = self.board_selected.min(col_len - 1);
        }
        // The inline subtask cursor only stays valid while the selected todo
        // still owns that subtask.
        self.selected_subtask = self.selected_subtask_index();
    }

    /// Validated subtask row index currently focused under the selected board
    /// todo; `None` when the todo itself is selected or the index is stale.
    pub(crate) fn selected_subtask_index(&self) -> Option<usize> {
        let idx = self.selected_subtask?;
        let id = self.selected_item_id()?;
        self.store
            .items
            .iter()
            .find(|i| i.id == id)
            .is_some_and(|item| idx < item.subtasks.len())
            .then_some(idx)
    }

    /// Mark the store dirty for a debounced disk flush (see `flush_persist`).
    /// Rapid edits in the same debounce window coalesce into one atomic write.
    pub(crate) fn persist(&mut self) {
        self.clamp_selections();
        if self.read_only || self.path.is_none() {
            return;
        }
        self.persist_dirty = true;
        if self.persist_since.is_none() {
            self.persist_since = Some(Instant::now());
        }
    }

    /// True when a dirty store has waited at least the debounce interval.
    pub(crate) fn persist_debounce_elapsed(&self) -> bool {
        self.persist_since.is_some_and(|since| {
            since.elapsed() >= std::time::Duration::from_millis(MSG_PERSIST_DEBOUNCE_MS)
        })
    }

    /// Atomically write pending changes to disk now. Returns `true` on success
    /// (or when nothing was pending / persistence is disabled).
    pub(crate) fn flush_persist(&mut self) -> bool {
        if self.read_only {
            self.persist_dirty = false;
            self.persist_since = None;
            return true;
        }
        if !self.persist_dirty {
            return true;
        }
        self.persist_dirty = false;
        self.persist_since = None;
        let Some(path) = self.path.clone() else {
            return true;
        };
        match save_to_checked(&path, &self.store) {
            Ok(()) => {
                self.save_error = None;
                true
            }
            Err(err) => {
                self.save_error = Some(format!("{MSG_SAVE_FAILED_PREFIX}{err}"));
                false
            }
        }
    }

    /// Choose the first non-empty board column as the active one (Todo first).
    pub(crate) fn sync_board_to_visible(&mut self) {
        self.list_selected = 0;
        self.board_selected = 0;
        self.selected_subtask = None;
        self.board_column = TodoColumn::ALL
            .into_iter()
            .find(|col| !self.column_items(*col).is_empty())
            .unwrap_or(TodoColumn::Todo);
        self.clamp_selections();
    }

    /// Keep the current selection on the same item when the visible set
    /// changes (filter typed / cleared); fall back to the first non-empty
    /// column when the selected item is filtered out.
    pub(crate) fn preserve_selection_after_visible_change(&mut self, selected_id: Option<u64>) {
        if let Some(id) = selected_id
            && let Some(item) = self.store.items.iter().find(|i| i.id == id)
        {
            if self.in_archive_view() {
                if let Some(pos) = self.visible_items().iter().position(|i| i.id == id) {
                    self.list_selected = pos;
                    self.selected_subtask = None;
                    return;
                }
            } else {
                let col = TodoColumn::from_status(item.status);
                if let Some(pos) = self.column_items(col).iter().position(|i| i.id == id) {
                    self.board_column = col;
                    self.board_selected = pos;
                    self.selected_subtask = self.selected_subtask_index();
                    return;
                }
            }
        }
        self.sync_board_to_visible();
    }

    pub(crate) fn select_sidebar(&mut self, idx: usize) {
        let len = self.sidebar_entries().len();
        self.sidebar_selected = idx.min(len.saturating_sub(1));
        self.clear_multi();
        self.selected_subtask = None;
        self.sync_board_to_visible();
    }

    pub(crate) fn selected_item_id(&self) -> Option<u64> {
        self.selected_visible_index()
            .and_then(|idx| self.visible_items().get(idx).map(|i| i.id))
    }
}
