use super::super::ui::sidebar_width;
use super::super::*;
use crate::theme;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Constraint, Direction, Layout};

impl TodoModule {
    /// Move `id` to `target_col` and insert it at `target_row` among the visible
    /// items of that column (excluding itself), persisting the resulting order.
    pub(crate) fn reorder_item(
        &mut self,
        id: u64,
        target_col: TodoColumn,
        target_row: usize,
    ) -> bool {
        let others: Vec<u64> = self
            .column_items(target_col)
            .iter()
            .map(|i| i.id)
            .filter(|&other| other != id)
            .collect();
        let row = target_row.min(others.len());
        let anchor = if row < others.len() {
            Some((others[row], false))
        } else if row > 0 {
            Some((others[row - 1], true))
        } else {
            None
        };
        let Some(pos) = self.store.items.iter().position(|i| i.id == id) else {
            return false;
        };
        let mut item = self.store.items.remove(pos);
        let new_status = target_col.status();
        if item.status != new_status {
            item.status = new_status;
            if new_status == TodoStatus::Done {
                if item.completed_at.is_none() {
                    item.completed_at = Some(now_stamp());
                }
            } else {
                item.completed_at = None;
            }
        }
        let insert_at = match anchor {
            Some((anchor_id, after)) => self
                .store
                .items
                .iter()
                .position(|i| i.id == anchor_id)
                .map(|p| if after { p + 1 } else { p })
                .unwrap_or(self.store.items.len()),
            None => self.store.items.len(),
        }
        .min(self.store.items.len());
        self.store.items.insert(insert_at, item);
        self.follow_board_item(id);
        self.persist();
        true
    }

