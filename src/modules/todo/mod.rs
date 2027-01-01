use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use ratatui::{Frame, layout::Rect, widgets::ListState};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::{
    action::{Action, TodoAction},
    modules::Module,
};

use constants::*;

mod constants;
mod git_bridge;
mod keys;
mod logic;
mod state;
#[cfg(test)]
mod tests;
mod ui;

pub use state::*;

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(super) mod click_kind {
    pub const SIDEBAR: u16 = 1; // a = sidebar entry index
    pub const BOARD_COL: u16 = 2; // a = column index
    pub const BOARD_ITEM: u16 = 3; // a = column index, b = row index
    pub const LIST_ITEM: u16 = 4; // a = row index in archive list
    pub const MODAL_OPTION: u16 = 5; // a = option index (tag/reminder/picker)
    pub const CONFIRM: u16 = 6; // a = 1 confirm, 0 cancel
    pub const INPUT: u16 = 7; // double-click submits input modal
    pub const BRANCH_PREFIX: u16 = 8; // a = branch prefix index
    pub const BOARD_SUBTASK: u16 = 9; // a = column index, b = packed (todo row, subtask row)
    pub const BOARD_SUBTASK_TOGGLE: u16 = 10; // a = column index, b = packed (todo row, subtask row)

    /// Low bits of the packed `BOARD_SUBTASK` payload hold the subtask row.
    pub const BOARD_SUBTASK_BITS: u16 = 6;
    pub const BOARD_SUBTASK_LIMIT: usize = 1 << BOARD_SUBTASK_BITS;
    pub const BOARD_ITEM_LIMIT: usize = ((u16::MAX as usize) + 1) >> BOARD_SUBTASK_BITS;

    pub fn pack_board_subtask(todo_row: usize, subtask_row: usize) -> Option<u16> {
        if todo_row >= BOARD_ITEM_LIMIT || subtask_row >= BOARD_SUBTASK_LIMIT {
            return None;
        }
        Some(((todo_row as u16) << BOARD_SUBTASK_BITS) | subtask_row as u16)
    }

    pub fn unpack_board_subtask(packed: u16) -> (usize, usize) {
        (
            (packed >> BOARD_SUBTASK_BITS) as usize,
            (packed & (BOARD_SUBTASK_LIMIT as u16 - 1)) as usize,
        )
    }
}

impl TodoModule {
    /// Navigation keys stay available in read-only mode (newer store version),
    /// while every mutating key is rejected with a toast.
    fn is_readonly_safe_key(key: KeyEvent) -> bool {
        matches!(
            key.code,
            KeyCode::Esc
                | KeyCode::Up
                | KeyCode::Down
                | KeyCode::Left
                | KeyCode::Right
                | KeyCode::Tab
                | KeyCode::BackTab
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::Home
                | KeyCode::End
        ) || matches!(key.code, KeyCode::Char(c) if READONLY_SAFE_CHARS.contains(&c))
    }
}

