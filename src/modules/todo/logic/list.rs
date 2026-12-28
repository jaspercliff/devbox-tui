use chrono::Datelike;

use super::super::constants::{
    DATE_TIME_FMT, FILTER_DUE_OVERDUE, FILTER_DUE_TODAY, FILTER_PREFIX_IS, FILTER_PREFIX_NEGATE,
    FILTER_PREFIX_PRIORITY, FILTER_PREFIX_TAG, FILTER_STATUS_DONE, FILTER_STATUS_PROGRESS,
    FILTER_STATUS_TODO, MSG_AUTO_ARCHIVE_DAYS_SUFFIX, MSG_AUTO_ARCHIVE_PREFIX,
    MSG_AUTO_ARCHIVE_SUFFIX, MSG_CLEAR_FILTER, MSG_FILTER_NAME_EMPTY, MSG_FILTER_REMOVED,
    MSG_FILTER_SAVED, MSG_FILTER_UNKNOWN, MSG_FILTER_UNKNOWN_SUFFIX, MSG_FILTER_VIEW_APPLIED,
};
use super::super::*;

impl TodoModule {
    /// Move completed items whose `completed_at` is older than the configured
    /// number of days into the archive. Returns how many items were archived.
    pub fn auto_archive_stale(&mut self, tx: Option<&mpsc::UnboundedSender<Action>>) -> usize {
        let days = crate::config::get().auto_archive_days;
        let now = chrono::Local::now().naive_local();
        let cutoff = now - chrono::Duration::days(days);
        let stamp = now.format(DATE_TIME_FMT).to_string();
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
                    format!(
                        "{MSG_AUTO_ARCHIVE_PREFIX}{count}{MSG_AUTO_ARCHIVE_SUFFIX}{days}{MSG_AUTO_ARCHIVE_DAYS_SUFFIX}"
                    ),
                    false,
                );
            }
        }
        count
    }

    pub fn sidebar_entries(&self) -> Vec<SidebarEntry> {
        let mut entries = Vec::with_capacity(
            self.store.collections.len() + self.store.repo_collections.len() + 2,
        );
        entries.push(SidebarEntry::All);
        entries.extend(
            self.store
                .collections
                .iter()
                .cloned()
                .map(SidebarEntry::Collection),
        );
        entries.push(SidebarEntry::Archive);
        entries.extend(
            self.store
                .repo_collections
                .iter()
                .cloned()
                .map(SidebarEntry::RepoCollection),
        );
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

    /// Completed today (by `completed_at`), including archived items.
    pub fn completed_today_count(&self) -> usize {
        let today = today_date();
        self.store
            .items
            .iter()
            .filter(|i| {
                i.completed_at
                    .as_deref()
                    .and_then(parse_stamp)
                    .is_some_and(|dt| dt.date() == today)
            })
            .count()
    }

    /// Completed since Monday of the current week (inclusive, up to today).
    pub fn completed_week_count(&self) -> usize {
        let today = today_date();
        let start = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
        self.store
            .items
            .iter()
            .filter(|i| {
                i.completed_at
                    .as_deref()
                    .and_then(parse_stamp)
                    .is_some_and(|dt| {
                        let date = dt.date();
                        date >= start && date <= today
                    })
            })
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

    /// True when `item` matches the active tag filter and every whitespace-
    /// separated token of the text filter (AND semantics).
    /// Supported tokens: `@today`, `@overdue`, `#tag`, `!high|medium|low|none`,
    /// `is:todo|progress|done`, `-token` (negation) and plain substrings
    /// matched against title, tags, collection, notes, branch and subtasks.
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
        let today = format_due(today_date());
        self.filter
            .split_whitespace()
            .all(|token| self.matches_filter_token(item, token, &today))
    }

    fn matches_filter_token(&self, item: &TodoItem, token: &str, today: &str) -> bool {
        let lower = token.to_lowercase();
        let (negate, body) = match lower.strip_prefix(FILTER_PREFIX_NEGATE) {
            Some(rest) if !rest.is_empty() => (true, rest),
            _ => (false, lower.as_str()),
        };
        let hit = if body == FILTER_DUE_TODAY {
            item.due_at.as_deref() == Some(today)
        } else if body == FILTER_DUE_OVERDUE {
            item.due_at.as_deref().is_some_and(|due| due < today)
        } else if let Some(status) = body.strip_prefix(FILTER_PREFIX_IS) {
            match status {
                FILTER_STATUS_TODO => item.status == TodoStatus::Todo,
                FILTER_STATUS_DONE => item.status == TodoStatus::Done,
                FILTER_STATUS_PROGRESS => item.status == TodoStatus::InProgress,
                _ => Self::matches_plain(item, body),
            }
        } else if let Some(priority_token) = body.strip_prefix(FILTER_PREFIX_PRIORITY) {
            match Priority::parse_input(priority_token) {
                Some(parsed) => parsed == item.priority,
                None => Self::matches_plain(item, body),
            }
        } else if let Some(tag_needle) = body.strip_prefix(FILTER_PREFIX_TAG) {
            item.tags
                .iter()
                .any(|t| t.to_lowercase().contains(tag_needle))
                || item.title.to_lowercase().contains(body)
        } else {
            Self::matches_plain(item, body)
        };
        if negate { !hit } else { hit }
    }

    fn matches_plain(item: &TodoItem, needle: &str) -> bool {
        item.title.to_lowercase().contains(needle)
            || item.tags.iter().any(|t| t.to_lowercase().contains(needle))
            || item
                .collection
                .as_deref()
                .is_some_and(|c| c.to_lowercase().contains(needle))
            || item
                .notes
                .as_deref()
                .is_some_and(|n| n.to_lowercase().contains(needle))
            || item
                .branch
                .as_deref()
                .is_some_and(|b| b.to_lowercase().contains(needle))
            || item
                .subtasks
                .iter()
                .any(|s| s.title.to_lowercase().contains(needle))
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
            SidebarEntry::Collection(name) | SidebarEntry::RepoCollection(name) => self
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
            SidebarEntry::Collection(name) | SidebarEntry::RepoCollection(name) => self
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
        let selected = self.selected_item_id();
        self.filter = query;
        self.clear_multi();
        self.preserve_selection_after_visible_change(selected);
    }

    pub(crate) fn clear_filter(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.filter.is_empty() && self.tag_filter.is_none() {
            return;
        }
        let selected = self.selected_item_id();
        self.filter.clear();
        self.tag_filter = None;
        self.clear_multi();
        self.preserve_selection_after_visible_change(selected);
        Self::notify(tx, MSG_CLEAR_FILTER.to_string(), false);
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
        let selected = self.selected_item_id();
        self.tag_filter = tag;
        self.clear_multi();
        self.preserve_selection_after_visible_change(selected);
    }

    /// Save `query` as a named filter view (empty name uses the query itself).
    pub(crate) fn save_filter_view(
        &mut self,
        name: &str,
        query: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let name = name.trim();
        let query = query.trim();
        if name.is_empty() && query.is_empty() {
            Self::notify(tx, MSG_FILTER_NAME_EMPTY.to_string(), true);
            return;
        }
        let name = if name.is_empty() {
            query.to_string()
        } else {
            name.to_string()
        };
        self.record_undo();
        if let Some(slot) = self
            .store
            .saved_filters
            .iter_mut()
            .find(|(n, _)| n == &name)
        {
            slot.1 = query.to_string();
        } else {
            self.store
                .saved_filters
                .push((name.clone(), query.to_string()));
        }
        self.persist();
        Self::notify(tx, format!("{MSG_FILTER_SAVED}{name}"), false);
    }

    pub(crate) fn apply_saved_filter(&mut self, name: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(query) = self
            .store
            .saved_filters
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
            .map(|(_, q)| q.clone())
        else {
            Self::notify(
                tx,
                format!("{MSG_FILTER_UNKNOWN}{name}{MSG_FILTER_UNKNOWN_SUFFIX}"),
                true,
            );
            return;
        };
        self.apply_filter(query);
        Self::notify(tx, format!("{MSG_FILTER_VIEW_APPLIED}{name}"), false);
    }

    pub(crate) fn delete_saved_filter(&mut self, name: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(pos) = self
            .store
            .saved_filters
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
        else {
            Self::notify(
                tx,
                format!("{MSG_FILTER_UNKNOWN}{name}{MSG_FILTER_UNKNOWN_SUFFIX}"),
                true,
            );
            return;
        };
        self.record_undo();
        let (removed, _) = self.store.saved_filters.remove(pos);
        self.persist();
        Self::notify(tx, format!("{MSG_FILTER_REMOVED}{removed}"), false);
    }
}
