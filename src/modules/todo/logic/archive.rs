use super::super::*;

impl TodoModule {
    pub(crate) fn archive_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.in_archive_view() {
            Self::notify(tx, "已在归档视图中".to_string(), true);
            return;
        }
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, "当前列表没有待办".to_string(), true);
            return;
        };
        let status = self
            .store
            .items
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.status);
        if status != Some(TodoStatus::Done) {
            Self::notify(tx, "只有已完成的待办才能归档".to_string(), true);
            return;
        }
        let stamp = now_stamp();
        if let Some(item) = self.store.items.iter_mut().find(|i| i.id == id) {
            item.archived_at = Some(stamp);
            let title = item.title.clone();
            self.persist();
            Self::notify(tx, format!("已归档 '{title}'"), false);
        }
    }

    pub(crate) fn archive_all_done(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.in_archive_view() {
            Self::notify(tx, "归档视图中没有可归档的待办".to_string(), true);
            return;
        }
        let scope = match self.current_entry() {
            SidebarEntry::Collection(name) => Some(name),
            _ => None,
        };
        let stamp = now_stamp();
        let mut count = 0;
        for item in &mut self.store.items {
            if item.is_archived() || item.status != TodoStatus::Done {
                continue;
            }
            if let Some(name) = &scope
                && item.collection.as_deref() != Some(name.as_str())
            {
                continue;
            }
            item.archived_at = Some(stamp.clone());
            count += 1;
        }
        if count == 0 {
            Self::notify(tx, "没有可归档的已完成待办".to_string(), true);
            return;
        }
        self.persist();
        Self::notify(tx, format!("已归档 {count} 项已完成待办"), false);
    }

    /// Open the delete confirmation modal for the currently selected todo.
    pub(crate) fn request_delete(&mut self) {
        let from_archive = self.in_archive_view();
        if let Some(id) = self.selected_item_id()
            && let Some(title) = self.item_title(id)
        {
            self.modal = TodoModal::ConfirmDelete {
                id,
                title,
                from_archive,
            };
        }
    }

    pub(crate) fn delete_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            return;
        };
        if let Some(pos) = self.store.items.iter().position(|i| i.id == id) {
            let removed = self.store.items.remove(pos);
            self.undo = Some(TodoUndo::DeleteItem(removed.clone()));
            self.persist();
            let prefix = if removed.is_archived() {
                "已从归档删除"
            } else {
                "已删除"
            };
            Self::notify(tx, format!("{prefix} '{}'（u 撤销）", removed.title), false);
        }
    }

    pub(crate) fn restore_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            return;
        };
        let known = &self.store.collections;
        if let Some(item) = self.store.items.iter_mut().find(|i| i.id == id) {
            if !item.is_archived() {
                return;
            }
            item.archived_at = None;
            if let Some(name) = &item.collection
                && !known.contains(name)
            {
                item.collection = None;
            }
            let title = item.title.clone();
            self.persist();
            Self::notify(tx, format!("已恢复 '{title}' 到「已完成」"), false);
        }
    }

    pub(crate) fn clear_archive(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let archived: Vec<_> = self
            .store
            .items
            .iter()
            .filter(|i| i.is_archived())
            .cloned()
            .collect();
        let removed = archived.len();
        if removed == 0 {
            return;
        }
        self.store.items.retain(|i| !i.is_archived());
        self.undo = Some(TodoUndo::ClearArchive(archived));
        self.persist();
        Self::notify(tx, format!("已清空归档（{removed} 项，u 撤销）"), false);
    }

    /// Restore the most recent deletion (`u` / Ctrl+Z).
    pub(crate) fn undo_last(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(op) = self.undo.take() else {
            Self::notify(tx, "没有可撤销的删除".to_string(), true);
            return;
        };
        match op {
            TodoUndo::DeleteItem(item) => {
                if self.store.items.iter().any(|i| i.id == item.id) {
                    Self::notify(tx, "该项已存在，无法撤销".to_string(), true);
                    return;
                }
                let title = item.title.clone();
                self.store.items.push(item);
                self.persist();
                Self::notify(tx, format!("已撤销删除 '{title}'"), false);
            }
            TodoUndo::ClearArchive(items) => {
                let mut existing: std::collections::HashSet<u64> =
                    self.store.items.iter().map(|i| i.id).collect();
                let mut restored = 0;
                for item in items {
                    if existing.insert(item.id) {
                        self.store.items.push(item);
                        restored += 1;
                    }
                }
                self.persist();
                Self::notify(tx, format!("已撤销清空归档（恢复 {restored} 项）"), false);
            }
            TodoUndo::DeleteCollection { name, index, moved } => {
                if self.store.collections.contains(&name) {
                    Self::notify(tx, format!("集合 '{name}' 已存在"), true);
                    return;
                }
                let pos = index.min(self.store.collections.len());
                self.store.collections.insert(pos, name.clone());
                for item in &mut self.store.items {
                    if moved.contains(&item.id) {
                        item.collection = Some(name.clone());
                    }
                }
                self.persist();
                Self::notify(tx, format!("已撤销删除集合 '{name}'"), false);
            }
        }
    }

    pub(crate) fn add_collection(&mut self, name: String, tx: &mpsc::UnboundedSender<Action>) {
        let name = name.trim().to_string();
        if name.is_empty() {
            Self::notify(tx, "集合名称不能为空".to_string(), true);
            return;
        }
        if Self::is_reserved_collection_name(&name) {
            Self::notify(tx, format!("'{name}' 是系统保留名称"), true);
            return;
        }
        if self.store.collections.iter().any(|c| c == &name) {
            Self::notify(tx, format!("集合 '{name}' 已存在"), true);
            return;
        }
        self.store.collections.push(name.clone());
        // All is index 0, so the freshly appended collection is at `len()`.
        self.sidebar_selected = self.store.collections.len();
        self.sync_board_to_visible();
        self.persist();
        Self::notify(tx, format!("已新建集合 '{name}'"), false);
    }

    pub(crate) fn rename_collection(
        &mut self,
        old: &str,
        new: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let new = new.trim().to_string();
        if new.is_empty() {
            Self::notify(tx, "集合名称不能为空".to_string(), true);
            return;
        }
        if Self::is_reserved_collection_name(&new) {
            Self::notify(tx, format!("'{new}' 是系统保留名称"), true);
            return;
        }
        if new == old {
            return;
        }
        if self.store.collections.iter().any(|c| c == &new) {
            Self::notify(tx, format!("集合 '{new}' 已存在"), true);
            return;
        }
        let Some(slot) = self.store.collections.iter_mut().find(|c| *c == old) else {
            return;
        };
        *slot = new.clone();
        for item in &mut self.store.items {
            if item.collection.as_deref() == Some(old) {
                item.collection = Some(new.clone());
            }
        }
        self.persist();
        Self::notify(tx, format!("集合已重命名为 '{new}'"), false);
    }

    pub(crate) fn delete_collection(&mut self, name: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(index) = self.store.collections.iter().position(|c| c == name) else {
            return;
        };
        self.store.collections.remove(index);
        let mut freed = 0;
        let mut moved = Vec::new();
        for item in &mut self.store.items {
            if item.collection.as_deref() == Some(name) {
                if !item.is_archived() {
                    freed += 1;
                }
                item.collection = None;
                moved.push(item.id);
            }
        }
        self.undo = Some(TodoUndo::DeleteCollection {
            name: name.to_string(),
            index,
            moved,
        });
        self.sync_board_to_visible();
        self.persist();
        if freed > 0 {
            Self::notify(
                tx,
                format!("已删除集合 '{name}'，{freed} 项待办移到 All（u 撤销）"),
                false,
            );
        } else {
            Self::notify(tx, format!("已删除集合 '{name}'（u 撤销）"), false);
        }
    }
}
