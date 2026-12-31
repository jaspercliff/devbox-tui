use chrono::Datelike;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::super::constants::{
    DATE_TIME_FMT, FILTER_DUE_OVERDUE, FILTER_DUE_TODAY, FILTER_PREFIX_IS, FILTER_PREFIX_NEGATE,
    FILTER_PREFIX_PRIORITY, FILTER_PREFIX_TAG, FILTER_STATUS_DONE, FILTER_STATUS_PROGRESS,
    FILTER_STATUS_TODO, MSG_AUTO_ARCHIVE_PREFIX, MSG_AUTO_ARCHIVE_SUFFIX, MSG_CLEAR_FILTER,
    MSG_COLLECTION_MOVED_PREFIX, MSG_COLLECTION_MOVED_SUFFIX, MSG_FILTER_NAME_EMPTY,
    MSG_FILTER_REMOVED, MSG_FILTER_SAVED, MSG_FILTER_UNKNOWN, MSG_FILTER_UNKNOWN_SUFFIX,
    MSG_FILTER_VIEW_APPLIED,
};
use super::super::ui::sidebar_width;
use super::super::*;

/// Start of the local week (Monday 00:00) containing `now`.
fn week_start(now: chrono::NaiveDateTime) -> chrono::NaiveDateTime {
    let days_since_monday = i64::from(now.weekday().num_days_from_monday());
    now.date().and_time(chrono::NaiveTime::MIN) - chrono::Duration::days(days_since_monday)
}

impl TodoModule {
    /// Weekly automatic archive: runs once per local week at Monday 00:00
    /// (Sunday midnight) and moves every completed, non-archived todo into the
    /// archive. The run is tracked by `TodoStore::last_auto_archive`, so tasks
    /// completed during the week stay untouched until the next Monday. Returns
    /// how many items were archived.
    pub fn auto_archive_weekly(&mut self, tx: Option<&mpsc::UnboundedSender<Action>>) -> usize {
        let now = chrono::Local::now().naive_local();
        let start = week_start(now);
        match self
            .store
            .last_auto_archive
            .as_deref()
            .and_then(parse_stamp)
        {
            Some(last) if last >= start => return 0,
            Some(_) => {}
            None => {
                // First run (fresh or upgraded store): record the baseline so
                // the next archive happens at the upcoming Monday 00:00.
                self.store.last_auto_archive = Some(now.format(DATE_TIME_FMT).to_string());
                self.persist();
                return 0;
            }
        }
        let stamp = now.format(DATE_TIME_FMT).to_string();
        let mut count = 0;
        for item in &mut self.store.items {
            if item.is_archived() || item.status != TodoStatus::Done {
                continue;
            }
            item.archived_at = Some(stamp.clone());
            count += 1;
        }
        self.store.last_auto_archive = Some(stamp);
        self.persist();
        if count > 0
            && let Some(tx) = tx
        {
            Self::notify(
                tx,
                format!("{MSG_AUTO_ARCHIVE_PREFIX}{count}{MSG_AUTO_ARCHIVE_SUFFIX}"),
                false,
            );
        }
        count
    }

    pub fn sidebar_entries(&self) -> Vec<SidebarEntry> {
        let mut entries = Vec::new();
        entries.push(SidebarEntry::All);
        entries.extend(
            self.store
                .collections
                .iter()
                .cloned()
                .map(SidebarEntry::Collection),
        );
        entries.push(SidebarEntry::Archive);
        for repo in &self.store.repo_collections {
            entries.push(SidebarEntry::RepoCollection(repo.clone()));
            if self.collapsed_repos.contains(repo) {
                continue;
            }
            if let Some(names) = self.store.repo_sub_collections.get(repo) {
                entries.extend(
                    names
                        .iter()
                        .cloned()
                        .map(|name| SidebarEntry::RepoSubCollection {
                            repo: repo.clone(),
                            name,
                        }),
                );
            }
        }
        entries
    }

    /// True when `repo` has at least one nested sub-collection to disclose.
    pub(crate) fn repo_has_sub_collections(&self, repo: &str) -> bool {
        self.store
            .repo_sub_collections
            .get(repo)
            .is_some_and(|names| !names.is_empty())
    }

    pub(crate) fn repo_is_collapsed(&self, repo: &str) -> bool {
        self.collapsed_repos.contains(repo)
    }

    /// Expand `repo` so its nested sub-collections reappear in the sidebar.
    pub(crate) fn expand_repo(&mut self, repo: &str) {
        self.collapsed_repos.remove(repo);
    }

