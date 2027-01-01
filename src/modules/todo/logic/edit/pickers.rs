use super::*;

impl TodoModule {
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
}