    /// Move the selected todo up (`dir = -1`) or down (`dir = 1`) inside its column.
    pub(crate) fn move_selected_vertical(
        &mut self,
        dir: isize,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, "当前列没有待办".to_string(), true);
            return;
        };
        let col = self.board_column;
        let len = self.column_items(col).len();
        let cur = self.board_selected;
        let target = (cur as isize + dir).clamp(0, len.saturating_sub(1) as isize) as usize;
        if target == cur || !self.reorder_item(id, col, target) {
            return;
        }
        self.follow_board_item(id);
        if let Some(title) = self.item_title(id) {
            Self::notify(
                tx,
                format!(
                    "已排序 '{title}' → {} 第 {} 位",
                    col.status().label(),
                    target + 1
                ),
                false,
            );
        }
    }

    /// Map absolute terminal coordinates to a board column and insertion row.
    pub(crate) fn board_hit(&self, abs_x: u16, abs_y: u16) -> Option<(TodoColumn, usize)> {
        if self.last_area.width == 0 || self.last_area.height == 0 {
            return None;
        }
        let x = abs_x.saturating_sub(self.last_area.x);
        let y = abs_y.saturating_sub(self.last_area.y);
        if x >= self.last_area.width || y >= self.last_area.height {
            return None;
        }
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(1)])
            .split(self.last_area);
        let sidebar_w = sidebar_width(self.last_area.width);
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(sidebar_w), Constraint::Min(0)])
            .split(chunks[0])[1];
        let inner = theme::rounded_block().inner(body);
        if x < inner.x || y < inner.y || x >= inner.x + inner.width || y >= inner.y + inner.height {
            return None;
        }
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(1),
                Constraint::Min(0),
                Constraint::Length(1),
                Constraint::Min(0),
            ])
            .split(inner);
        for (idx, rect) in [cols[0], cols[2], cols[4]].iter().enumerate() {
            if x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height {
                let col = TodoColumn::ALL[idx];
                let content = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(1),
                        Constraint::Length(1),
                        Constraint::Min(0),
                    ])
                    .split(*rect);
                let list = content[2];
                if y < list.y {
                    return Some((col, 0));
                }
                let row = (y - list.y) as usize;
                let len = self.column_items(col).len();
                return Some((col, row.min(len)));
            }
        }
        None
    }

    /// Handle mouse drag-and-drop reordering on the board.
    pub(crate) fn handle_board_mouse(
        &mut self,
        mouse: MouseEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.modal != TodoModal::None || !self.is_board() || self.focus != TodoFocus::List {
            return;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some((col, row)) = self.board_hit(mouse.column, mouse.row) {
                    let item_id = self.column_items(col).get(row).map(|item| item.id);
                    if let Some(item_id) = item_id {
                        self.board_column = col;
                        self.board_selected = row;
                        self.drag = Some(TodoDrag {
                            item_id,
                            from_col: col,
                            from_row: row,
                            target_col: col,
                            target_row: row,
                        });
                    }
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let hit = self.board_hit(mouse.column, mouse.row);
                if let Some(drag) = &mut self.drag
                    && let Some((col, row)) = hit
                {
                    drag.target_col = col;
                    drag.target_row = row;
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                if let Some(drag) = self.drag.take()
                    && (drag.from_col != drag.target_col || drag.from_row != drag.target_row)
                    && self.reorder_item(drag.item_id, drag.target_col, drag.target_row)
                    && let Some(title) = self.item_title(drag.item_id)
                {
                    Self::notify(
                        tx,
                        format!(
                            "已拖拽排序 '{title}' → {} 第 {} 位",
                            drag.target_col.status().label(),
                            drag.target_row + 1
                        ),
                        false,
                    );
                }
            }
            _ => {}
        }
    }

    /// Render the current scope as a Markdown checklist and write it to `path`.
    pub(crate) fn export_markdown(&self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        let expanded = if let Some(rest) = path.strip_prefix("~/")
            && let Some(home) = std::env::var_os("HOME")
        {
            PathBuf::from(home).join(rest)
        } else {
            PathBuf::from(path)
        };
        let items = self.visible_items();
        let scope = match self.current_entry() {
            SidebarEntry::All => "All".to_string(),
            SidebarEntry::Collection(name) => name,
            SidebarEntry::Archive => "归档".to_string(),
        };
        let mut out = format!("# Todo · {scope}\n\n> 导出时间：{}\n", now_stamp());
        if !self.filter.is_empty() || self.tag_filter.is_some() {
            let filter_desc = format!(
                "{}{}",
                self.filter,
                self.tag_filter
                    .as_deref()
                    .map(|t| format!(" #{t}"))
                    .unwrap_or_default()
            );
            out.push_str(&format!("> 过滤：{filter_desc}\n"));
        }
        out.push('\n');
        let groups: Vec<(String, Vec<&TodoItem>)> = if self.is_board() {
            TodoStatus::ALL
                .into_iter()
                .map(|s| {
                    (
                        format!("{} {}", s.icon(), s.label()),
                        items.iter().copied().filter(|i| i.status == s).collect(),
                    )
                })
                .collect()
        } else {
            vec![("归档".to_string(), items.clone())]
        };
        for (heading, group) in groups {
            out.push_str(&format!("## {heading}\n\n"));
            if group.is_empty() {
                out.push_str("_（无）_\n\n");
                continue;
            }
            for item in group {
                let check = if item.status == TodoStatus::Done {
                    'x'
                } else {
                    ' '
                };
                out.push_str(&format!("- [{check}] {}", item.title));
                for tag in &item.tags {
                    out.push_str(&format!(" `#{tag}`"));
                }
                let mut meta = Vec::new();
                if let Some(c) = &item.collection {
                    meta.push(format!("集合: {c}"));
                }
                if let Some(at) = &item.remind_at {
                    let repeat = item
                        .remind_repeat
                        .map(|r| format!(" {}", r.badge()))
                        .unwrap_or_default();
                    meta.push(format!("⏰ {at}{repeat}"));
                }
                if !meta.is_empty() {
                    out.push_str(&format!(" — {}", meta.join(" · ")));
                }
                out.push('\n');
            }
            out.push('\n');
        }
        match fs::write(&expanded, out) {
            Ok(()) => Self::notify(
                tx,
                format!("已导出 {} 项待办到 {}", items.len(), expanded.display()),
                false,
            ),
            Err(e) => Self::notify(tx, format!("导出失败: {e}"), true),
        }
    }
}