    /// Toggle whether `repo`'s nested sub-collections are listed in the sidebar.
    pub(crate) fn toggle_repo_collapse(&mut self, repo: &str) {
        if !self.repo_has_sub_collections(repo) {
            return;
        }
        if !self.collapsed_repos.remove(repo) {
            self.collapsed_repos.insert(repo.to_string());
        }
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
        let today = today_date();
        let mut items: Vec<&TodoItem> = self
            .store
            .items
            .iter()
            .filter(|i| {
                if !i.is_archived() {
                    return false;
                }
                if let Some(col_filter) = &self.archive_collection_filter
                    && i.collection.as_deref() != col_filter.as_deref()
                {
                    return false;
                }
                match self.archive_time_filter {
                    ArchiveTimeFilter::All => true,
                    ArchiveTimeFilter::Today => i
                        .archived_at
                        .as_deref()
                        .and_then(parse_stamp)
                        .is_some_and(|dt| dt.date() == today),
                    ArchiveTimeFilter::Last7Days => {
                        let cutoff = today - chrono::Duration::days(6);
                        i.archived_at
                            .as_deref()
                            .and_then(parse_stamp)
                            .is_some_and(|dt| dt.date() >= cutoff)
                    }
                    ArchiveTimeFilter::Last30Days => {
                        let cutoff = today - chrono::Duration::days(29);
                        i.archived_at
                            .as_deref()
                            .and_then(parse_stamp)
                            .is_some_and(|dt| dt.date() >= cutoff)
                    }
                }
            })
            .collect();
        items.sort_by(|a, b| b.archived_at.cmp(&a.archived_at).then(b.id.cmp(&a.id)));
        items
    }

