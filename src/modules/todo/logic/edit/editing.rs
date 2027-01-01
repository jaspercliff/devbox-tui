use super::*;

impl TodoModule {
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
}
