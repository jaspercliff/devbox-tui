use super::*;

impl TodoModule {
    pub(super) fn handle_modal_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        if self.modal == TodoModal::None {
            return false;
        }
        let modal = std::mem::replace(&mut self.modal, TodoModal::None);
        match modal {
            TodoModal::None => false,
            TodoModal::New { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.add_todo(buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::New { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::New { buffer };
                    }
                    _ => self.modal = TodoModal::New { buffer },
                }
                true
            }
            TodoModal::Edit { id, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.rename_todo(id, buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::Edit { id, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::Edit { id, buffer };
                    }
                    _ => self.modal = TodoModal::Edit { id, buffer },
                }
                true
            }
            TodoModal::NewCollection { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.add_collection(buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::NewCollection { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::NewCollection { buffer };
                    }
                    _ => self.modal = TodoModal::NewCollection { buffer },
                }
                true
            }
            TodoModal::RenameCollection { old, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.rename_collection(&old, buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::RenameCollection { old, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::RenameCollection { old, buffer };
                    }
                    _ => self.modal = TodoModal::RenameCollection { old, buffer },
                }
                true
            }
            TodoModal::Tags { id, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.set_tags(id, &buffer, tx),
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::Tags { id, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::Tags { id, buffer };
                    }
                    _ => self.modal = TodoModal::Tags { id, buffer },
                }
                true
            }
            TodoModal::ReminderPicker { id, mut selected } => {
                let has_reminder = self
                    .store
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .is_some_and(|i| i.remind_at.is_some());
                let option_count = Self::reminder_option_count(has_reminder);
                selected = selected.min(option_count.saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(option_count - 1);
                        self.modal = TodoModal::ReminderPicker { id, selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::ReminderPicker { id, selected };
                    }
                    KeyCode::Enter => {
                        if selected < REMINDER_PRESETS.len() {
                            if let Some(stamp) = preset_reminder_stamp(selected) {
                                self.set_reminder(id, Some(stamp), tx);
                            }
                        } else if selected == REMINDER_PRESETS.len() {
                            // Custom time input, prefilled with the current reminder or now + 1h.
                            let buffer = self
                                .store
                                .items
                                .iter()
                                .find(|i| i.id == id)
                                .and_then(|i| i.remind_at.clone())
                                .unwrap_or_else(|| {
                                    (chrono::Local::now().naive_local()
                                        + chrono::Duration::hours(1))
                                    .format("%Y-%m-%d %H:%M")
                                    .to_string()
                                });
                            self.modal = TodoModal::ReminderInput { id, buffer };
                        } else if selected == REMINDER_REPEAT_DAILY {
                            self.set_reminder_repeat(id, Some(ReminderRepeat::Daily), tx);
                        } else if selected == REMINDER_REPEAT_WEEKLY {
                            self.set_reminder_repeat(id, Some(ReminderRepeat::Weekly), tx);
                        } else if selected == REMINDER_CLEAR {
                            self.set_reminder_repeat(id, None, tx);
                            self.set_reminder(id, None, tx);
                        } else {
                            self.set_reminder(id, None, tx);
                        }
                    }
                    _ => self.modal = TodoModal::ReminderPicker { id, selected },
                }
                true
            }
            TodoModal::ReminderInput { id, mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => match parse_reminder_input(&buffer) {
                        Ok(dt) => {
                            let stamp = dt.format("%Y-%m-%d %H:%M").to_string();
                            self.set_reminder(id, Some(stamp), tx);
                        }
                        Err(msg) => {
                            Self::notify(tx, msg, true);
                            self.modal = TodoModal::ReminderInput { id, buffer };
                        }
                    },
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::ReminderInput { id, buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::ReminderInput { id, buffer };
                    }
                    _ => self.modal = TodoModal::ReminderInput { id, buffer },
                }
                true
            }
            TodoModal::ConfirmDelete {
                id,
                title,
                from_archive,
            } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.delete_selected(tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => {
                        self.modal = TodoModal::ConfirmDelete {
                            id,
                            title,
                            from_archive,
                        }
                    }
                }
                true
            }
            TodoModal::ConfirmDeleteCollection { name } => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.delete_collection(&name, tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = TodoModal::ConfirmDeleteCollection { name },
                }
                true
            }
            TodoModal::ConfirmClearArchive => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.clear_archive(tx);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = TodoModal::ConfirmClearArchive,
                }
                true
            }
            TodoModal::Filter {
                mut buffer,
                original,
            } => {
                match key.code {
                    KeyCode::Esc => {
                        // Cancel: restore the filter that was active before `/`.
                        self.apply_filter(original);
                    }
                    KeyCode::Enter => {
                        self.apply_filter(buffer.clone());
                        if !self.filter.is_empty() {
                            Self::notify(tx, format!("过滤：/{}（Esc 清除）", self.filter), false);
                        }
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.apply_filter(buffer.clone());
                        self.modal = TodoModal::Filter { buffer, original };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.apply_filter(buffer.clone());
                        self.modal = TodoModal::Filter { buffer, original };
                    }
                    _ => self.modal = TodoModal::Filter { buffer, original },
                }
                true
            }
            TodoModal::TagPicker { mut selected } => {
                let mut tags = vec!["All".to_string()];
                tags.extend(self.available_tags());
                selected = selected.min(tags.len().saturating_sub(1));
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Char('j') | KeyCode::Down => {
                        selected = (selected + 1).min(tags.len().saturating_sub(1));
                        self.modal = TodoModal::TagPicker { selected };
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        selected = selected.saturating_sub(1);
                        self.modal = TodoModal::TagPicker { selected };
                    }
                    KeyCode::Enter => {
                        let tag = tags
                            .get(selected)
                            .cloned()
                            .unwrap_or_else(|| "All".to_string());
                        if tag == "All" {
                            self.apply_tag_filter(None);
                            Self::notify(tx, "已清除标签过滤".to_string(), false);
                        } else {
                            self.apply_tag_filter(Some(tag.clone()));
                            Self::notify(tx, format!("按标签过滤：#{tag}"), false);
                        }
                    }
                    _ => self.modal = TodoModal::TagPicker { selected },
                }
                true
            }
            TodoModal::ExportMarkdown { mut buffer } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => {
                        let path = buffer.clone();
                        self.export_markdown(&path, tx);
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        self.modal = TodoModal::ExportMarkdown { buffer };
                    }
                    KeyCode::Char(c) => {
                        buffer.push(c);
                        self.modal = TodoModal::ExportMarkdown { buffer };
                    }
                    _ => self.modal = TodoModal::ExportMarkdown { buffer },
                }
                true
            }
        }
    }

    pub(super) fn handle_sidebar_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        let entries_len = self.sidebar_entries().len();
        match key.code {
            KeyCode::Char('/') => self.open_filter(),
            KeyCode::Char('T') => self.open_tag_picker(),
            KeyCode::Char('E') => {
                self.modal = TodoModal::ExportMarkdown {
                    buffer: "todos.md".to_string(),
                };
            }
            KeyCode::Esc => self.clear_filter(tx),
            KeyCode::Char('j') | KeyCode::Down => {
                self.select_sidebar((self.sidebar_selected + 1).min(entries_len - 1));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.select_sidebar(self.sidebar_selected.saturating_sub(1));
            }
            KeyCode::Char('g') => self.select_sidebar(0),
            KeyCode::Char('G') => self.select_sidebar(entries_len.saturating_sub(1)),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter | KeyCode::Tab => {
                self.focus = TodoFocus::List;
                self.space_pending = false;
            }
            KeyCode::Char('n') => {
                self.modal = TodoModal::NewCollection {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('e') => match self.current_entry() {
                SidebarEntry::Collection(name) => {
                    self.modal = TodoModal::RenameCollection {
                        buffer: name.clone(),
                        old: name,
                    };
                }
                _ => Self::notify(tx, "All 和归档不能重命名".to_string(), true),
            },
            KeyCode::Char('d') | KeyCode::Delete => match self.current_entry() {
                SidebarEntry::Collection(name) => {
                    self.modal = TodoModal::ConfirmDeleteCollection { name };
                }
                _ => Self::notify(tx, "All 和归档不能删除".to_string(), true),
            },
            _ => {}
        }
    }

    pub(super) fn toggle_archive_view(&mut self) {
        if self.in_archive_view() {
            self.select_sidebar(0);
        } else {
            let last = self.sidebar_entries().len().saturating_sub(1);
            self.select_sidebar(last);
        }
        self.focus = TodoFocus::List;
        self.space_pending = false;
    }

    pub(super) fn handle_board_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        // Space prefix + h/l moves the selected todo between columns (focus follows).
        if self.space_pending {
            self.space_pending = false;
            match key.code {
                KeyCode::Char('h') | KeyCode::Left => {
                    self.move_selected(-1, tx);
                    return;
                }
                KeyCode::Char('l') | KeyCode::Right => {
                    self.move_selected(1, tx);
                    return;
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    self.move_selected_vertical(1, tx);
                    return;
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.move_selected_vertical(-1, tx);
                    return;
                }
                KeyCode::Char(' ') | KeyCode::Esc => return,
                _ => {}
            }
        }
        let col_len = self.column_items(self.board_column).len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if col_len > 0 {
                    self.board_selected = (self.board_selected + 1).min(col_len - 1);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.board_selected = self.board_selected.saturating_sub(1);
            }
            KeyCode::Char('g') => self.board_selected = 0,
            KeyCode::Char('G') => self.board_selected = col_len.saturating_sub(1),
            KeyCode::Char('l') | KeyCode::Right => {
                let next = (self.board_column.index() + 1).min(TodoColumn::ALL.len() - 1);
                self.switch_board_column(next);
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.switch_board_column(self.board_column.index().saturating_sub(1));
            }
            KeyCode::Char(' ') => {
                self.space_pending = true;
                Self::notify(
                    tx,
                    "已按下 Space：h/l 换列，j/k 排序，Space 取消".to_string(),
                    false,
                );
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = TodoFocus::Sidebar;
            }
            KeyCode::Char('n') => {
                self.modal = TodoModal::New {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('e') | KeyCode::Enter => {
                if let Some(id) = self.selected_item_id()
                    && let Some(title) = self.item_title(id)
                {
                    self.modal = TodoModal::Edit { id, buffer: title };
                }
            }
            KeyCode::Char('/') => self.open_filter(),
            KeyCode::Char('T') => self.open_tag_picker(),
            KeyCode::Esc => self.clear_filter(tx),
            KeyCode::Char('r') => self.open_reminder_picker(tx),
            KeyCode::Char('R') => self.cycle_reminder_repeat(tx),
            KeyCode::Char('t') => {
                if let Some(id) = self.selected_item_id() {
                    let buffer = self
                        .store
                        .items
                        .iter()
                        .find(|i| i.id == id)
                        .map(|i| i.tags.join(", "))
                        .unwrap_or_default();
                    self.modal = TodoModal::Tags { id, buffer };
                } else {
                    Self::notify(tx, "当前列没有待办".to_string(), true);
                }
            }
            KeyCode::Char('E') => {
                self.modal = TodoModal::ExportMarkdown {
                    buffer: "todos.md".to_string(),
                };
            }
            KeyCode::Char('a') => self.archive_selected(tx),
            KeyCode::Char('A') => self.archive_all_done(tx),
            KeyCode::Char('d') | KeyCode::Delete => self.request_delete(),
            KeyCode::Char('C') => {
                Self::notify(tx, "请在归档视图中清空归档".to_string(), true);
            }
            KeyCode::Char('v') => self.toggle_archive_view(),
            _ => {}
        }
    }

    /// Switch the board column while keeping the selection index within range.
    pub(super) fn switch_board_column(&mut self, idx: usize) {
        let idx = idx.min(TodoColumn::ALL.len() - 1);
        self.board_column = TodoColumn::ALL[idx];
        let col_len = self.column_items(self.board_column).len();
        self.board_selected = self.board_selected.min(col_len.saturating_sub(1));
    }

    pub(super) fn handle_list_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if !self.in_archive_view() {
            return self.handle_board_key(key, tx);
        }
        let len = self.visible_items().len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if len > 0 {
                    self.list_selected = (self.list_selected + 1).min(len - 1);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.list_selected = self.list_selected.saturating_sub(1);
            }
            KeyCode::Char('g') => self.list_selected = 0,
            KeyCode::Char('G') => self.list_selected = len.saturating_sub(1),
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Tab | KeyCode::BackTab => {
                self.focus = TodoFocus::Sidebar;
                self.space_pending = false;
            }
            KeyCode::Char('n') => {
                self.modal = TodoModal::New {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('e') | KeyCode::Enter => {
                self.restore_selected(tx);
            }
            KeyCode::Char('d') | KeyCode::Delete => self.request_delete(),
            KeyCode::Char('u') => self.restore_selected(tx),
            KeyCode::Char('C') => {
                if self.archived_count() > 0 {
                    self.modal = TodoModal::ConfirmClearArchive;
                }
            }
            KeyCode::Char('v') => self.toggle_archive_view(),
            KeyCode::Char('/') => self.open_filter(),
            KeyCode::Char('T') => self.open_tag_picker(),
            KeyCode::Char('t') => {
                if let Some(id) = self.selected_item_id() {
                    let buffer = self
                        .store
                        .items
                        .iter()
                        .find(|i| i.id == id)
                        .map(|i| i.tags.join(", "))
                        .unwrap_or_default();
                    self.modal = TodoModal::Tags { id, buffer };
                }
            }
            KeyCode::Char('E') => {
                self.modal = TodoModal::ExportMarkdown {
                    buffer: "todos.md".to_string(),
                };
            }
            KeyCode::Esc => self.clear_filter(tx),
            _ => {}
        }
    }
}
