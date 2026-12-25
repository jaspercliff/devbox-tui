use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use ratatui::{Frame, layout::Rect, widgets::ListState};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::{action::Action, modules::Module, theme::VimMode};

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
    pub const MODAL_OPTION: u16 = 5; // a = option index (tag/reminder picker)
    pub const CONFIRM: u16 = 6; // a = 1 confirm, 0 cancel
    pub const INPUT: u16 = 7; // double-click submits input modal
}

impl Module for TodoModule {
    fn title(&self) -> &'static str {
        "Todo"
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.handle_modal_key(key, tx) {
            self.space_pending = false;
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('z') | KeyCode::Char('Z'))
        {
            self.undo_last(tx);
            return;
        }
        // `u` restores an archived item in archive view; elsewhere it undoes the last delete.
        if key.code == KeyCode::Char('u')
            && self.focus == TodoFocus::List
            && !self.in_archive_view()
        {
            self.undo_last(tx);
            return;
        }
        match self.focus {
            TodoFocus::Sidebar => self.handle_sidebar_key(key, tx),
            TodoFocus::List => self.handle_list_key(key, tx),
        }
    }

    fn handle_mouse(&mut self, mouse: MouseEvent, tx: &mpsc::UnboundedSender<Action>) {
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
        self.handle_click_event(kind, a, b, double, tx);
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        if !matches!(action, Action::Tick) {
            return;
        }
        let cfg = crate::config::get();
        if self.last_archive_check.elapsed() >= Duration::from_secs(cfg.auto_archive_check_secs) {
            self.last_archive_check = Instant::now();
            self.auto_archive_stale(Some(tx));
        }
        if self.last_reminder_check.elapsed() >= Duration::from_secs(cfg.reminder_check_secs) {
            self.last_reminder_check = Instant::now();
            self.check_reminders(Some(tx));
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
            &[
                ("j/k", "选集合"),
                ("Enter/l", "进入列表"),
                ("/", "搜索过滤"),
                ("T", "标签过滤"),
                ("E", "导出MD"),
                ("n", "新建集合"),
                ("e", "重命名"),
                ("d", "删除集合"),
                ("C-z", "撤销删除"),
            ]
        } else if self.in_archive_view() {
            &[
                ("Enter/u", "恢复"),
                ("d", "删除"),
                ("C", "清空归档"),
                ("v", "返回 All"),
                ("/", "搜索过滤"),
                ("T", "标签过滤"),
                ("E", "导出MD"),
                ("Tab/h", "集合"),
                ("C-z", "撤销删除"),
            ]
        } else {
            &[
                ("拖拽/Space+hjkl", "排序/移动"),
                ("/", "搜索过滤"),
                ("T", "标签过滤"),
                ("t", "编辑标签"),
                ("r/R", "提醒/重复"),
                ("E", "导出MD"),
                ("n", "新建"),
                ("e", "编辑"),
                ("a", "归档"),
                ("d", "删除"),
                ("u", "撤销删除"),
                ("v", "归档视图"),
                ("Tab", "集合"),
            ]
        }
    }

    fn is_capturing_input(&self) -> bool {
        self.modal != TodoModal::None
    }

    fn vim_mode(&self) -> VimMode {
        match self.modal {
            TodoModal::New { .. }
            | TodoModal::Edit { .. }
            | TodoModal::Tags { .. }
            | TodoModal::NewCollection { .. }
            | TodoModal::RenameCollection { .. }
            | TodoModal::ReminderInput { .. }
            | TodoModal::Filter { .. }
            | TodoModal::ExportMarkdown { .. } => VimMode::Insert,
            _ => VimMode::Normal,
        }
    }

    fn status_context(&self) -> String {
        let label = match self.current_entry() {
            SidebarEntry::All => "All".to_string(),
            SidebarEntry::Collection(name) => name,
            SidebarEntry::Archive => "归档".to_string(),
        };
        let mut filter = String::new();
        if !self.filter.is_empty() {
            filter.push_str(&format!(" · /{}", self.filter));
        }
        if let Some(tag) = &self.tag_filter {
            filter.push_str(&format!(" · #{tag}"));
        }
        format!(
            "{label} · 未开始 {} · 进行中 {} · 已完成 {} · 归档 {}{filter}",
            self.count_for(TodoStatus::Todo),
            self.count_for(TodoStatus::InProgress),
            self.count_for(TodoStatus::Done),
            self.archived_count()
        )
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        let mut parts = cmd.splitn(2, ' ');
        let head = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim();
        match head {
            "add" if !arg.is_empty() => {
                self.add_todo(arg.to_string(), tx);
                true
            }
            "archive" => {
                self.archive_all_done(tx);
                true
            }
            "export" | "exportmd" => {
                self.modal = TodoModal::ExportMarkdown {
                    buffer: if arg.is_empty() {
                        "todos.md".to_string()
                    } else {
                        arg.to_string()
                    },
                };
                true
            }
            "tags" if !arg.is_empty() => {
                if let Some(id) = self.selected_item_id() {
                    self.set_tags(id, arg, tx);
                }
                true
            }
            "tag" => {
                self.open_tag_picker();
                true
            }
            _ => false,
        }
    }
}
