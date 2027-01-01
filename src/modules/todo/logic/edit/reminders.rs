use super::*;

impl TodoModule {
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
    pub(in crate::modules::todo::logic) fn apply_status_change(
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
}