impl Module for TodoModule {
    fn title(&self) -> &'static str {
        "Todo"
    }

    /// Any open modal captures keys so global shortcuts (`q` quit, `?` help,
    /// `1`-`5` tab switch, `:` command) never fire while typing in a Todo input.
    fn is_capturing_input(&self) -> bool {
        !matches!(self.modal, TodoModal::None)
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.read_only && !Self::is_readonly_safe_key(key) {
            Self::notify(tx, MSG_READ_ONLY.to_string(), true);
            return;
        }
        if self.handle_modal_key(key, tx) {
            self.pending_g = false;
            return;
        }
        match self.focus {
            TodoFocus::Sidebar => self.handle_sidebar_key(key, tx),
            TodoFocus::List => self.handle_list_key(key, tx),
        }
    }

    fn handle_mouse(&mut self, mouse: MouseEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.read_only {
            return;
        }
        if self.handle_sidebar_mouse(mouse, tx) {
            return;
        }
        if self.is_board() && self.focus == TodoFocus::List {
            self.handle_board_mouse(mouse, tx);
        }
    }

    fn handle_click(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.read_only {
            return;
        }
        self.handle_click_event(kind, a, b, double, tx);
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        if let Action::Todo(TodoAction::BranchNameGenerated { id, seq, result }) = action
            && self.accept_ai_reply(*seq)
        {
            match result {
                Ok(name) => {
                    if !self.apply_ai_branch_name(*id, name) {
                        let still_open = matches!(
                            &self.modal,
                            TodoModal::BranchName { id: modal_id, .. } if modal_id == id
                        );
                        if still_open {
                            Self::notify(tx, MSG_AI_BRANCH_INVALID.to_string(), true);
                        }
                    }
                }
                Err(err) => Self::notify(tx, err.clone(), true),
            }
        }
        if let Action::Todo(TodoAction::AiChunk { seq, chunk }) = action {
            if let TodoModal::AiSubtasks { viewer, .. } = &mut self.modal
                && viewer.seq == *seq
                && viewer.loading
            {
                viewer.append_chunk(chunk);
            }
            return;
        }
        if let Action::Todo(TodoAction::AiFinished { seq, result }) = action {
            if let TodoModal::AiSubtasks { viewer, .. } = &mut self.modal
                && viewer.seq == *seq
            {
                viewer.finish(result.clone());
                self.ai_pending = false;
            }
            return;
        }
        if !matches!(action, Action::Tick) {
            return;
        }
        if let Some(warning) = self.load_warning.take() {
            Self::notify(tx, warning, true);
        }
        if self.persist_dirty && self.persist_debounce_elapsed() {
            self.flush_persist();
        }
        if let Some(error) = self.save_error.take() {
            Self::notify(tx, error, true);
        }
        let cfg = crate::config::get();
        if self.last_archive_check.elapsed() >= Duration::from_secs(cfg.auto_archive_check_secs) {
            self.last_archive_check = Instant::now();
            self.auto_archive_weekly(Some(tx));
        }
        if self.last_reminder_check.elapsed() >= Duration::from_secs(cfg.reminder_check_secs) {
            self.last_reminder_check = Instant::now();
            self.check_reminders(Some(tx));
        }
        if self.last_branch_check.elapsed() >= Duration::from_secs(constants::BRANCH_CHECK_SECS) {
            self.last_branch_check = Instant::now();
            self.refresh_current_branch();
        }
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_todo(self, frame, area);
    }

    fn focus_context(&self) -> Option<String> {
        let mut parts = Vec::new();
        parts.push(match self.focus {
            TodoFocus::Sidebar => "Sidebar",
            TodoFocus::List => "List",
        });
        if self.in_archive_view() {
            parts.push("Archive");
        }
        if self.modal != TodoModal::None {
            parts.push("Modal");
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        if self.focus == TodoFocus::Sidebar {
            KEYBINDINGS_SIDEBAR
        } else if self.in_archive_view() {
            KEYBINDINGS_ARCHIVE
        } else {
            KEYBINDINGS_BOARD
        }
    }

    fn status_context(&self) -> String {
        let label = self.current_entry().label();
        let mut filter = String::new();
        if !self.filter.is_empty() {
            filter.push_str(&format!("{MSG_STATUS_FILTER_PREFIX}{}", self.filter));
        }
        if let Some(tag) = &self.tag_filter {
            filter.push_str(&format!("{MSG_FILTER_TAG_PREFIX}{tag}"));
        }
        if self.in_archive_view() {
            if self.archive_time_filter != ArchiveTimeFilter::All {
                filter.push_str(&format!(" · {}", self.archive_time_filter.label()));
            }
            if let Some(col) = &self.archive_collection_filter {
                let name = col.as_deref().unwrap_or("未分类");
                filter.push_str(&format!(" · @{name}"));
            }
        }
        let multi = if self.multi_selected.is_empty() {
            String::new()
        } else {
            format!("{MSG_MULTI_SUFFIX}{}", self.multi_selected.len())
        };
        let readonly = if self.read_only {
            STATUS_READ_ONLY_SUFFIX
        } else {
            ""
        };
        format!(
            "{label}{MSG_STATUS_TODO_PREFIX}{}{MSG_STATUS_PROGRESS_PREFIX}{}{MSG_STATUS_DONE_PREFIX}{}{MSG_STATUS_ARCHIVE_PREFIX}{}{MSG_SEPARATOR}{}{}{}{}{}{multi}{filter}{readonly}",
            self.count_for(TodoStatus::Todo),
            self.count_for(TodoStatus::InProgress),
            self.count_for(TodoStatus::Done),
            self.archived_count(),
            MSG_STATS_TODAY_PREFIX,
            self.completed_today_count(),
            MSG_STATS_SEPARATOR,
            MSG_STATS_WEEK_PREFIX,
            self.completed_week_count(),
        )
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        let mut parts = cmd.splitn(2, ' ');
        let head = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim();
        if self.read_only && !matches!(head, CMD_TODAY | CMD_OVERDUE | CMD_TAG) {
            Self::notify(tx, MSG_READ_ONLY.to_string(), true);
            return true;
        }
        match head {
            CMD_ADD if !arg.is_empty() => {
                self.add_todo(arg.to_string(), tx);
                true
            }
            CMD_ARCHIVE => {
                self.archive_all_done(tx);
                true
            }
            CMD_EXPORT | CMD_EXPORT_MD => {
                self.modal = TodoModal::ExportMarkdown {
                    buffer: if arg.is_empty() {
                        "todos.md".to_string()
                    } else {
                        arg.to_string()
                    },
                };
                true
            }
            CMD_IMPORT if !arg.is_empty() => {
                self.import_markdown(arg, tx);
                true
            }
            CMD_TAGS if !arg.is_empty() => {
                let ids = self.target_ids();
                if ids.len() == 1 {
                    self.set_tags(ids[0], arg, tx);
                } else if !ids.is_empty() {
                    self.add_tags_to_targets(&ids, arg, tx);
                }
                true
            }
            CMD_TAG => {
                self.open_tag_picker();
                true
            }
            CMD_MOVE if !arg.is_empty() => {
                let ids = self.target_ids();
                let target = if arg == MSG_NONE_VALUE || arg == MSG_UNCATEGORIZED {
                    None
                } else if self.collection_exists(arg) {
                    Some(arg.to_string())
                } else {
                    Self::notify(
                        tx,
                        format!(
                            "{MSG_COLLECTION_NOT_EXIST_PREFIX}{arg}{MSG_COLLECTION_NOT_EXIST_SUFFIX}"
                        ),
                        true,
                    );
                    return true;
                };
                self.move_targets_to_collection(&ids, target.as_deref(), tx);
                true
            }
            CMD_PRIORITY | CMD_PRIO if !arg.is_empty() => {
                match Priority::parse_input(arg) {
                    Some(priority) => {
                        let ids = self.target_ids();
                        self.set_priority_targets(&ids, priority, tx);
                    }
                    None => Self::notify(
                        tx,
                        format!("{MSG_INVALID_PRIORITY_PREFIX}{arg}{MSG_INVALID_PRIORITY_SUFFIX}"),
                        true,
                    ),
                }
                true
            }
            CMD_DUE => {
                let ids = self.target_ids();
                if arg.is_empty()
                    || arg == MSG_CLEAR_VALUE
                    || arg == MSG_NONE_VALUE
                    || arg == MSG_CLEAR_VALUE_CN
                {
                    self.set_due_targets(&ids, None, tx);
                } else {
                    match parse_due_input(arg) {
                        Ok(date) => self.set_due_targets(&ids, Some(date), tx),
                        Err(msg) => Self::notify(tx, msg, true),
                    }
                }
                true
            }
            CMD_NOTES => {
                if let Some(id) = self.selected_item_id() {
                    self.set_notes(id, arg, tx);
                } else {
                    Self::notify(tx, MSG_NO_TARGET.to_string(), true);
                }
                true
            }
            CMD_DETAIL => {
                self.open_detail(tx);
                true
            }
            CMD_SUBTASKS => {
                self.open_subtasks(tx);
                true
            }
            CMD_AI => {
                if let Some(id) = self.selected_item_id() {
                    self.request_ai_subtasks(id, tx);
                } else {
                    Self::notify(tx, MSG_AI_NO_ITEMS.to_string(), true);
                }
                true
            }
            CMD_FROM_BRANCH => {
                self.create_todo_from_branch(tx);
                true
            }
            CMD_FSAVE if !arg.is_empty() => {
                // `:fsave name=query` or `:fsave query` (name defaults to query).
                let (name, query) = match arg.split_once('=') {
                    Some((name, query)) => (name.trim(), query.trim()),
                    None => ("", arg),
                };
                self.save_filter_view(name, query, tx);
                true
            }
            CMD_FAPPLY if !arg.is_empty() => {
                self.apply_saved_filter(arg, tx);
                true
            }
            CMD_FDEL if !arg.is_empty() => {
                self.delete_saved_filter(arg, tx);
                true
            }
            CMD_TODAY | CMD_OVERDUE => {
                let token = if head == CMD_TODAY {
                    FILTER_DUE_TODAY
                } else {
                    FILTER_DUE_OVERDUE
                };
                self.apply_filter(token.to_string());
                Self::notify(tx, format!("{MSG_DUE_VIEW_APPLIED_PREFIX}{token}"), false);
                true
            }
            CMD_BRANCH | CMD_GIT_BRANCH => {
                self.open_branch_dialog(true, tx);
                true
            }
            CMD_REMINDERS => {
                self.open_reminder_list();
                true
            }
            CMD_REMIND_BATCH => {
                let ids = self.target_ids();
                if arg.is_empty() || arg == MSG_CLEAR_VALUE || arg == MSG_NONE_VALUE {
                    self.set_reminder_targets(&ids, None, tx);
                } else {
                    match parse_reminder_input(arg) {
                        Ok(dt) => self.set_reminder_targets(
                            &ids,
                            Some(dt.format(constants::DATE_TIME_FMT).to_string()),
                            tx,
                        ),
                        Err(msg) => Self::notify(tx, msg, true),
                    }
                }
                true
            }
            CMD_SUBADD if !arg.is_empty() => {
                let ids = self.target_ids();
                self.add_subtask_to_targets(&ids, arg, tx);
                true
            }
            CMD_REPEAT => {
                let mut parts = arg.splitn(2, ' ');
                let head = parts.next().unwrap_or("").trim();
                let rest = parts.next().unwrap_or("").trim();
                let ids = self.target_ids();
                if ids.is_empty() {
                    Self::notify(tx, MSG_NO_TARGET.to_string(), true);
                    return true;
                }
                match head {
                    REPEAT_ARG_UNTIL => {
                        let until = if rest.is_empty() || rest == MSG_CLEAR_VALUE {
                            Some(None)
                        } else {
                            match parse_due_input(rest) {
                                Ok(date) => Some(Some(format_due(date))),
                                Err(msg) => {
                                    Self::notify(tx, msg, true);
                                    return true;
                                }
                            }
                        };
                        self.set_repeat_limit_targets(&ids, until, None, tx);
                    }
                    REPEAT_ARG_TIMES => {
                        let times = if rest.is_empty() || rest == MSG_CLEAR_VALUE {
                            Some(None)
                        } else {
                            match rest.parse::<u32>() {
                                Ok(n) => Some(Some(n)),
                                Err(_) => {
                                    Self::notify(tx, MSG_REPEAT_INVALID.to_string(), true);
                                    return true;
                                }
                            }
                        };
                        self.set_repeat_limit_targets(&ids, None, times, tx);
                    }
                    _ => match ReminderRepeat::parse_input(arg) {
                        Some(rule) => self.set_repeat_targets(&ids, rule, tx),
                        None => Self::notify(tx, MSG_REPEAT_INVALID.to_string(), true),
                    },
                }
                true
            }
            CMD_SORT => {
                if arg.is_empty() {
                    self.cycle_board_sort(tx);
                } else {
                    match BoardSort::parse(arg) {
                        Some(sort) => self.set_board_sort(sort, tx),
                        None => Self::notify(tx, MSG_SORT_INVALID.to_string(), true),
                    }
                }
                true
            }
            CMD_CICON => {
                match arg.rsplit_once(' ') {
                    Some((name, icon)) if !name.trim().is_empty() => {
                        self.set_collection_icon(name, icon, tx);
                    }
                    _ => Self::notify(tx, MSG_CICON_USAGE.to_string(), true),
                }
                true
            }
            CMD_CCOLOR => {
                match arg.rsplit_once(' ') {
                    Some((name, color)) if !name.trim().is_empty() => {
                        self.set_collection_color(name, color, tx);
                    }
                    _ => Self::notify(tx, MSG_CCOLOR_USAGE.to_string(), true),
                }
                true
            }
            CMD_TAGRENAME | CMD_TAGMERGE => {
                let mut tokens = arg.split_whitespace();
                match (tokens.next(), tokens.next(), tokens.next()) {
                    (Some(old), Some(new), None) => self.rename_tag(old, new, tx),
                    _ => Self::notify(tx, TAG_RENAME_USAGE.to_string(), true),
                }
                true
            }
            CMD_TAGDEL => {
                if arg.is_empty() {
                    Self::notify(tx, TAG_DELETE_USAGE.to_string(), true);
                } else {
                    self.delete_tag(arg, tx);
                }
                true
            }
            CMD_COPY_CHECKLIST => {
                if let Some(id) = self.selected_item_id() {
                    self.copy_subtasks_to_clipboard(id, tx);
                } else {
                    Self::notify(tx, MSG_NO_TARGET.to_string(), true);
                }
                true
            }
            _ => false,
        }
    }
}

impl Drop for TodoModule {
    fn drop(&mut self) {
        let _ = self.flush_persist();
    }
}
