use std::path::PathBuf;

use chrono::{Datelike, NaiveDate};

use super::super::click_kind::*;
use super::super::constants::*;
use super::super::ui::{board_item_line, sidebar_width};
use super::super::*;
use crate::click::Click;
use crate::modules::utils::tools::copy_to_clipboard;
use crate::theme;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Constraint, Direction, Layout};

fn parse_checkbox(line: &str) -> Option<(bool, &str)> {
    let s = line.trim_start();
    if let Some(rest) = s.strip_prefix(IMPORT_CHECKBOX_DONE_PREFIX) {
        Some((true, rest))
    } else if let Some(rest) = s.strip_prefix(IMPORT_CHECKBOX_DONE_UPPER_PREFIX) {
        Some((true, rest))
    } else if let Some(rest) = s.strip_prefix(IMPORT_CHECKBOX_OPEN) {
        Some((false, rest))
    } else {
        None
    }
}

/// Strip backtick-wrapped `` `#tag` `` markers while restoring escaped
/// backticks in the title itself.
fn parse_title_and_tags(raw: &str) -> (String, Vec<String>) {
    let mut tags = Vec::new();
    let mut plain = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find(IMPORT_BACKTICK_CHAR) {
        let before = &rest[..start];
        let after = &rest[start + IMPORT_BACKTICK_CHAR.len_utf8()..];
        if let Some(end) = after.find(IMPORT_BACKTICK_CHAR) {
            let inner = &after[..end];
            if let Some(tag) = inner
                .strip_prefix(FILTER_PREFIX_TAG)
                .filter(|tag| !tag.is_empty())
            {
                plain.push_str(
                    before
                        .strip_suffix(IMPORT_BACKTICK_ESCAPE_CHAR)
                        .unwrap_or(before),
                );
                tags.push(tag.to_string());
            } else {
                plain.push_str(before);
                plain.push(IMPORT_BACKTICK_CHAR);
                plain.push_str(inner);
                plain.push(IMPORT_BACKTICK_CHAR);
            }
            rest = &after[end + IMPORT_BACKTICK_CHAR.len_utf8()..];
        } else {
            plain.push_str(before);
            plain.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    plain.push_str(rest);
    let cleaned = plain.replace(IMPORT_BACKTICK_ESCAPE, &IMPORT_BACKTICK_CHAR.to_string());
    let (title, inline_tags) = TodoModule::split_title_and_tags(&cleaned);
    tags.extend(inline_tags);
    (title, tags)
}

fn apply_meta_fields(entry: &mut ParsedChecklistItem, meta: &str) {
    for field in meta.split(IMPORT_META_FIELD_SEPARATOR) {
        let field = field.trim();
        if let Some(value) = field.strip_prefix(IMPORT_META_COLLECTION_PREFIX) {
            let value = value.trim();
            if !value.is_empty() {
                entry.collection = Some(value.to_string());
            }
        } else if let Some(value) = field.strip_prefix(IMPORT_META_REMINDER_ICON) {
            let (stamp, repeat) = match value.find(IMPORT_META_REPEAT_PREFIX) {
                Some(pos) => (value[..pos].trim(), Some(&value[pos..])),
                None => (value.trim(), None),
            };
            if parse_stamp(stamp).is_some() {
                entry.remind_at = Some(stamp.to_string());
            }
            entry.remind_repeat = repeat
                .and_then(|r| r.strip_prefix(IMPORT_META_REPEAT_PREFIX))
                .and_then(ReminderRepeat::parse_label);
        } else if let Some(value) = field.strip_prefix(IMPORT_META_PRIORITY_PREFIX) {
            if let Some(Some(priority)) = Priority::parse_input(value) {
                entry.priority = Some(priority);
            }
        } else if let Some(value) = field.strip_prefix(IMPORT_META_DUE_PREFIX) {
            if parse_due_input(value).is_ok() {
                entry.due_at = Some(value.trim().to_string());
            }
        } else if let Some(value) = field.strip_prefix(IMPORT_META_TASK_REPEAT_PREFIX) {
            entry.task_repeat = ReminderRepeat::parse_label(value);
        } else if let Some(value) = field.strip_prefix(IMPORT_META_REPEAT_UNTIL_PREFIX) {
            if let Ok(date) = parse_due_input(value) {
                entry.repeat_until = Some(format_due(date));
            }
        } else if let Some(value) = field.strip_prefix(IMPORT_META_REPEAT_TIMES_PREFIX) {
            if let Ok(times) = value.trim().parse::<u32>() {
                entry.repeat_times = Some(times);
            }
        } else if let Some(value) = field.strip_prefix(IMPORT_META_BRANCH_PREFIX) {
            let value = value.trim();
            if !value.is_empty() {
                entry.branch = Some(value.to_string());
            }
        } else if let Some(value) = field.strip_prefix(IMPORT_META_NOTES_PREFIX) {
            let value = value.trim();
            if !value.is_empty() {
                entry.notes = Some(value.to_string());
            }
        }
        // `子任务: done/total` from older exports has no detail to restore.
    }
}

/// Parse exported Markdown checklist lines and their nested subtask lines.
pub(crate) fn parse_markdown_checklist(text: &str) -> Vec<ParsedChecklistItem> {
    let mut out: Vec<ParsedChecklistItem> = Vec::new();
    for line in text.lines() {
        let trimmed_end = line.trim_end();
        if let Some(rest) = trimmed_end.strip_prefix(IMPORT_SUBTASK_INDENT)
            && let Some((done, body)) = parse_checkbox(rest)
            && let Some(last) = out.last_mut()
        {
            let title = parse_title_and_tags(body).0;
            if !title.is_empty() {
                last.subtasks.push(Subtask { title, done });
            }
            continue;
        }
        let Some((done, rest)) = parse_checkbox(trimmed_end) else {
            continue;
        };
        let rest = rest.trim();
        if rest.is_empty() {
            continue;
        }
        let (title_part, meta_part) = match rest.split_once(IMPORT_META_SEPARATOR) {
            Some((head, tail)) => (head, Some(tail)),
            None => (rest, None),
        };
        let (title, tags) = parse_title_and_tags(title_part);
        if title.is_empty() {
            continue;
        }
        let mut entry = ParsedChecklistItem::new(title, tags, done);
        if let Some(meta) = meta_part {
            apply_meta_fields(&mut entry, meta);
        }
        out.push(entry);
    }
    out
}

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(path)
}

impl TodoModule {
    /// Move `id` to `target_col` and insert it at `target_row` among the visible
    /// items of that column (excluding itself), persisting the resulting order.
    pub(crate) fn reorder_item(
        &mut self,
        id: u64,
        target_col: TodoColumn,
        target_row: usize,
    ) -> bool {
        if self.board_sort.is_read_only() {
            return false;
        }
        let Some(pos) = self.store.items.iter().position(|i| i.id == id) else {
            return false;
        };
        let previous_status = self.store.items[pos].status;
        let new_status = target_col.status();

        if previous_status == new_status {
            // Same column: only visible items in this column are permuted among
            // their existing slots; items hidden by the active filter (and other
            // columns) stay at their positions so filtered drag is predictable.
            let visible_ids: Vec<u64> =
                self.column_items(target_col).iter().map(|i| i.id).collect();
            if !visible_ids.contains(&id) {
                return false;
            }
            let mut others: Vec<u64> = visible_ids
                .iter()
                .copied()
                .filter(|&other| other != id)
                .collect();
            let row = target_row.min(others.len());
            others.insert(row, id);

            self.record_undo();
            // Snapshot the visible items, then assign them to the existing
            // visible slots in the requested order.
            let by_id: std::collections::HashMap<u64, TodoItem> = self
                .store
                .items
                .iter()
                .filter(|i| others.contains(&i.id))
                .cloned()
                .map(|i| (i.id, i))
                .collect();
            let slots: Vec<usize> = self
                .store
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| others.contains(&i.id))
                .map(|(idx, _)| idx)
                .collect();
            for (slot, wanted_id) in slots.into_iter().zip(others.iter()) {
                if let Some(item) = by_id.get(wanted_id) {
                    self.store.items[slot] = item.clone();
                }
            }
            self.follow_board_item(id);
            self.persist();
            return true;
        }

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
        self.record_undo();
        let mut item = self.store.items.remove(pos);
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
        if previous_status != TodoStatus::Done && new_status == TodoStatus::Done {
            self.spawn_next_occurrence(id);
        }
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
        if self.board_sort.is_read_only() {
            Self::notify(tx, MSG_SORT_READ_ONLY.to_string(), true);
            return;
        }
        let Some(id) = self.selected_item_id() else {
            Self::notify(tx, MSG_NO_ITEMS_IN_COLUMN.to_string(), true);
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
                    "{MSG_SORTED_ITEM_PREFIX}{title}{MSG_SORTED_ITEM_MID}{}{MSG_SORTED_ITEM_SUFFIX}{}{MSG_SORTED_ITEM_END}",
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
        // Lay the board out from a local origin so every rect below shares the
        // relative cursor coordinates. `last_area` sits below the global
        // bufferline (y > 0), so mixing relative cursor coords with absolute
        // layout rects would offset every hit by the top chrome height.
        let area = Rect::new(0, 0, self.last_area.width, self.last_area.height);
        let x = abs_x.checked_sub(self.last_area.x)?;
        let y = abs_y.checked_sub(self.last_area.y)?;
        if x >= area.width || y >= area.height {
            return None;
        }
        let sidebar_w = sidebar_width(area.width);
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(sidebar_w), Constraint::Min(0)])
            .split(area)[1];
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
                // Header rows only switch the active column (via click) and
                // must not start a drag on the first todo.
                if y < list.y {
                    return None;
                }
                // Board items may span several rendered lines (meta badges and
                // inline subtasks), and the list may be scrolled; map the cursor
                // to the rendered row block that actually contains it.
                let rel_y = y.saturating_sub(list.y) as usize;
                let items = self.column_items(col);
                let len = items.len();
                if len == 0 {
                    return Some((col, 0));
                }
                let col_width = rect.width as usize;
                let offset = if self.board_scroll_col == col {
                    self.board_scroll_offset
                } else {
                    0
                };
                let marker_pos = self
                    .drag
                    .filter(|d| {
                        d.target_col == col
                            && (d.target_col != d.from_col || d.target_row != d.from_row)
                    })
                    .map(|d| d.target_row.min(len));
                let mut rows: Vec<(Option<usize>, usize)> = Vec::with_capacity(len + 1);
                for (item_row, item) in items.iter().enumerate() {
                    if marker_pos == Some(item_row) {
                        rows.push((None, 1));
                    }
                    let mut lines = board_item_line(
                        item,
                        false,
                        false,
                        col_width,
                        self.current_branch.as_deref(),
                        None,
                    );
                    if self.collapsed_todos.contains(&item.id) {
                        lines.truncate(lines.len().saturating_sub(item.subtasks.len()));
                    }
                    let height = lines.len().max(1);
                    rows.push((Some(item_row), height));
                }
                if marker_pos == Some(len) {
                    rows.push((None, 1));
                }
                let mut cursor = 0usize;
                for (row_idx, (item_row, height)) in rows.into_iter().enumerate() {
                    if row_idx < offset {
                        continue;
                    }
                    if rel_y < cursor + height {
                        return Some((col, item_row.unwrap_or(marker_pos.unwrap_or(len))));
                    }
                    cursor += height;
                }
                return Some((col, len));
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
                let sub_click = crate::click::hit(mouse.column, mouse.row);
                if let Some((col, _)) = self.board_hit(mouse.column, mouse.row)
                    && let Some(Click::Module(
                        BOARD_SUBTASK | BOARD_SUBTASK_TOGGLE,
                        col_idx,
                        packed,
                    )) = sub_click
                    && col_idx as usize == col.index()
                {
                    let (item_row, sub_idx) = unpack_board_subtask(packed);
                    if let Some(item_id) = self.column_items(col).get(item_row).map(|i| i.id) {
                        self.board_column = col;
                        self.board_selected = item_row;
                        self.selected_subtask = Some(sub_idx);
                        if matches!(sub_click, Some(Click::Module(BOARD_SUBTASK_TOGGLE, ..))) {
                            self.toggle_subtask(item_id, sub_idx, tx);
                        } else {
                            self.subtask_drag = Some(TodoSubtaskDrag {
                                item_id,
                                from_row: sub_idx,
                                target_row: sub_idx,
                            });
                        }
                    }
                    return;
                }
                if let Some((col, row)) = self.board_hit(mouse.column, mouse.row) {
                    let item_id = self.column_items(col).get(row).map(|item| item.id);
                    if let Some(item_id) = item_id {
                        self.board_column = col;
                        self.board_selected = row;
                        if !self.board_sort.is_read_only() {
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
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(drag) = &mut self.subtask_drag
                    && let Some(Click::Module(BOARD_SUBTASK | BOARD_SUBTASK_TOGGLE, _, packed)) =
                        crate::click::hit(mouse.column, mouse.row)
                {
                    let (_, sub_idx) = unpack_board_subtask(packed);
                    drag.target_row = sub_idx;
                    return;
                }
                let hit = self.board_hit(mouse.column, mouse.row);
                if let Some(drag) = &mut self.drag
                    && let Some((col, row)) = hit
                {
                    drag.target_col = col;
                    drag.target_row = row;
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                if let Some(drag) = self.subtask_drag.take() {
                    if drag.from_row != drag.target_row {
                        self.reorder_subtask(drag.item_id, drag.from_row, drag.target_row, tx);
                    }
                    return;
                }
                if let Some(drag) = self.drag.take()
                    && (drag.from_col != drag.target_col || drag.from_row != drag.target_row)
                    && self.reorder_item(drag.item_id, drag.target_col, drag.target_row)
                    && let Some(title) = self.item_title(drag.item_id)
                {
                    Self::notify(
                        tx,
                        format!(
                            "{MSG_DRAGGED_ITEM_PREFIX}{title}{MSG_SORTED_ITEM_MID}{}{MSG_SORTED_ITEM_SUFFIX}{}{MSG_SORTED_ITEM_END}",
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

    /// Render the current scope as a Markdown checklist.
    pub(crate) fn render_markdown(&self) -> String {
        let items = self.visible_items();
        let scope = self.current_entry().label();
        let mut out = format!(
            "{MD_HEADER_PREFIX}{scope}{MD_EXPORT_TIME_MID}{}{MD_NEWLINE}",
            now_stamp()
        );
        if !self.filter.is_empty() || self.tag_filter.is_some() {
            let filter_desc = format!(
                "{}{}",
                self.filter,
                self.tag_filter
                    .as_deref()
                    .map(|t| format!(" #{t}"))
                    .unwrap_or_default()
            );
            out.push_str(&format!("{MD_FILTER_PREFIX}{filter_desc}{MD_NEWLINE}"));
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
            vec![(SIDEBAR_ARCHIVE_LABEL.to_string(), items.clone())]
        };
        for (heading, group) in groups {
            out.push_str(&format!("{MD_GROUP_PREFIX}{heading}{MD_HEADER_SEP}"));
            if group.is_empty() {
                out.push_str(&format!("{MD_EMPTY_GROUP}{MD_HEADER_SEP}"));
                continue;
            }
            for item in group {
                let check = if item.status == TodoStatus::Done {
                    'x'
                } else {
                    ' '
                };
                let title = item
                    .title
                    .replace(IMPORT_BACKTICK_CHAR, IMPORT_BACKTICK_ESCAPE);
                out.push_str(&format!("- [{check}] {title}"));
                for tag in &item.tags {
                    out.push_str(&format!(
                        " {IMPORT_BACKTICK_CHAR}{FILTER_PREFIX_TAG}{tag}{IMPORT_BACKTICK_CHAR}"
                    ));
                }
                let mut meta = Vec::new();
                if let Some(c) = &item.collection {
                    meta.push(format!("{IMPORT_META_COLLECTION_PREFIX}{c}"));
                }
                if let Some(at) = &item.remind_at {
                    let repeat = item
                        .remind_repeat
                        .map(|r| format!(" {}{}", IMPORT_META_REPEAT_PREFIX, r.label()))
                        .unwrap_or_default();
                    meta.push(format!("{IMPORT_META_REMINDER_ICON}{at}{repeat}"));
                }
                if let Some(priority) = item.priority {
                    meta.push(format!("{IMPORT_META_PRIORITY_PREFIX}{}", priority.label()));
                }
                if let Some(due) = &item.due_at {
                    meta.push(format!("{IMPORT_META_DUE_PREFIX}{due}"));
                }
                if let Some(repeat) = item.task_repeat {
                    meta.push(format!(
                        "{IMPORT_META_TASK_REPEAT_PREFIX}{}",
                        repeat.label()
                    ));
                }
                if let Some(until) = &item.repeat_until {
                    meta.push(format!("{IMPORT_META_REPEAT_UNTIL_PREFIX}{until}"));
                }
                if let Some(times) = item.repeat_times {
                    meta.push(format!("{IMPORT_META_REPEAT_TIMES_PREFIX}{times}"));
                }
                if let Some(branch) = &item.branch {
                    meta.push(format!("{IMPORT_META_BRANCH_PREFIX}{branch}"));
                }
                if let Some(notes) = &item.notes {
                    meta.push(format!("{IMPORT_META_NOTES_PREFIX}{notes}"));
                }
                if !meta.is_empty() {
                    out.push_str(&format!(
                        "{IMPORT_META_SEPARATOR}{}",
                        meta.join(IMPORT_META_FIELD_SEPARATOR)
                    ));
                }
                out.push('\n');
                for subtask in &item.subtasks {
                    let check = if subtask.done { 'x' } else { ' ' };
                    let title = subtask
                        .title
                        .replace(IMPORT_BACKTICK_CHAR, IMPORT_BACKTICK_ESCAPE);
                    out.push_str(&format!("{IMPORT_SUBTASK_INDENT}- [{check}] {title}\n"));
                }
            }
            out.push('\n');
        }
        out
    }

    /// Render the current scope as a Markdown checklist and write it to `path`.
    pub(crate) fn export_markdown(&self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        let expanded = expand_tilde(path);
        let out = self.render_markdown();
        let count = self.visible_items().len();
        match fs::write(&expanded, out) {
            Ok(()) => Self::notify(
                tx,
                format!(
                    "{MSG_EXPORTED_PREFIX}{count}{MSG_EXPORTED_MID}{}",
                    expanded.display()
                ),
                false,
            ),
            Err(e) => Self::notify(tx, format!("{MSG_EXPORT_FAILED_PREFIX}{e}"), true),
        }
    }

    /// Copy the Markdown checklist for the current scope to the clipboard.
    pub(crate) fn copy_markdown_to_clipboard(&self, tx: &mpsc::UnboundedSender<Action>) {
        match copy_to_clipboard(&self.render_markdown()) {
            Ok(()) => Self::notify(tx, MSG_EXPORT_COPIED.to_string(), false),
            Err(err) => Self::notify(tx, format!("{MSG_EXPORT_COPY_FAILED_PREFIX}{err}"), true),
        }
    }

    fn is_duplicate_entry(&self, entry: &ParsedChecklistItem) -> bool {
        self.store.items.iter().any(|i| {
            i.title.trim() == entry.title.trim()
                && i.collection.as_deref() == entry.collection.as_deref()
        })
    }

    /// Parse a Markdown checklist and open a preview for confirmation.
    pub(crate) fn import_markdown(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let path = path.trim();
        if path.is_empty() {
            return;
        }
        let expanded = expand_tilde(path);
        let text = match fs::read_to_string(&expanded) {
            Ok(text) => text,
            Err(err) => {
                Self::notify(tx, format!("{MSG_IMPORT_FAILED_PREFIX}{err}"), true);
                return;
            }
        };
        let parsed = parse_markdown_checklist(&text);
        if parsed.is_empty() {
            Self::notify(tx, MSG_IMPORT_EMPTY.to_string(), true);
            return;
        }
        let duplicates = parsed.iter().filter(|e| self.is_duplicate_entry(e)).count();
        self.modal = TodoModal::ImportPreview {
            path: path.to_string(),
            entries: parsed,
            duplicates,
            selected: 0,
        };
    }

    /// Commit the previewed Markdown import, creating missing collections and
    /// skipping entries that already exist in the store.
    pub(crate) fn confirm_import(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let TodoModal::ImportPreview { entries, .. } =
            std::mem::replace(&mut self.modal, TodoModal::None)
        else {
            return;
        };
        let mut known: Vec<String> = self
            .store
            .collections
            .iter()
            .chain(self.store.repo_collections.iter())
            .chain(self.store.repo_sub_collections.values().flatten())
            .cloned()
            .collect();
        let fallback = self.default_new_collection();
        let stamp = now_stamp();
        let mut imported = 0usize;
        let mut skipped = 0usize;
        self.record_undo();
        for entry in entries {
            if self.is_duplicate_entry(&entry) {
                skipped += 1;
                continue;
            }
            let collection = match entry.collection {
                Some(name) if Self::is_reserved_collection_name(&name) => fallback.clone(),
                Some(name) => {
                    if !known.contains(&name) {
                        self.store.collections.push(name.clone());
                        known.push(name.clone());
                    }
                    Some(name)
                }
                None => fallback.clone(),
            };
            let id = self.store.next_id.max(1);
            self.store.next_id = id + 1;
            let remind_anchor_day = entry
                .remind_at
                .as_deref()
                .and_then(parse_stamp)
                .map(|dt| dt.day());
            let due_anchor_day = entry
                .due_at
                .as_deref()
                .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok())
                .map(|d| d.day());
            self.store.items.push(TodoItem {
                id,
                title: entry.title,
                status: if entry.done {
                    TodoStatus::Done
                } else {
                    TodoStatus::Todo
                },
                tags: entry.tags,
                created_at: stamp.clone(),
                completed_at: entry.done.then(|| stamp.clone()),
                archived_at: None,
                collection,
                remind_at: entry.remind_at,
                remind_fired: false,
                remind_repeat: entry.remind_repeat,
                priority: entry.priority,
                due_at: entry.due_at,
                notes: entry.notes,
                subtasks: entry.subtasks,
                branch: entry.branch,
                task_repeat: entry.task_repeat,
                repeat_until: entry.repeat_until,
                repeat_times: entry.repeat_times,
                remind_anchor_day,
                due_anchor_day,
            });
            imported += 1;
        }
        self.persist();
        let mut message = format!("{MSG_IMPORT_DONE_PREFIX}{imported}{MSG_IMPORT_DONE_SUFFIX}");
        if skipped > 0 {
            message.push_str(&format!(
                "{MSG_IMPORT_DUPLICATES_SUFFIX}{skipped}{MSG_IMPORT_DUPLICATES_END}"
            ));
        }
        Self::notify(tx, message, false);
    }
}
