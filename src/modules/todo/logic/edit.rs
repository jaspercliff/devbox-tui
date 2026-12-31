use std::time::Instant;

use chrono::{Datelike, NaiveDate};

use super::super::constants::*;
use super::super::*;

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

    /// Clear filters and jump sidebar / list / board selection to `id`.
    pub fn select_item(&mut self, id: u64) {
        let Some(item) = self.store.items.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        // Reveal a sub-collection hidden under a collapsed repository before
        // resolving the sidebar selection.
        let hidden_repo = item
            .collection
            .as_deref()
            .and_then(|name| self.sub_collection_repo(name))
            .map(str::to_string);
        if let Some(repo) = hidden_repo {
            self.expand_repo(&repo);
        }
        self.filter.clear();
        self.tag_filter = None;
        self.clear_multi();
        self.selected_subtask = None;
        let entries = self.sidebar_entries();
        let target_key = if item.is_archived() {
            SidebarEntry::Archive.key()
        } else {
            item.collection
                .as_deref()
                .and_then(|name| entries.iter().find(|e| e.collection_name() == Some(name)))
                .map(SidebarEntry::key)
                .unwrap_or_else(|| SidebarEntry::All.key())
        };
        self.sidebar_selected = entries
            .iter()
            .position(|e| e.key() == target_key)
            .unwrap_or(0);
        self.focus = TodoFocus::List;
        self.list_selected = self
            .visible_items()
            .iter()
            .position(|i| i.id == id)
            .unwrap_or(0);
        self.board_column = TodoColumn::from_status(item.status);
        self.board_selected = self
            .column_items(self.board_column)
            .iter()
            .position(|i| i.id == id)
            .unwrap_or(0);
        self.clamp_selections();
    }

    /// Keep the board selection on `id` after a status change.
    pub(crate) fn follow_board_item(&mut self, id: u64) {
        let Some(item) = self.store.items.iter().find(|i| i.id == id) else {
            return;
        };
        let col = TodoColumn::from_status(item.status);
        self.board_column = col;
        self.board_selected = self
            .column_items(col)
            .iter()
            .position(|i| i.id == id)
            .unwrap_or(0);
        self.selected_subtask = None;
    }

    /// Move the targeted todo(s) one column left (`dir = -1`) or right (`dir = 1`).
    pub(crate) fn move_selected(&mut self, dir: i32, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_ITEMS_IN_COLUMN.to_string(), true);
            return;
        }
        let mut plans: Vec<(u64, TodoStatus)> = Vec::new();
        for id in &ids {
            let Some(item) = self.store.items.iter().find(|i| i.id == *id) else {
                continue;
            };
            let current = item.status;
            let target_idx = (current.index() as i32 + dir).clamp(0, 2) as usize;
            if target_idx != current.index() {
                plans.push((*id, TodoStatus::ALL[target_idx]));
            }
        }
        if plans.is_empty() {
            Self::notify(tx, MSG_ALREADY_EDGE_COLUMN.to_string(), true);
            return;
        }
        self.record_undo();
        let mut moved = Vec::new();
        let mut spawned = Vec::new();
        for (id, status) in plans {
            let (title, next) = self.apply_status_change(id, status);
            if let Some(title) = title {
                moved.push((id, title, status));
            }
            if let Some(title) = next {
                spawned.push(title);
            }
        }
        self.persist();
        if let Some((id, title, status)) = moved.first()
            && moved.len() == 1
        {
            self.follow_board_item(*id);
            let mut message = format!("'{title}' → {}", status.label());
            if let Some(next) = spawned.first() {
                message.push_str(&format!(
                    "{MSG_REPEAT_NEXT_CREATED_PREFIX}{next}{MSG_REPEAT_NEXT_CREATED_SUFFIX}"
                ));
            }
            Self::notify(tx, message, false);
        } else if let Some((_, _, status)) = moved.first() {
            let mut message = format!(
                "{MSG_MOVED_ITEMS_PREFIX}{}{MSG_MOVED_ITEMS_MID}{}",
                moved.len(),
                status.label()
            );
            if let Some(next) = spawned.first() {
                message.push_str(&format!(
                    "{MSG_REPEAT_NEXT_CREATED_PREFIX}{next}{MSG_REPEAT_NEXT_CREATED_SUFFIX}"
                ));
            }
            Self::notify(tx, message, false);
        }
        if self.multi_selected.len() > 1 {
            self.clear_multi();
        }
    }

    pub(crate) fn item_title(&self, id: u64) -> Option<String> {
        self.store
            .items
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.title.clone())
    }

    /// Extract inline `#tag` tokens from a todo title.
    pub(crate) fn split_title_and_tags(raw: &str) -> (String, Vec<String>) {
        let mut title = String::new();
        let mut tags: Vec<String> = Vec::new();
        for token in raw.split_whitespace() {
            if let Some(tag) = token.strip_prefix('#')
                && tag
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                && !tag.is_empty()
            {
                let tag = tag.to_string();
                if !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    tags.push(tag);
                }
            } else {
                if !title.is_empty() {
                    title.push(' ');
                }
                title.push_str(token);
            }
        }
        (title.trim().to_string(), tags)
    }

    pub(crate) fn parse_tags(raw: &str) -> Vec<String> {
        let mut tags: Vec<String> = Vec::new();
        for part in raw.split([',', ' ', '，']) {
            let tag = part.trim().trim_start_matches('#').trim();
            if !tag.is_empty() && !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                tags.push(tag.to_string());
            }
        }
        tags
    }

    pub(crate) fn set_tags(&mut self, id: u64, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let tags = Self::parse_tags(raw);
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        if self.store.items[index].tags == tags {
            return;
        }
        self.record_undo();
        self.store.items[index].tags = tags.clone();
        self.persist();
        let display = if tags.is_empty() {
            TAG_EMPTY_LABEL.to_string()
        } else {
            tags.iter()
                .map(|t| format!("#{t}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        Self::notify(tx, format!("{MSG_TAGS_UPDATED_PREFIX}{display}"), false);
    }

    /// Add tags to every target without removing existing ones (batch edit).
    pub(crate) fn add_tags_to_targets(
        &mut self,
        ids: &[u64],
        raw: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if ids.len() == 1 {
            self.set_tags(ids[0], raw, tx);
            return;
        }
        let new_tags = Self::parse_tags(raw);
        if new_tags.is_empty() {
            Self::notify(tx, MSG_TAGS_BATCH_EMPTY.to_string(), true);
            return;
        }
        let mut changed = 0usize;
        let snapshot = self.store.clone();
        for item in &mut self.store.items {
            if !ids.contains(&item.id) {
                continue;
            }
            let before = item.tags.len();
            for tag in &new_tags {
                if !item.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    item.tags.push(tag.clone());
                }
            }
            if item.tags.len() != before {
                changed += 1;
            }
        }
        if changed == 0 {
            Self::notify(tx, MSG_TAGS_UNCHANGED.to_string(), false);
            return;
        }
        self.push_undo_snapshot(snapshot);
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_TAGS_BATCH_PREFIX}{changed}{MSG_TAGS_BATCH_SUFFIX}"),
            false,
        );
    }

    pub(crate) fn notify(tx: &mpsc::UnboundedSender<Action>, message: String, is_error: bool) {
        let _ = tx.send(Action::Notify { message, is_error });
    }

    pub(crate) fn is_reserved_collection_name(name: &str) -> bool {
        name.eq_ignore_ascii_case(SIDEBAR_ALL_KEY) || name == SIDEBAR_ARCHIVE_LABEL
    }

    /// Collection a new todo should belong to: current collection, or the last
    /// used collection when adding from `All`.
    pub(crate) fn default_new_collection(&self) -> Option<String> {
        if let Some(name) = self.current_entry().collection_name() {
            return Some(name.to_string());
        }
        let last = self.store.last_collection.as_deref()?;
        self.collection_exists(last).then(|| last.to_string())
    }

    pub(crate) fn add_todo(&mut self, title: String, tx: &mpsc::UnboundedSender<Action>) {
        let (title, tags) = Self::split_title_and_tags(&title);
        if title.is_empty() {
            Self::notify(tx, MSG_TITLE_EMPTY.to_string(), true);
            return;
        }
        self.record_undo();
        let collection = self.default_new_collection();
        if let Some(name) = &collection {
            self.store.last_collection = Some(name.clone());
        }
        let was_archive = self.in_archive_view();
        let id = self.store.next_id.max(1);
        self.store.next_id = id + 1;
        self.store.items.push(TodoItem {
            id,
            title: title.clone(),
            status: TodoStatus::Todo,
            tags,
            created_at: now_stamp(),
            completed_at: None,
            archived_at: None,
            collection: collection.clone(),
            remind_at: None,
            remind_fired: false,
            remind_repeat: None,
            priority: None,
            due_at: None,
            notes: None,
            subtasks: Vec::new(),
            branch: None,
            task_repeat: None,
            repeat_until: None,
            repeat_times: None,
            remind_anchor_day: None,
            due_anchor_day: None,
        });
        if was_archive {
            // Archive view has no "new" items; show the item in All instead.
            self.sidebar_selected = 0;
        }
        if self.in_archive_view() {
            self.list_selected = self
                .visible_items()
                .iter()
                .position(|i| i.id == id)
                .unwrap_or(0);
        } else {
            // Visible in the "未开始" column; select it there.
            self.board_column = TodoColumn::Todo;
            self.board_selected = self
                .column_items(TodoColumn::Todo)
                .iter()
                .position(|i| i.id == id)
                .unwrap_or(0);
        }
        self.persist();
        let suffix = collection
            .map(|name| {
                format!("{MSG_NEW_IN_COLLECTION_PREFIX}{name}{MSG_NEW_IN_COLLECTION_SUFFIX}")
            })
            .unwrap_or_default();
        Self::notify(
            tx,
            format!("{MSG_CREATED_TODO_PREFIX}{title}'{suffix}"),
            false,
        );
    }

    pub(crate) fn rename_todo(
        &mut self,
        id: u64,
        title: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let (title, new_tags) = Self::split_title_and_tags(&title);
        if title.is_empty() {
            Self::notify(tx, MSG_TITLE_EMPTY.to_string(), true);
            return;
        }
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        let mut tags = self.store.items[index].tags.clone();
        for tag in new_tags {
            if !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                tags.push(tag);
            }
        }
        if self.store.items[index].title == title && self.store.items[index].tags == tags {
            return;
        }
        self.record_undo();
        self.store.items[index].title = title.clone();
        self.store.items[index].tags = tags;
        self.persist();
        Self::notify(tx, format!("{MSG_UPDATED_TODO_PREFIX}{title}'"), false);
    }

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
    fn all_subtasks_done(item: &TodoItem) -> bool {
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

    /// Move one subtask up (`dir = -1`) or down (`dir = 1`), returning the new
    /// index so the inline cursor can follow it.
    pub(crate) fn move_subtask(
        &mut self,
        id: u64,
        from: usize,
        dir: isize,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> Option<usize> {
        let index = self.store.items.iter().position(|i| i.id == id)?;
        let len = self.store.items[index].subtasks.len();
        let to = (from as isize + dir).clamp(0, len.saturating_sub(1) as isize) as usize;
        self.reorder_subtask(id, from, to, tx)
    }

    /// Reorder one subtask to `to` within its parent.
    pub(crate) fn reorder_subtask(
        &mut self,
        id: u64,
        from: usize,
        to: usize,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> Option<usize> {
        let index = self.store.items.iter().position(|i| i.id == id)?;
        let len = self.store.items[index].subtasks.len();
        if from >= len || to >= len || from == to {
            return Some(from.min(len.saturating_sub(1)));
        }
        self.record_undo();
        let subtask = self.store.items[index].subtasks.remove(from);
        self.store.items[index].subtasks.insert(to, subtask);
        self.persist();
        Self::notify(tx, MSG_SUBTASK_MOVED.to_string(), false);
        Some(to)
    }

    /// Turn one subtask into an independent todo sharing the parent's metadata.
    /// Returns the new todo's id.
    pub(crate) fn promote_subtask(
        &mut self,
        id: u64,
        sub_idx: usize,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> Option<u64> {
        let index = self.store.items.iter().position(|i| i.id == id)?;
        if sub_idx >= self.store.items[index].subtasks.len() {
            return None;
        }
        let was_all_done = Self::all_subtasks_done(&self.store.items[index]);
        self.record_undo();
        let (title, done, tags, collection, priority, due_at, due_anchor_day) = {
            let parent = &mut self.store.items[index];
            let subtask = parent.subtasks.remove(sub_idx);
            let due_anchor_day = parent
                .due_at
                .as_deref()
                .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok().map(|d| d.day()));
            (
                subtask.title,
                subtask.done,
                parent.tags.clone(),
                parent.collection.clone(),
                parent.priority,
                parent.due_at.clone(),
                due_anchor_day,
            )
        };
        let new_id = self.store.next_id.max(1);
        self.store.next_id = new_id + 1;
        self.store.items.push(TodoItem {
            id: new_id,
            title: title.clone(),
            status: if done {
                TodoStatus::Done
            } else {
                TodoStatus::Todo
            },
            tags,
            created_at: now_stamp(),
            completed_at: done.then(now_stamp),
            archived_at: None,
            collection,
            remind_at: None,
            remind_fired: false,
            remind_repeat: None,
            priority,
            due_at,
            notes: None,
            subtasks: Vec::new(),
            branch: None,
            task_repeat: None,
            repeat_until: None,
            repeat_times: None,
            remind_anchor_day: None,
            due_anchor_day,
        });
        self.selected_subtask = None;
        let _ = self.sync_parent_from_subtasks(id, was_all_done);
        self.persist();
        Self::notify(tx, format!("{MSG_SUBTASK_PROMOTED_PREFIX}{title}"), false);
        Some(new_id)
    }

    /// Copy the selected todo's subtasks as a Markdown checklist.
    pub(crate) fn copy_subtasks_to_clipboard(&self, id: u64, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.store.items.iter().find(|i| i.id == id) else {
            return;
        };
        if item.subtasks.is_empty() {
            Self::notify(tx, MSG_CHECKLIST_EMPTY.to_string(), true);
            return;
        }
        let text = item
            .subtasks
            .iter()
            .map(|s| {
                format!(
                    "{} {}",
                    if s.done {
                        IMPORT_CHECKBOX_DONE_PREFIX
                    } else {
                        IMPORT_CHECKBOX_OPEN
                    },
                    s.title
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        match crate::modules::utils::tools::copy_to_clipboard(&text) {
            Ok(()) => Self::notify(tx, MSG_CHECKLIST_COPIED.to_string(), false),
            Err(err) => Self::notify(tx, format!("{MSG_EXPORT_COPY_FAILED_PREFIX}{err}"), true),
        }
    }

    /// Resolve the current inline subtask index, if any.
    pub(crate) fn focused_subtask(&self) -> Option<(u64, usize)> {
        let id = self.selected_item_id()?;
        let idx = self.selected_subtask?;
        Some((id, idx))
    }

    /// Create the next occurrence of a repeating task when it transitions to
    /// `Done`. Returns the new todo's title for the notification.
    pub(crate) fn spawn_next_occurrence(&mut self, id: u64) -> Option<String> {
        let source = self.store.items.iter().find(|i| i.id == id)?.clone();
        let rule = source.task_repeat?;
        if source.repeat_times == Some(0) {
            return None;
        }
        let now = chrono::Local::now().naive_local();
        let today = today_date();
        let due_anchor = source.due_anchor_day();
        let due_at = source
            .due_at
            .as_deref()
            .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok())
            .map(|due| format_due(shift_due_for_repeat(due, rule, today, due_anchor)));
        let remind_anchor = source.reminder_anchor_day();
        let remind_at = source.remind_at.as_deref().and_then(parse_stamp).map(|dt| {
            let mut next = dt;
            loop {
                next = rule.next_after(next, remind_anchor);
                if next > now {
                    break;
                }
            }
            next.format(DATE_TIME_FMT).to_string()
        });
        let subtasks = source
            .subtasks
            .iter()
            .map(|s| Subtask {
                title: s.title.clone(),
                done: false,
            })
            .collect();
        if let Some(until) = source
            .repeat_until
            .as_deref()
            .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok())
        {
            let beyond = due_at
                .as_deref()
                .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok())
                .is_some_and(|d| d > until)
                || remind_at
                    .as_deref()
                    .and_then(parse_stamp)
                    .is_some_and(|dt| dt.date() > until);
            if beyond {
                return None;
            }
        }
        let new_id = self.store.next_id.max(1);
        self.store.next_id = new_id + 1;
        let title = source.title.clone();
        self.store.items.push(TodoItem {
            id: new_id,
            title: title.clone(),
            status: TodoStatus::Todo,
            tags: source.tags,
            created_at: now_stamp(),
            completed_at: None,
            archived_at: None,
            collection: source.collection,
            remind_at,
            remind_fired: false,
            remind_repeat: source.remind_repeat,
            priority: source.priority,
            due_at,
            notes: source.notes,
            subtasks,
            branch: None,
            task_repeat: Some(rule),
            repeat_until: source.repeat_until,
            repeat_times: source.repeat_times.map(|n| n.saturating_sub(1)),
            remind_anchor_day: source.remind_at.is_some().then_some(remind_anchor),
            due_anchor_day: source.due_at.is_some().then_some(due_anchor),
        });
        Some(title)
    }

    /// Apply a status change without recording undo. Returns the title and
    /// (when a repeating task spawned its next occurrence) the next title.
    fn apply_status_change(
        &mut self,
        id: u64,
        status: TodoStatus,
    ) -> (Option<String>, Option<String>) {
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return (None, None);
        };
        let previous = self.store.items[index].status;
        let title = self.store.items[index].title.clone();
        {
            let item = &mut self.store.items[index];
            item.status = status;
            if status == TodoStatus::Done {
                if item.completed_at.is_none() {
                    item.completed_at = Some(now_stamp());
                }
            } else {
                item.completed_at = None;
            }
        }
        let spawned = if previous != TodoStatus::Done && status == TodoStatus::Done {
            self.spawn_next_occurrence(id)
        } else {
            None
        };
        (Some(title), spawned)
    }

    /// Set reminder for a todo. Changing the time re-arms the notification.
    pub(crate) fn set_reminder(
        &mut self,
        id: u64,
        remind_at: Option<String>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        if self.store.items[index].remind_at == remind_at && !self.store.items[index].remind_fired {
            return;
        }
        self.record_undo();
        let item = &mut self.store.items[index];
        let title = item.title.clone();
        item.remind_at = remind_at.clone();
        item.remind_fired = false;
        self.persist();
        match remind_at {
            Some(stamp) => Self::notify(
                tx,
                format!(
                    "{MSG_REMINDER_SET_PREFIX}{title}{MSG_REMINDER_SET_MID}{stamp}{MSG_REMINDER_SET_SUFFIX}"
                ),
                false,
            ),
            None => Self::notify(
                tx,
                format!("{MSG_REMINDER_CLEARED_PREFIX}{title}{MSG_REMINDER_CLEARED_SUFFIX}"),
                false,
            ),
        }
    }

    /// Snooze a reminder: re-arm it relative to now from a preset.
    pub(crate) fn snooze_reminder(
        &mut self,
        id: u64,
        preset: usize,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(stamp) = snooze_stamp(preset) else {
            return;
        };
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        self.record_undo();
        let item = &mut self.store.items[index];
        let title = item.title.clone();
        item.remind_at = Some(stamp.clone());
        item.remind_fired = false;
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_SNOOZE_PREFIX}{title}{MSG_SNOOZE_SUFFIX}{stamp}{MSG_SNOOZE_AT_SUFFIX}"),
            false,
        );
    }

    /// Set or change the recurrence rule of a todo's reminder.
    pub(crate) fn set_reminder_repeat(
        &mut self,
        id: u64,
        repeat: Option<ReminderRepeat>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        self.record_undo();
        if self.store.items[index].remind_at.is_none() && repeat.is_some() {
            let now = chrono::Local::now().naive_local();
            let tomorrow = now.date().succ_opt().and_then(|d| {
                chrono::NaiveTime::from_hms_opt(DEFAULT_REMINDER_HOUR, DEFAULT_REMINDER_MINUTE, 0)
                    .map(|t| d.and_time(t))
            });
            if let Some(dt) = tomorrow {
                self.store.items[index].remind_at = Some(dt.format(DATE_TIME_FMT).to_string());
            }
        }
        let item = &mut self.store.items[index];
        item.remind_repeat = repeat;
        item.remind_fired = false;
        let title = item.title.clone();
        let at = item.remind_at.clone();
        self.persist();
        let desc = match repeat {
            Some(r) => format!("{}，{} ({})", r.label(), title, at.unwrap_or_default()),
            None => format!("{MSG_REMINDER_REPEAT_OFF_PREFIX}{title}"),
        };
        Self::notify(tx, desc, false);
    }

    /// Apply a repeat rule to all targeted todos in one undoable step.
    pub(crate) fn set_repeat_targets(
        &mut self,
        ids: &[u64],
        rule: Option<ReminderRepeat>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let ids: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| self.store.items.iter().any(|i| i.id == *id))
            .collect();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.record_undo();
        for id in &ids {
            if let Some(item) = self.store.items.iter_mut().find(|i| i.id == *id) {
                item.task_repeat = rule;
                if item.remind_at.is_some() {
                    item.remind_repeat = rule;
                }
            }
        }
        self.persist();
        let message = match rule {
            Some(r) => format!("{MSG_TASK_REPEAT_PREFIX}{}", r.label()),
            None => MSG_TASK_REPEAT_OFF.to_string(),
        };
        Self::notify(tx, message, false);
    }

    /// Set or clear the deadline / remaining occurrences for repeating todos.
    pub(crate) fn set_repeat_limit_targets(
        &mut self,
        ids: &[u64],
        until: Option<Option<String>>,
        times: Option<Option<u32>>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let ids: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| self.store.items.iter().any(|i| i.id == *id))
            .collect();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.record_undo();
        for id in &ids {
            if let Some(item) = self.store.items.iter_mut().find(|i| i.id == *id) {
                if let Some(until) = &until {
                    item.repeat_until = until.clone();
                }
                if let Some(times) = times {
                    item.repeat_times = times;
                }
            }
        }
        self.persist();
        Self::notify(tx, MSG_REPEAT_LIMIT_UPDATED.to_string(), false);
    }

    /// Set a reminder on all targeted todos in one undoable step.
    pub(crate) fn set_reminder_targets(
        &mut self,
        ids: &[u64],
        stamp: Option<String>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let ids: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| self.store.items.iter().any(|i| i.id == *id))
            .collect();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let anchor = stamp.as_deref().and_then(parse_stamp).map(|dt| dt.day());
        self.record_undo();
        for id in &ids {
            if let Some(item) = self.store.items.iter_mut().find(|i| i.id == *id) {
                item.remind_at = stamp.clone();
                item.remind_fired = false;
                item.remind_anchor_day = anchor;
            }
        }
        self.persist();
        Self::notify(
            tx,
            format!(
                "{MSG_BATCH_REMINDER_PREFIX}{}{MSG_BATCH_REMINDER_SUFFIX}",
                ids.len()
            ),
            false,
        );
    }

    /// Append one subtask to all targeted todos in one undoable step.
    pub(crate) fn add_subtask_to_targets(
        &mut self,
        ids: &[u64],
        title: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let title = title.trim().to_string();
        if title.is_empty() {
            Self::notify(tx, MSG_SUBTASK_TITLE_EMPTY.to_string(), true);
            return;
        }
        let ids: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| self.store.items.iter().any(|i| i.id == *id))
            .collect();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.record_undo();
        let mut count = 0usize;
        for id in &ids {
            if let Some(item) = self.store.items.iter_mut().find(|i| i.id == *id) {
                item.subtasks.push(Subtask {
                    title: title.clone(),
                    done: false,
                });
                count += 1;
            }
        }
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_BATCH_SUBTASK_PREFIX}{count}{MSG_BATCH_SUBTASK_SUFFIX}"),
            false,
        );
    }

    /// Cycle the reminder repeat rule of all targeted todos (`C`).
    pub(crate) fn cycle_reminder_repeat(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let now = chrono::Local::now().naive_local();
        let tomorrow = now.date().succ_opt().and_then(|d| {
            chrono::NaiveTime::from_hms_opt(DEFAULT_REMINDER_HOUR, DEFAULT_REMINDER_MINUTE, 0)
                .map(|t| d.and_time(t))
        });
        self.record_undo();
        for id in &ids {
            let current = self
                .store
                .items
                .iter()
                .find(|i| i.id == *id)
                .and_then(|i| i.remind_repeat);
            let next = ReminderRepeat::cycle(current);
            if let Some(item) = self.store.items.iter_mut().find(|i| i.id == *id) {
                if item.remind_at.is_none()
                    && next.is_some()
                    && let Some(dt) = tomorrow
                {
                    item.remind_at = Some(dt.format(DATE_TIME_FMT).to_string());
                    item.remind_anchor_day = Some(dt.day());
                }
                item.remind_repeat = next;
                item.remind_fired = false;
            }
        }
        self.persist();
        Self::notify(
            tx,
            format!(
                "{MSG_BATCH_REMINDER_REPEAT_PREFIX}{}{MSG_BATCH_REMINDER_REPEAT_SUFFIX}",
                ids.len()
            ),
            false,
        );
    }

    /// Cycle the repeat rule of all targeted tasks (`Q`).
    pub(crate) fn cycle_task_repeat(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        self.record_undo();
        let mut last = None;
        for id in &ids {
            let current = self
                .store
                .items
                .iter()
                .find(|i| i.id == *id)
                .and_then(|i| i.task_repeat);
            let next = ReminderRepeat::cycle(current);
            last = next;
            if let Some(item) = self.store.items.iter_mut().find(|i| i.id == *id) {
                item.task_repeat = next;
            }
        }
        self.persist();
        let message = match last {
            Some(rule) => format!("{MSG_TASK_REPEAT_PREFIX}{}", rule.label()),
            None => MSG_TASK_REPEAT_OFF.to_string(),
        };
        Self::notify(tx, message, false);
    }

    /// Fire reminders that are due. Completed and archived todos are skipped.
    /// One-shot reminders fire once; repeating reminders re-arm at the next
    /// occurrence after the current time.
    pub fn check_reminders(&mut self, tx: Option<&mpsc::UnboundedSender<Action>>) -> usize {
        let now = chrono::Local::now().naive_local();
        let grace = chrono::Duration::hours(REMINDER_GRACE_HOURS);
        let mut due: Vec<(u64, String, Option<ReminderRepeat>)> = Vec::new();
        let mut missed: Vec<u64> = Vec::new();
        let mut changed = false;
        for item in &mut self.store.items {
            if item.is_archived() || item.status == TodoStatus::Done || item.remind_fired {
                continue;
            }
            let Some(at) = item.remind_at.as_deref() else {
                continue;
            };
            let Some(dt) = parse_stamp(at) else {
                continue;
            };
            if dt <= now {
                // Missed reminders older than the grace window are not fired as
                // desktop notifications, but are recorded for the missed view.
                let stale = now - dt > grace;
                let anchor = item.reminder_anchor_day();
                match item.remind_repeat {
                    Some(repeat) => {
                        let until = item
                            .repeat_until
                            .as_deref()
                            .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok());
                        let exhausted = item.repeat_times == Some(0)
                            || until.is_some_and(|limit| dt.date() >= limit);
                        if exhausted {
                            item.remind_fired = true;
                            item.remind_repeat = None;
                        } else {
                            let mut next = dt;
                            loop {
                                next = repeat.next_after(next, anchor);
                                if next > now {
                                    break;
                                }
                            }
                            if until.is_some_and(|limit| next.date() > limit) {
                                item.remind_fired = true;
                                item.remind_repeat = None;
                            } else {
                                item.remind_at = Some(next.format(DATE_TIME_FMT).to_string());
                                if let Some(remaining) = item.repeat_times.as_mut() {
                                    *remaining = remaining.saturating_sub(1);
                                }
                                item.remind_fired = false;
                            }
                        }
                    }
                    None => {
                        item.remind_fired = true;
                    }
                }
                changed = true;
                if stale {
                    missed.push(item.id);
                } else {
                    due.push((item.id, item.title.clone(), item.remind_repeat));
                }
            }
        }
        if changed {
            self.persist();
        }
        if !due.is_empty() {
            self.last_notified_ids = due.iter().map(|(id, _, _)| *id).collect();
        }
        if !missed.is_empty() {
            self.missed_reminders = missed.clone();
            if let Some(tx) = tx {
                Self::notify(
                    tx,
                    format!(
                        "{}{}{MSG_REMINDER_MISSED_SUFFIX}",
                        MSG_REMINDER_MISSED_PREFIX,
                        missed.len()
                    ),
                    false,
                );
            }
        }
        if due.is_empty() {
            return 0;
        }
        if self.system_notify {
            if due.len() == 1 {
                send_system_notification(NOTIFY_REMINDER_TITLE, &due[0].1);
            } else {
                let body = format!("{}{NOTIFY_REMINDER_MULTI_SUFFIX}", due.len());
                send_system_notification(NOTIFY_REMINDER_TITLE, &body);
            }
        }
        if let Some(tx) = tx {
            if due.len() == 1 {
                let (_, title, repeat) = &due[0];
                let suffix = repeat
                    .map(|r| format!(" ({})", r.label()))
                    .unwrap_or_default();
                Self::notify(tx, format!("{MSG_REMINDER_PREFIX}{suffix}: {title}"), false);
            } else {
                Self::notify(
                    tx,
                    format!(
                        "{MSG_REMINDER_MULTI_PREFIX}{}{MSG_REMINDER_MULTI_SUFFIX}",
                        due.len()
                    ),
                    false,
                );
            }
        }
        due.len()
    }

    /// Ids of missed and upcoming reminders, each sorted by reminder time.
    pub(crate) fn reminder_list_entries(&self) -> (Vec<u64>, Vec<u64>) {
        let now = chrono::Local::now().naive_local();
        let mut missed: Vec<(chrono::NaiveDateTime, u64)> = Vec::new();
        let mut upcoming: Vec<(chrono::NaiveDateTime, u64)> = Vec::new();
        for item in &self.store.items {
            if item.is_archived() || item.status == TodoStatus::Done {
                continue;
            }
            let Some(at) = item.remind_at.as_deref().and_then(parse_stamp) else {
                continue;
            };
            if self.missed_reminders.contains(&item.id) {
                missed.push((at, item.id));
            } else if !item.remind_fired && at > now {
                upcoming.push((at, item.id));
            }
        }
        missed.sort_by_key(|(at, _)| *at);
        upcoming.sort_by_key(|(at, _)| *at);
        (
            missed.into_iter().map(|(_, id)| id).collect(),
            upcoming.into_iter().map(|(_, id)| id).collect(),
        )
    }

    pub(crate) fn open_reminder_list(&mut self) {
        self.modal = TodoModal::ReminderList { selected: 0 };
    }

    pub(crate) fn dismiss_missed_reminders(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.missed_reminders.clear();
        Self::notify(tx, MSG_REMINDERS_CLEARED.to_string(), false);
    }

    /// Navigate the board or archive view to a specific todo (used by the
    /// reminder list to jump from a notification to its source item).
    pub(crate) fn jump_to_item(&mut self, id: u64, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.store.items.iter().find(|i| i.id == id).cloned() else {
            return;
        };
        self.modal = TodoModal::None;
        self.clear_multi();
        self.focus = TodoFocus::List;
        self.selected_subtask = None;
        if item.is_archived() {
            if let Some(pos) = self
                .sidebar_entries()
                .iter()
                .position(|e| matches!(e, SidebarEntry::Archive))
            {
                self.sidebar_selected = pos;
            }
            self.list_selected = self
                .visible_items()
                .iter()
                .position(|i| i.id == id)
                .unwrap_or(0);
        } else {
            let target = item.collection.as_deref();
            let pos = self
                .sidebar_entries()
                .iter()
                .position(|e| match e {
                    SidebarEntry::All => target.is_none(),
                    SidebarEntry::Collection(name)
                    | SidebarEntry::RepoCollection(name)
                    | SidebarEntry::RepoSubCollection { name, .. } => target == Some(name.as_str()),
                    SidebarEntry::Archive => false,
                })
                .unwrap_or(0);
            self.sidebar_selected = pos;
            self.board_column = TodoColumn::from_status(item.status);
            self.board_selected = self
                .column_items(self.board_column)
                .iter()
                .position(|i| i.id == id)
                .unwrap_or(0);
        }
        self.clamp_selections();
        Self::notify(
            tx,
            format!("{MSG_REMINDER_JUMPED_PREFIX}{}", item.title),
            false,
        );
    }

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
