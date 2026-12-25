use super::super::*;

impl TodoModule {
    /// Move completed items whose `completed_at` is older than the configured
    /// number of days into the archive. Returns how many items were archived.
    pub fn auto_archive_stale(&mut self, tx: Option<&mpsc::UnboundedSender<Action>>) -> usize {
        let days = crate::config::get().auto_archive_days;
        let now = chrono::Local::now().naive_local();
        let cutoff = now - chrono::Duration::days(days);
        let stamp = now.format("%Y-%m-%d %H:%M").to_string();
        let mut count = 0;
        for item in &mut self.store.items {
            if item.is_archived() || item.status != TodoStatus::Done {
                continue;
            }
            let stale = item
                .completed_at
                .as_deref()
                .and_then(parse_stamp)
                .is_some_and(|completed| completed <= cutoff);
            if stale {
                item.archived_at = Some(stamp.clone());
                count += 1;
            }
        }
        if count > 0 {
            self.persist();
            if let Some(tx) = tx {
                Self::notify(
                    tx,
                    format!("已自动归档 {count} 项完成超过 {days} 天的待办"),
                    false,
                );
            }
        }
        count
    }

    pub fn sidebar_entries(&self) -> Vec<SidebarEntry> {
        let mut entries = Vec::with_capacity(self.store.collections.len() + 2);
        entries.push(SidebarEntry::All);
        entries.extend(
            self.store
                .collections
                .iter()
                .cloned()
                .map(SidebarEntry::Collection),
        );
        entries.push(SidebarEntry::Archive);
        entries
    }

    pub fn current_entry(&self) -> SidebarEntry {
        let entries = self.sidebar_entries();
        let idx = self.sidebar_selected.min(entries.len().saturating_sub(1));
        entries.get(idx).cloned().unwrap_or(SidebarEntry::All)
    }

    pub fn collection_count(&self, name: &str) -> usize {
        self.store
            .items
            .iter()
            .filter(|i| !i.is_archived() && i.collection.as_deref() == Some(name))
            .count()
    }

    pub fn all_count(&self) -> usize {
        self.store.items.iter().filter(|i| !i.is_archived()).count()
    }

    pub fn archived_count(&self) -> usize {
        self.store.items.iter().filter(|i| i.is_archived()).count()
    }

    pub fn count_for(&self, status: TodoStatus) -> usize {
        self.store
            .items
            .iter()
            .filter(|i| !i.is_archived() && i.status == status)
            .count()
    }

    pub fn archived_items(&self) -> Vec<&TodoItem> {
        let mut items: Vec<&TodoItem> = self
            .store
            .items
            .iter()
            .filter(|i| i.is_archived())
            .collect();
        items.sort_by(|a, b| b.archived_at.cmp(&a.archived_at).then(b.id.cmp(&a.id)));
        items
    }

    /// True when `item` matches the active title / tag filters.
    /// A filter starting with `#` matches tags; otherwise it matches the title.
    pub fn matches_filter(&self, item: &TodoItem) -> bool {
        if let Some(tag) = &self.tag_filter {
            let needle = tag.to_lowercase();
            if !item
                .tags
                .iter()
                .any(|t| t.to_lowercase() == needle || t.to_lowercase().contains(&needle))
            {
                return false;
            }
        }
        if self.filter.is_empty() {
            return true;
        }
        let needle = self.filter.to_lowercase();
        if let Some(tag_needle) = needle.strip_prefix('#') {
            return item
                .tags
                .iter()
                .any(|t| t.to_lowercase().contains(tag_needle));
        }
        item.title.to_lowercase().contains(&needle)
    }

    /// All distinct tags present in the current sidebar scope, sorted.
    pub fn available_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = match self.current_entry() {
            SidebarEntry::All => self
                .store
                .items
                .iter()
                .filter(|i| !i.is_archived())
                .flat_map(|i| i.tags.iter().cloned())
                .collect(),
            SidebarEntry::Collection(name) => self
                .store
                .items
                .iter()
                .filter(|i| !i.is_archived() && i.collection.as_deref() == Some(name.as_str()))
                .flat_map(|i| i.tags.iter().cloned())
                .collect(),
            SidebarEntry::Archive => self
                .archived_items()
                .into_iter()
                .flat_map(|i| i.tags.iter().cloned())
                .collect(),
        };
        tags.sort_by_key(|a| a.to_lowercase());
        tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        tags
    }

    /// Items shown in the right-hand list for the current sidebar entry,
    /// narrowed by the active title / tag filters.
    pub fn visible_items(&self) -> Vec<&TodoItem> {
        let mut items: Vec<&TodoItem> = match self.current_entry() {
            SidebarEntry::All => self
                .store
                .items
                .iter()
                .filter(|i| !i.is_archived())
                .collect(),
            SidebarEntry::Collection(name) => self
                .store
                .items
                .iter()
                .filter(|i| !i.is_archived() && i.collection.as_deref() == Some(name.as_str()))
                .collect(),
            SidebarEntry::Archive => self.archived_items(),
        };
        if !self.filter.is_empty() || self.tag_filter.is_some() {
            items.retain(|i| self.matches_filter(i));
        }
        items
    }

    pub(crate) fn open_filter(&mut self) {
        self.space_pending = false;
        let original = self.filter.clone();
        self.modal = TodoModal::Filter {
            buffer: original.clone(),
            original,
        };
    }

    pub(crate) fn apply_filter(&mut self, query: String) {
        self.filter = query;
        self.sync_board_to_visible();
    }

    pub(crate) fn clear_filter(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.filter.is_empty() && self.tag_filter.is_none() {
            return;
        }
        self.filter.clear();
        self.tag_filter = None;
        self.sync_board_to_visible();
        Self::notify(tx, "已清除过滤".to_string(), false);
    }

    pub(crate) fn open_tag_picker(&mut self) {
        self.space_pending = false;
        let selected = self
            .tag_filter
            .as_deref()
            .and_then(|tag| self.available_tags().iter().position(|t| t == tag))
            .map(|i| i + 1)
            .unwrap_or(0);
        self.modal = TodoModal::TagPicker { selected };
    }

    pub(crate) fn apply_tag_filter(&mut self, tag: Option<String>) {
        self.tag_filter = tag;
        self.sync_board_to_visible();
    }
}
