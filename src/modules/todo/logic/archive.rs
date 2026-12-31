use super::super::constants::*;
use super::super::*;

impl TodoModule {
    /// Archive the targeted completed todo(s) (`a`).
    pub(crate) fn archive_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.in_archive_view() {
            Self::notify(tx, MSG_ALREADY_ARCHIVE_VIEW.to_string(), true);
            return;
        }
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        let done_ids: Vec<u64> = self
            .store
            .items
            .iter()
            .filter(|i| ids.contains(&i.id) && i.status == TodoStatus::Done && !i.is_archived())
            .map(|i| i.id)
            .collect();
        if done_ids.is_empty() {
            Self::notify(tx, MSG_ONLY_DONE_ARCHIVE.to_string(), true);
            return;
        }
        self.record_undo();
        let stamp = now_stamp();
        let mut titles = Vec::new();
        for item in &mut self.store.items {
            if done_ids.contains(&item.id) {
                item.archived_at = Some(stamp.clone());
                titles.push(item.title.clone());
            }
        }
        self.clear_multi();
        self.persist();
        let message = if titles.len() == 1 {
            format!(
                "{MSG_ARCHIVED_SINGLE_PREFIX}{}{MSG_ARCHIVED_SINGLE_SUFFIX}",
                titles[0]
            )
        } else {
            format!(
                "{MSG_ARCHIVED_COUNT_PREFIX}{}{MSG_ARCHIVED_COUNT_SUFFIX}",
                titles.len()
            )
        };
        Self::notify(tx, message, false);
    }

    pub(crate) fn archive_all_done(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.in_archive_view() {
            Self::notify(tx, MSG_ARCHIVE_VIEW_NOTHING.to_string(), true);
            return;
        }
        let entry = self.current_entry();
        let scope = entry.collection_name();
        let targets: Vec<u64> = self
            .store
            .items
            .iter()
            .filter(|i| {
                !i.is_archived()
                    && i.status == TodoStatus::Done
                    && scope.is_none_or(|name| i.collection.as_deref() == Some(name))
            })
            .map(|i| i.id)
            .collect();
        if targets.is_empty() {
            Self::notify(tx, MSG_ARCHIVED_NONE.to_string(), true);
            return;
        }
        self.record_undo();
        let stamp = now_stamp();
        let mut count = 0;
        for item in &mut self.store.items {
            if targets.contains(&item.id) {
                item.archived_at = Some(stamp.clone());
                count += 1;
            }
        }
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_ARCHIVED_COUNT_PREFIX}{count}{MSG_ARCHIVED_COUNT_SUFFIX}"),
            false,
        );
    }

    /// Open the delete confirmation modal for a specific todo id.
    pub(crate) fn request_delete_id(&mut self, id: u64) {
        let from_archive = self.in_archive_view();
        if let Some(title) = self.item_title(id) {
            self.modal = TodoModal::ConfirmDelete {
                id,
                title,
                from_archive,
            };
        }
    }

    /// Open the confirmation for deleting the targeted todo(s) (`x` / Delete).
    pub(crate) fn request_delete_targets(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let ids = self.target_ids();
        if ids.is_empty() {
            Self::notify(tx, MSG_NO_TARGET.to_string(), true);
            return;
        }
        if ids.len() == 1 {
            self.request_delete_id(ids[0]);
        } else {
            self.modal = TodoModal::ConfirmDeleteBatch { ids };
        }
    }

    /// Delete a specific todo id (no confirmation; callers prompt first).
    pub(crate) fn delete_selected(&mut self, id: u64, tx: &mpsc::UnboundedSender<Action>) {
        let Some(pos) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        self.record_undo();
        let removed = self.store.items.remove(pos);
        self.prune_multi();
        self.persist();
        let prefix = if removed.is_archived() {
            MSG_DELETED_FROM_ARCHIVE
        } else {
            MSG_DELETED
        };
        Self::notify(
            tx,
            format!("{prefix} '{}'{MSG_UNDO_HINT_PAREN}", removed.title),
            false,
        );
    }

    /// Delete multiple todos (batch, after confirmation).
    pub(crate) fn delete_batch(&mut self, ids: &[u64], tx: &mpsc::UnboundedSender<Action>) {
        if ids.is_empty() {
            return;
        }
        let existing: Vec<u64> = self
            .store
            .items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .map(|i| i.id)
            .collect();
        if existing.is_empty() {
            return;
        }
        self.record_undo();
        self.store.items.retain(|i| !existing.contains(&i.id));
        self.clear_multi();
        self.persist();
        Self::notify(
            tx,
            format!(
                "{MSG_DELETED_COUNT_PREFIX}{}{MSG_DELETED_COUNT_SUFFIX}",
                existing.len()
            ),
            false,
        );
    }

    pub(crate) fn restore_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            return;
        };
        let Some(index) = self.store.items.iter().position(|i| i.id == id) else {
            return;
        };
        if !self.store.items[index].is_archived() {
            return;
        }
        self.record_undo();
        let keep_collection = self.store.items[index]
            .collection
            .as_deref()
            .is_none_or(|name| self.collection_exists(name));
        let stamp = now_stamp();
        let item = &mut self.store.items[index];
        let title = item.title.clone();
        item.archived_at = None;
        // Give the restored todo a fresh 7-day window before auto-archiving.
        item.completed_at = Some(stamp);
        if !keep_collection {
            item.collection = None;
        }
        self.clear_multi();
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_RESTORED_PREFIX}{title}{MSG_RESTORED_SUFFIX}"),
            false,
        );
    }

    pub(crate) fn clear_archive(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let removed = self.archived_count();
        if removed == 0 {
            return;
        }
        self.record_undo();
        self.store.items.retain(|i| !i.is_archived());
        self.clear_multi();
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_ARCHIVE_CLEARED_PREFIX}{removed}{MSG_ARCHIVE_CLEARED_SUFFIX}"),
            false,
        );
    }

    #[cfg(test)]
    pub(crate) fn add_collection(&mut self, name: String, tx: &mpsc::UnboundedSender<Action>) {
        self.add_collection_under(None, name, tx);
    }

    /// Create a collection; when `repo` is set it is nested under that
    /// repository collection, otherwise it is a top-level custom collection.
    pub(crate) fn add_collection_under(
        &mut self,
        repo: Option<&str>,
        name: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let name = name.trim().to_string();
        if name.is_empty() {
            Self::notify(tx, MSG_COLLECTION_NAME_EMPTY.to_string(), true);
            return;
        }
        if Self::is_reserved_collection_name(&name) {
            Self::notify(tx, format!("'{name}'{MSG_RESERVED_NAME_SUFFIX}"), true);
            return;
        }
        if let Some(repo) = repo
            && !self.store.repo_collections.iter().any(|c| c == repo)
        {
            return;
        }
        if self.store.collections.iter().any(|c| c == &name) || self.sub_collection_exists(&name) {
            Self::notify(
                tx,
                format!("{MSG_COLLECTION_EXISTS_PREFIX}{name}{MSG_COLLECTION_EXISTS_SUFFIX}"),
                true,
            );
            return;
        }
        if self.store.repo_collections.iter().any(|c| c == &name) {
            Self::notify(tx, MSG_REPO_COLLECTION_CONFLICT.to_string(), true);
            return;
        }
        self.record_undo();
        match repo {
            Some(repo) => self
                .store
                .repo_sub_collections
                .entry(repo.to_string())
                .or_default()
                .push(name.clone()),
            None => self.store.collections.push(name.clone()),
        }
        // A newly created sub-collection must be visible even when its
        // repository row was collapsed.
        if let Some(repo) = repo {
            self.expand_repo(repo);
        }
        // Jump to the freshly created entry.
        self.sidebar_selected = self
            .sidebar_entries()
            .iter()
            .position(|entry| entry.collection_name() == Some(name.as_str()))
            .unwrap_or(0);
        self.clear_multi();
        self.sync_board_to_visible();
        self.persist();
        Self::notify(tx, format!("{MSG_COLLECTION_CREATED_PREFIX}{name}'"), false);
    }

    pub(crate) fn rename_collection(
        &mut self,
        old: &str,
        new: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let new = new.trim().to_string();
        if new.is_empty() {
            Self::notify(tx, MSG_COLLECTION_NAME_EMPTY.to_string(), true);
            return;
        }
        if Self::is_reserved_collection_name(&new) {
            Self::notify(tx, format!("'{new}'{MSG_RESERVED_NAME_SUFFIX}"), true);
            return;
        }
        if new == old {
            return;
        }
        if self.store.collections.iter().any(|c| c == &new) || self.sub_collection_exists(&new) {
            Self::notify(
                tx,
                format!("{MSG_COLLECTION_EXISTS_PREFIX}{new}{MSG_COLLECTION_EXISTS_SUFFIX}"),
                true,
            );
            return;
        }
        if self.store.repo_collections.iter().any(|c| c == &new) {
            Self::notify(tx, MSG_REPO_COLLECTION_CONFLICT.to_string(), true);
            return;
        }
        let sub_repo = self.sub_collection_repo(old).map(str::to_string);
        if sub_repo.is_none() && !self.store.collections.iter().any(|c| c == old) {
            return;
        }
        self.record_undo();
        if let Some(repo) = sub_repo {
            if let Some(names) = self.store.repo_sub_collections.get_mut(&repo)
                && let Some(slot) = names.iter_mut().find(|n| *n == old)
            {
                *slot = new.clone();
            }
        } else if let Some(slot) = self.store.collections.iter_mut().find(|c| *c == old) {
            *slot = new.clone();
        }
        for item in &mut self.store.items {
            if item.collection.as_deref() == Some(old) {
                item.collection = Some(new.clone());
            }
        }
        if self.store.last_collection.as_deref() == Some(old) {
            self.store.last_collection = Some(new.clone());
        }
        if let Some(style) = self.store.collection_styles.remove(old) {
            self.store.collection_styles.insert(new.clone(), style);
        }
        self.persist();
        Self::notify(tx, format!("{MSG_COLLECTION_RENAMED_PREFIX}{new}'"), false);
    }

    pub(crate) fn delete_collection(&mut self, name: &str, tx: &mpsc::UnboundedSender<Action>) {
        let custom_index = self.store.collections.iter().position(|c| c == name);
        let sub_repo = self.sub_collection_repo(name).map(str::to_string);
        if custom_index.is_none() && sub_repo.is_none() {
            return;
        }
        self.record_undo();
        if let Some(index) = custom_index {
            self.store.collections.remove(index);
        } else if let Some(repo) = sub_repo
            && let Some(names) = self.store.repo_sub_collections.get_mut(&repo)
        {
            names.retain(|n| n != name);
            if names.is_empty() {
                self.store.repo_sub_collections.remove(&repo);
            }
        }
        let mut freed = 0;
        for item in &mut self.store.items {
            if item.collection.as_deref() == Some(name) {
                if !item.is_archived() {
                    freed += 1;
                }
                item.collection = None;
            }
        }
        if self.store.last_collection.as_deref() == Some(name) {
            self.store.last_collection = None;
        }
        self.store.collection_styles.remove(name);
        self.clear_multi();
        self.sync_board_to_visible();
        self.persist();
        if freed > 0 {
            Self::notify(
                tx,
                format!(
                    "{MSG_COLLECTION_DELETED_PREFIX}{name}{MSG_COLLECTION_DELETED_MOVED_MID}{freed}{MSG_COLLECTION_DELETED_MOVED_SUFFIX}"
                ),
                false,
            );
        } else {
            Self::notify(
                tx,
                format!("{MSG_COLLECTION_DELETED_PREFIX}{name}'{MSG_UNDO_HINT_PAREN}"),
                false,
            );
        }
    }
}
