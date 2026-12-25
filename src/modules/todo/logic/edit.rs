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

    /// Items shown in column `col` for the current sidebar entry.
    pub fn column_items(&self, col: TodoColumn) -> Vec<&TodoItem> {
        self.visible_items()
            .into_iter()
            .filter(|i| i.status == col.status())
            .collect()
    }

    /// Index of the selected item in [`Self::visible_items`] (board mode maps via column).
    pub(crate) fn selected_visible_index(&self) -> Option<usize> {
        let items = self.visible_items();
        if self.in_archive_view() {
            return (!items.is_empty()).then(|| self.list_selected.min(items.len() - 1));
        }
        let target = self.board_column.status();
        let mut seen = 0usize;
        for (idx, item) in items.iter().enumerate() {
            if item.status == target {
                if seen == self.board_selected {
                    return Some(idx);
                }
                seen += 1;
            }
        }
        None
    }

    pub(crate) fn clamp_selections(&mut self) {
        let entries_len = self.store.collections.len() + 2;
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
    }

    pub(crate) fn persist(&mut self) {
        self.clamp_selections();
        if let Some(path) = &self.path {
            save_to(path, &self.store);
        }
    }

    /// Choose the first non-empty board column as the active one (Todo first).
    pub(crate) fn sync_board_to_visible(&mut self) {
        self.space_pending = false;
        self.list_selected = 0;
        self.board_selected = 0;
        self.board_column = TodoColumn::ALL
            .into_iter()
            .find(|col| !self.column_items(*col).is_empty())
            .unwrap_or(TodoColumn::Todo);
        self.clamp_selections();
    }

    pub(crate) fn select_sidebar(&mut self, idx: usize) {
        let len = self.sidebar_entries().len();
        self.sidebar_selected = idx.min(len.saturating_sub(1));
        self.sync_board_to_visible();
    }

    pub(crate) fn selected_item_id(&self) -> Option<u64> {
        self.selected_visible_index()
            .and_then(|idx| self.visible_items().get(idx).map(|i| i.id))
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
    }

    /// Move the selected todo one column left (`dir = -1`) or right (`dir = 1`).
    pub(crate) fn move_selected(&mut self, dir: i32, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, "当前列没有待办".to_string(), true);
            return;
        };
        let current = self
            .store
            .items
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.status)
            .unwrap_or(TodoStatus::Todo);
        let target_idx = (current.index() as i32 + dir).clamp(0, 2) as usize;
        if target_idx == current.index() {
            Self::notify(tx, "已经在最左 / 最右列".to_string(), true);
            return;
        }
        let next = TodoStatus::ALL[target_idx];
        if let Some(title) = self.set_status(id, next) {
            self.follow_board_item(id);
            Self::notify(tx, format!("'{title}' → {}", next.label()), false);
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

    pub(crate) fn set_tags(&mut self, id: u64, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let mut tags: Vec<String> = Vec::new();
        for part in raw.split([',', ' ', '，']) {
            let tag = part.trim().trim_start_matches('#').trim();
            if !tag.is_empty() && !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                tags.push(tag.to_string());
            }
        }
        if let Some(item) = self.store.items.iter_mut().find(|i| i.id == id) {
            item.tags = tags.clone();
            self.persist();
            let display = if tags.is_empty() {
                "（无）".to_string()
            } else {
                tags.iter()
                    .map(|t| format!("#{t}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            Self::notify(tx, format!("标签已更新：{display}"), false);
        }
    }

    pub(crate) fn notify(tx: &mpsc::UnboundedSender<Action>, message: String, is_error: bool) {
        let _ = tx.send(Action::Notify { message, is_error });
    }

    pub(crate) fn is_reserved_collection_name(name: &str) -> bool {
        name.eq_ignore_ascii_case("all") || name == "归档"
    }

    pub(crate) fn add_todo(&mut self, title: String, tx: &mpsc::UnboundedSender<Action>) {
        let (title, tags) = Self::split_title_and_tags(&title);
        if title.is_empty() {
            Self::notify(tx, "标题不能为空".to_string(), true);
            return;
        }
        let collection = match self.current_entry() {
            SidebarEntry::Collection(name) => Some(name),
            _ => None,
        };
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
            collection,
            remind_at: None,
            remind_fired: false,
            remind_repeat: None,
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
        Self::notify(tx, format!("已新建待办 '{title}'"), false);
    }

    pub(crate) fn rename_todo(
        &mut self,
        id: u64,
        title: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let title = title.trim().to_string();
        if title.is_empty() {
            Self::notify(tx, "标题不能为空".to_string(), true);
            return;
        }
        if let Some(item) = self.store.items.iter_mut().find(|i| i.id == id) {
            item.title = title.clone();
            self.persist();
            Self::notify(tx, format!("已更新 '{title}'"), false);
        }
    }

    pub(crate) fn set_status(&mut self, id: u64, status: TodoStatus) -> Option<String> {
        let item = self.store.items.iter_mut().find(|i| i.id == id)?;
        item.status = status;
        if status == TodoStatus::Done {
            if item.completed_at.is_none() {
                item.completed_at = Some(now_stamp());
            }
        } else {
            item.completed_at = None;
        }
        let title = item.title.clone();
        self.persist();
        if !self.in_archive_view() {
            self.follow_board_item(id);
        }
        Some(title)
    }

    /// Set or clear the reminder for a todo. Changing the time re-arms the notification.
    pub(crate) fn set_reminder(
        &mut self,
        id: u64,
        remind_at: Option<String>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(item) = self.store.items.iter_mut().find(|i| i.id == id) else {
            return;
        };
        let title = item.title.clone();
        item.remind_at = remind_at.clone();
        item.remind_fired = false;
        self.persist();
        match remind_at {
            Some(stamp) => Self::notify(tx, format!("⏰ '{title}' 将在 {stamp} 提醒"), false),
            None => Self::notify(tx, format!("已清除 '{title}' 的提醒"), false),
        }
    }

    /// Set or change the recurrence rule of a todo's reminder.
    pub(crate) fn set_reminder_repeat(
        &mut self,
        id: u64,
        repeat: Option<ReminderRepeat>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(item) = self.store.items.iter_mut().find(|i| i.id == id) else {
            return;
        };
        item.remind_repeat = repeat;
        if item.remind_at.is_none() && repeat.is_some() {
            let now = chrono::Local::now().naive_local();
            let tomorrow = now
                .date()
                .succ_opt()
                .and_then(|d| chrono::NaiveTime::from_hms_opt(9, 0, 0).map(|t| d.and_time(t)));
            if let Some(dt) = tomorrow {
                item.remind_at = Some(dt.format("%Y-%m-%d %H:%M").to_string());
            }
        }
        item.remind_fired = false;
        let title = item.title.clone();
        let at = item.remind_at.clone();
        self.persist();
        let desc = match repeat {
            Some(r) => format!("{}，{} ({})", r.label(), title, at.unwrap_or_default()),
            None => format!("已关闭重复提醒：{title}"),
        };
        Self::notify(tx, desc, false);
    }

    /// Cycle repeat rule on the selected todo: none → daily → weekly → none.
    pub(crate) fn cycle_reminder_repeat(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, "当前列表没有待办".to_string(), true);
            return;
        };
        let next = match self
            .store
            .items
            .iter()
            .find(|i| i.id == id)
            .and_then(|i| i.remind_repeat)
        {
            None => Some(ReminderRepeat::Daily),
            Some(ReminderRepeat::Daily) => Some(ReminderRepeat::Weekly),
            Some(ReminderRepeat::Weekly) => None,
        };
        self.set_reminder_repeat(id, next, tx);
    }

    /// Fire reminders that are due. Completed and archived todos are skipped.
    /// One-shot reminders fire once; daily/weekly reminders re-arm at the next
    /// occurrence after the current time.
    pub fn check_reminders(&mut self, tx: Option<&mpsc::UnboundedSender<Action>>) -> usize {
        let now = chrono::Local::now().naive_local();
        let mut due: Vec<(u64, String, Option<ReminderRepeat>)> = Vec::new();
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
                match item.remind_repeat {
                    Some(repeat) => {
                        let mut next = dt;
                        while next <= now {
                            next += chrono::Duration::days(repeat.days());
                        }
                        item.remind_at = Some(next.format("%Y-%m-%d %H:%M").to_string());
                        item.remind_fired = false;
                    }
                    None => {
                        item.remind_fired = true;
                    }
                }
                due.push((item.id, item.title.clone(), item.remind_repeat));
            }
        }
        if due.is_empty() {
            return 0;
        }
        self.persist();
        if self.system_notify {
            for (_, title, _) in &due {
                send_system_notification("Todo 提醒", title);
            }
        }
        if let Some(tx) = tx {
            if due.len() == 1 {
                let (_, title, repeat) = &due[0];
                let suffix = repeat
                    .map(|r| format!(" ({})", r.label()))
                    .unwrap_or_default();
                Self::notify(tx, format!("⏰ 提醒{suffix}: {title}"), false);
            } else {
                Self::notify(tx, format!("⏰ {} 项待办到提醒时间", due.len()), false);
            }
        }
        due.len()
    }

    pub(crate) fn reminder_option_count(has_reminder: bool) -> usize {
        REMINDER_CLEAR + usize::from(has_reminder)
    }

    pub(crate) fn open_reminder_picker(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.in_archive_view() {
            Self::notify(tx, "归档中的待办不能设置提醒".to_string(), true);
            return;
        }
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, "当前列表没有待办".to_string(), true);
            return;
        };
        self.modal = TodoModal::ReminderPicker { id, selected: 0 };
    }
}