    pub fn has_active_filter(&self) -> bool {
        !self.filter.is_empty()
            || self.tag_filter.is_some()
            || (self.in_archive_view()
                && (self.archive_time_filter != ArchiveTimeFilter::All
                    || self.archive_collection_filter.is_some()))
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
        } else if let Some(arch_span) = body.strip_prefix("archived:") {
            let today = today_date();
            let archived_date = item
                .archived_at
                .as_deref()
                .and_then(parse_stamp)
                .map(|dt| dt.date());
            match arch_span {
                "today" => archived_date == Some(today),
                "week" => {
                    let cutoff = today - chrono::Duration::days(6);
                    archived_date.is_some_and(|d| d >= cutoff)
                }
                "month" => {
                    let cutoff = today - chrono::Duration::days(29);
                    archived_date.is_some_and(|d| d >= cutoff)
                }
                _ => Self::matches_plain(item, body),
            }
        } else if let Some(col_needle) = body.strip_prefix("in:") {
            if col_needle == "none" || col_needle == "未分类" {
                item.collection.is_none()
            } else {
                item.collection
                    .as_deref()
                    .is_some_and(|c| c.to_lowercase().contains(col_needle))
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
            SidebarEntry::Collection(name)
            | SidebarEntry::RepoCollection(name)
            | SidebarEntry::RepoSubCollection { name, .. } => self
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
            SidebarEntry::Collection(name)
            | SidebarEntry::RepoCollection(name)
            | SidebarEntry::RepoSubCollection { name, .. } => self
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
        if !self.has_active_filter() {
            return;
        }
        let selected = self.selected_item_id();
        self.filter.clear();
        self.tag_filter = None;
        if self.in_archive_view() {
            self.archive_time_filter = ArchiveTimeFilter::All;
            self.archive_collection_filter = None;
        }
        self.clear_multi();
        self.preserve_selection_after_visible_change(selected);
        Self::notify(tx, MSG_CLEAR_FILTER.to_string(), false);
    }

    pub(crate) fn cycle_archive_time_filter(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let selected = self.selected_item_id();
        self.archive_time_filter = self.archive_time_filter.next();
        self.preserve_selection_after_visible_change(selected);
        Self::notify(
            tx,
            format!("归档时间筛选：{}", self.archive_time_filter.label()),
            false,
        );
    }

    pub(crate) fn cycle_archive_collection_filter(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let mut choices: Vec<Option<Option<String>>> = vec![None];
        let mut cols: Vec<String> = self
            .store
            .items
            .iter()
            .filter(|i| i.is_archived())
            .filter_map(|i| i.collection.clone())
            .collect();
        cols.sort();
        cols.dedup();
        for c in cols {
            choices.push(Some(Some(c)));
        }
        if self
            .store
            .items
            .iter()
            .any(|i| i.is_archived() && i.collection.is_none())
        {
            choices.push(Some(None));
        }
        if choices.len() <= 1 {
            Self::notify(tx, "归档中没有可筛选的集合".to_string(), false);
            return;
        }
        let cur_pos = choices
            .iter()
            .position(|c| *c == self.archive_collection_filter)
            .unwrap_or(0);
        let next = choices[(cur_pos + 1) % choices.len()].clone();
        let selected = self.selected_item_id();
        self.archive_collection_filter = next;
        self.preserve_selection_after_visible_change(selected);
        let label = match &self.archive_collection_filter {
            None => "全部集合".to_string(),
            Some(Some(name)) => format!("@{name}"),
            Some(None) => "未分类".to_string(),
        };
        Self::notify(tx, format!("归档集合筛选：{label}"), false);
    }

    pub(crate) fn open_tag_picker(&mut self) {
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

    /// Sidebar entry index under the mouse cursor, based on the last render.
    pub(crate) fn sidebar_entry_at(&self, abs_x: u16, abs_y: u16) -> Option<usize> {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return None;
        }
        let width = sidebar_width(self.last_area.width);
        if abs_x < self.last_area.x || abs_x >= self.last_area.x.saturating_add(width) {
            return None;
        }
        self.sidebar_hit_rows
            .iter()
            .find(|(y, _)| *y == abs_y)
            .map(|(_, idx)| *idx)
    }

    /// Collections can only be reordered within their own group: custom
    /// collections among themselves, and sub-collections within one repository.
    pub(crate) fn same_collection_group(a: &SidebarEntry, b: &SidebarEntry) -> bool {
        match (a, b) {
            (SidebarEntry::Collection(_), SidebarEntry::Collection(_)) => true,
            (
                SidebarEntry::RepoSubCollection { repo: ra, .. },
                SidebarEntry::RepoSubCollection { repo: rb, .. },
            ) => ra == rb,
            _ => false,
        }
    }

    /// Move `dragged` to `target`'s position among its siblings.
    pub(crate) fn reorder_collection(
        &mut self,
        dragged: &SidebarEntry,
        target: &SidebarEntry,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        if dragged == target || !Self::same_collection_group(dragged, target) {
            return false;
        }
        let Some(name) = dragged.collection_name() else {
            return false;
        };
        let Some(target_name) = target.collection_name() else {
            return false;
        };
        match dragged {
            SidebarEntry::Collection(_) => {
                let Some(from) = self.store.collections.iter().position(|c| c == name) else {
                    return false;
                };
                let Some(to) = self.store.collections.iter().position(|c| c == target_name) else {
                    return false;
                };
                if from == to {
                    return false;
                }
                self.record_undo();
                let item = self.store.collections.remove(from);
                self.store.collections.insert(to, item);
            }
            SidebarEntry::RepoSubCollection { repo, .. } => {
                let Some(names) = self.store.repo_sub_collections.get(repo) else {
                    return false;
                };
                let Some(from) = names.iter().position(|n| n == name) else {
                    return false;
                };
                let Some(to) = names.iter().position(|n| n == target_name) else {
                    return false;
                };
                if from == to {
                    return false;
                }
                self.record_undo();
                if let Some(names) = self.store.repo_sub_collections.get_mut(repo) {
                    let item = names.remove(from);
                    names.insert(to, item);
                }
            }
            _ => return false,
        }
        self.focus = TodoFocus::Sidebar;
        self.sidebar_selected = self
            .sidebar_entries()
            .iter()
            .position(|entry| entry == dragged)
            .unwrap_or(self.sidebar_selected);
        self.persist();
        Self::notify(
            tx,
            format!("{MSG_COLLECTION_MOVED_PREFIX}{name}{MSG_COLLECTION_MOVED_SUFFIX}"),
            false,
        );
        true
    }

    /// Handle sidebar mouse drag-and-drop reordering. Returns `true` when the
    /// event belongs to a collection drag and must not reach the board.
    pub(crate) fn handle_sidebar_mouse(
        &mut self,
        mouse: MouseEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        if self.modal != TodoModal::None {
            return false;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let Some(idx) = self.sidebar_entry_at(mouse.column, mouse.row) else {
                    return false;
                };
                let Some(entry) = self.sidebar_entries().get(idx).cloned() else {
                    return false;
                };
                if !matches!(
                    entry,
                    SidebarEntry::Collection(_) | SidebarEntry::RepoSubCollection { .. }
                ) {
                    return false;
                }
                self.collection_drag = Some(TodoCollectionDrag { entry, target: idx });
                true
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if self.collection_drag.is_none() {
                    return false;
                }
                let hover = self
                    .sidebar_entry_at(mouse.column, mouse.row)
                    .and_then(|idx| {
                        self.sidebar_entries()
                            .get(idx)
                            .cloned()
                            .map(|entry| (idx, entry))
                    });
                if let Some((idx, target)) = hover
                    && let Some(drag) = &mut self.collection_drag
                    && Self::same_collection_group(&drag.entry, &target)
                {
                    drag.target = idx;
                }
                true
            }
            MouseEventKind::Up(MouseButton::Left) => {
                let Some(drag) = self.collection_drag.take() else {
                    return false;
                };
                let target = self.sidebar_entries().get(drag.target).cloned();
                if let Some(target) = target
                    && target != drag.entry
                    && Self::same_collection_group(&drag.entry, &target)
                {
                    self.reorder_collection(&drag.entry, &target, tx);
                }
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::week_start;

    #[test]
    fn test_week_start_is_monday_midnight() {
        let sunday_night = chrono::NaiveDate::from_ymd_opt(2026, 12, 27)
            .unwrap()
            .and_hms_opt(23, 59, 0)
            .unwrap();
        let monday_of_that_week = chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
            .unwrap()
            .and_time(chrono::NaiveTime::MIN);
        let next_monday = chrono::NaiveDate::from_ymd_opt(2026, 12, 28)
            .unwrap()
            .and_time(chrono::NaiveTime::MIN);
        // Sunday night still belongs to the week that started on Monday the 21st.
        assert_eq!(week_start(sunday_night), monday_of_that_week);
        // Monday 00:00 starts a new week.
        assert_eq!(week_start(next_monday), next_monday);
    }
}
