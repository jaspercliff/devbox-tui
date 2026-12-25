use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph},
};

use super::super::click_kind::*;
use super::super::{SidebarEntry, TodoColumn, TodoFocus, TodoItem, TodoModule, TodoStatus};
use super::helpers::*;
use super::modals::render_modal;
use crate::click::{self, Click};
use crate::theme;

pub fn render_todo(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    module.last_area = area;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(area);

    let sidebar_w = sidebar_width(area.width);
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(sidebar_w), Constraint::Min(0)])
        .split(chunks[0]);

    render_sidebar(module, frame, body[0]);
    if module.is_board() {
        render_board(module, frame, body[1]);
    } else {
        render_list(module, frame, body[1]);
    }
    render_footer(module, frame, chunks[1]);
    render_modal(module, frame, area);
}

pub(crate) fn sidebar_width(total: u16) -> u16 {
    let max = 26.min(total.saturating_sub(20));
    24.min(max).max(16).min(total)
}

fn render_sidebar(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    let entries = module.sidebar_entries();
    let selected = module.sidebar_selected.min(entries.len().saturating_sub(1));
    let focused = module.focus == TodoFocus::Sidebar;
    let inner = area.width.saturating_sub(2) as usize;
    let has_sep = entries.len() > 2;

    let mut rows: Vec<ListItem> = Vec::new();
    for (idx, entry) in entries.iter().enumerate() {
        if has_sep && matches!(entry, SidebarEntry::Archive) {
            rows.push(ListItem::new(Line::from(Span::styled(
                "─".repeat(inner),
                Style::default().fg(theme::border_inactive()),
            ))));
        }
        let is_current = idx == selected;
        let marker = if is_current {
            Span::styled(
                "▌",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled(" ", Style::default())
        };

        let (icon, label, count, color) = match entry {
            SidebarEntry::All => ("≡", "All".to_string(), module.all_count(), theme::blue()),
            SidebarEntry::Collection(name) => (
                "●",
                name.clone(),
                module.collection_count(name),
                theme::magenta(),
            ),
            SidebarEntry::Archive => (
                "⇩",
                "归档".to_string(),
                module.archived_count(),
                theme::cyan(),
            ),
        };
        let name_width = inner.saturating_sub(1 + 4);
        let mut label_style = Style::default().fg(color);
        if is_current {
            label_style = label_style.add_modifier(Modifier::BOLD);
        }
        let mut spans = vec![marker, Span::styled(format!("{icon} "), label_style)];
        spans.push(Span::styled(
            truncate_width(&label, name_width.saturating_sub(2)),
            label_style,
        ));
        let used = 1 + display_width(&format!("{icon} ")) + name_width.saturating_sub(2);
        if used < name_width {
            spans.push(Span::styled(" ".repeat(name_width - used), label_style));
        }
        spans.push(Span::styled(
            format!("{count:>4}"),
            Style::default().fg(theme::fg_muted()),
        ));
        rows.push(ListItem::new(Line::from(spans)));
    }

    // Clicking the sidebar chrome focuses it; rows below get precise hit regions.
    click::add(
        area,
        Click::Module(SIDEBAR, selected.min(u16::MAX as usize) as u16, 0),
    );
    let inner_top = area.y.saturating_add(1);
    for (idx, entry) in entries.iter().enumerate() {
        let row_offset = if has_sep && matches!(entry, SidebarEntry::Archive) {
            idx + 1
        } else {
            idx
        };
        let y = inner_top.saturating_add(row_offset as u16);
        if y >= area.y.saturating_add(area.height) {
            break;
        }
        click::add(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            Click::Module(SIDEBAR, idx.min(u16::MAX as usize) as u16, 0),
        );
    }

    let highlight = selected_row_style(focused);

    let title = Line::from(vec![
        Span::styled(
            " ◆ ",
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "集合 ",
            Style::default()
                .fg(if focused {
                    theme::blue()
                } else {
                    theme::fg_muted()
                })
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let block = theme::rounded_block()
        .title(title)
        .border_style(theme::border_style(focused));
    let list = List::new(rows).block(block).highlight_style(highlight);

    let sel_row = if has_sep && matches!(entries.get(selected), Some(SidebarEntry::Archive)) {
        selected + 1
    } else {
        selected
    };
    module.sidebar_state.select(Some(sel_row));
    frame.render_stateful_widget(list, area, &mut module.sidebar_state);
}

pub(super) fn item_line(item: &TodoItem, selected: bool, show_collection: bool) -> Line<'static> {
    let marker = if selected {
        Span::styled(
            "▌",
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(" ", Style::default())
    };
    let status_style = Style::default()
        .fg(status_color(item.status))
        .add_modifier(Modifier::BOLD);
    let title_style = if item.status == TodoStatus::Done {
        Style::default()
            .fg(theme::fg_muted())
            .add_modifier(Modifier::CROSSED_OUT)
    } else if item.status == TodoStatus::InProgress {
        Style::default()
            .fg(theme::fg())
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::fg())
    };
    let mut spans = vec![
        marker,
        Span::styled(format!("{} ", item.status.icon()), status_style),
    ];
    spans.push(Span::styled(item.title.clone(), title_style));
    if show_collection && let Some(name) = &item.collection {
        spans.push(Span::styled(
            format!("  @{name}"),
            Style::default().fg(theme::magenta()),
        ));
    }
    if !item.tags.is_empty() {
        spans.push(Span::styled("  ", Style::default()));
        spans.extend(tag_spans(&item.tags, 4));
    }
    spans.extend(reminder_badge(item, false));
    Line::from(spans)
}

fn panel_title(module: &TodoModule) -> (Color, Vec<Span<'static>>) {
    let entry = module.current_entry();
    let count = module.visible_items().len();
    let (color, mut spans) = match &entry {
        SidebarEntry::All => (
            theme::blue(),
            vec![
                Span::styled(
                    " ≡ ",
                    Style::default()
                        .fg(theme::blue())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "All ",
                    Style::default()
                        .fg(theme::blue())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("· {count} "),
                    Style::default().fg(theme::fg_muted()),
                ),
            ],
        ),
        SidebarEntry::Collection(name) => (
            theme::magenta(),
            vec![
                Span::styled(
                    " ● ",
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{name} "),
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("· {count} "),
                    Style::default().fg(theme::fg_muted()),
                ),
            ],
        ),
        SidebarEntry::Archive => (
            theme::cyan(),
            vec![
                Span::styled(
                    " ⇩ ",
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "归档 ",
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("· {count} "),
                    Style::default().fg(theme::fg_muted()),
                ),
            ],
        ),
    };
    if !module.filter.is_empty() {
        let label = format!(" ⌕ /{} ", truncate_chars(&module.filter, 16));
        spans.push(Span::styled(
            label,
            Style::default()
                .fg(theme::bg())
                .bg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ));
    }
    (color, spans)
}

fn board_item_line(item: &TodoItem, selected: bool, col_width: usize) -> Vec<Line<'static>> {
    let prefix = if selected {
        Span::styled(
            "▌",
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(" ", Style::default())
    };
    let status = Span::styled(
        format!("{} ", item.status.icon()),
        Style::default()
            .fg(status_color(item.status))
            .add_modifier(Modifier::BOLD),
    );
    let prefix_w = 1 + display_width(&format!("{} ", item.status.icon()));
    let title_style = if item.status == TodoStatus::Done {
        Style::default()
            .fg(theme::fg_muted())
            .add_modifier(Modifier::CROSSED_OUT)
    } else if item.status == TodoStatus::InProgress {
        Style::default()
            .fg(theme::fg())
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::fg())
    };
    let mut head = vec![prefix, status];
    head.push(Span::styled(
        truncate_width(&item.title, col_width.saturating_sub(prefix_w)),
        title_style,
    ));
    let mut lines = vec![Line::from(head)];
    let mut meta_spans: Vec<Span<'static>> = reminder_badge(item, true);
    if !item.tags.is_empty() {
        meta_spans.push(Span::styled("  ", Style::default()));
        meta_spans.extend(tag_spans(&item.tags, 3));
    }
    if !meta_spans.is_empty() {
        lines.push(Line::from(meta_spans));
    }
    lines
}

fn render_board(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    click::add(
        area,
        Click::Module(BOARD_COL, module.board_column.index() as u16, 0),
    );
    let focused = module.focus == TodoFocus::List;
    let (title_color, title_spans) = panel_title(module);
    let block = theme::rounded_block()
        .title(Line::from(title_spans))
        .border_style(Style::default().fg(if focused {
            theme::border_active()
        } else {
            title_color
        }));
    let inner = block.inner(area);
    frame.render_widget(block, area);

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

    let sep_lines: Vec<Line<'static>> = (0..inner.height)
        .map(|_| {
            Line::from(Span::styled(
                "│",
                Style::default().fg(theme::border_inactive()),
            ))
        })
        .collect();
    frame.render_widget(Paragraph::new(sep_lines.clone()), cols[1]);
    frame.render_widget(Paragraph::new(sep_lines), cols[3]);

    for (col, rect) in TodoColumn::ALL.into_iter().zip([cols[0], cols[2], cols[4]]) {
        let active = col == module.board_column;
        let status = col.status();
        let items = module.column_items(col);
        let col_width = rect.width as usize;
        let mut header = format!(
            " {} {} {} {} ",
            if active { "▸" } else { " " },
            status.icon(),
            status.label(),
            items.len()
        );
        header = pad_right(&truncate_width(&header, col_width), col_width);
        let header_style = Style::default()
            .fg(status_color(status))
            .add_modifier(Modifier::BOLD);
        let header_line = if active {
            Line::from(Span::styled(header, header_style.bg(theme::bg_highlight())))
        } else {
            Line::from(Span::styled(header, header_style))
        };

        let rule = Line::from(Span::styled(
            "─".repeat(col_width),
            Style::default().fg(theme::border_inactive()),
        ));

        let mut rows: Vec<ListItem<'static>> = if items.is_empty() {
            vec![ListItem::new(Line::from(Span::styled(
                "  (空)",
                Style::default().fg(theme::border_inactive()),
            )))]
        } else {
            let dim = module
                .drag
                .and_then(|d| (d.target_col != d.from_col).then_some(d.item_id));
            items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let mut lines =
                        board_item_line(item, active && i == module.board_selected, col_width);
                    if dim == Some(item.id) {
                        // Dim the dragged item's text while it hovers over another column.
                        lines = dim_lines(lines);
                    }
                    ListItem::new(lines)
                })
                .collect()
        };
        // Insertion indicator at the hovered column's target row.
        if let Some(drag) = module.drag
            && drag.target_col == col
            && (drag.target_col != drag.from_col || drag.target_row != drag.from_row)
        {
            let marker = ListItem::new(Line::from(Span::styled(
                pad_right(" ▸ ─── 放到这里 ───", col_width),
                Style::default()
                    .fg(theme::orange())
                    .add_modifier(Modifier::BOLD),
            )));
            let idx = drag.target_row.min(rows.len());
            rows.insert(idx, marker);
        }

        let content = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(0),
            ])
            .split(rect);
        frame.render_widget(Paragraph::new(header_line), content[0]);
        frame.render_widget(Paragraph::new(rule), content[1]);

        let col_idx = col.index() as u16;
        click::add(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: 2,
            },
            Click::Module(BOARD_COL, col_idx, 0),
        );
        let marker_index = module
            .drag
            .filter(|d| {
                d.target_col == col && (d.target_col != d.from_col || d.target_row != d.from_row)
            })
            .map(|d| d.target_row.min(rows.len().saturating_sub(1)));
        let mut item_y = content[2].y;
        let mut item_idx = 0usize;
        for (row_idx, row) in rows.iter().enumerate() {
            let remaining = content[2]
                .height
                .saturating_sub(item_y.saturating_sub(content[2].y));
            let height = row.height().min(u16::MAX as usize).min(remaining as usize) as u16;
            if height == 0 {
                break;
            }
            if !items.is_empty() && Some(row_idx) != marker_index {
                click::add(
                    Rect {
                        x: rect.x,
                        y: item_y,
                        width: rect.width,
                        height,
                    },
                    Click::Module(BOARD_ITEM, col_idx, item_idx.min(u16::MAX as usize) as u16),
                );
                item_idx += 1;
            }
            item_y = item_y.saturating_add(height);
        }
        let row_items = rows;

        let mut state = ratatui::widgets::ListState::default();
        if active && !items.is_empty() {
            state.select(Some(module.board_selected.min(items.len() - 1)));
        }
        let list = List::new(row_items).highlight_style(selected_row_style(focused));
        frame.render_stateful_widget(list, content[2], &mut state);
    }
}

/// Dim every span of a board item while it is being dragged across columns.
fn dim_lines(lines: Vec<Line<'static>>) -> Vec<Line<'static>> {
    let dim = Style::default().fg(theme::fg_muted());
    lines
        .into_iter()
        .map(|line| {
            let spans: Vec<Span<'static>> = line
                .spans
                .into_iter()
                .map(|s| Span::styled(s.content.into_owned(), s.style.patch(dim)))
                .collect();
            Line::from(spans)
        })
        .collect()
}

fn render_list(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    let entry = module.current_entry();
    let focused = module.focus == TodoFocus::List;
    let items = module.visible_items();
    let count = items.len();
    let sel = if count == 0 {
        0
    } else {
        module.list_selected.min(count - 1)
    };
    let (title_color, title_spans) = panel_title(module);

    let is_archive = matches!(entry, SidebarEntry::Archive);
    let show_collection = matches!(entry, SidebarEntry::All);

    let list_items: Vec<ListItem> = if items.is_empty() && !module.filter.is_empty() {
        vec![ListItem::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                format!(" ✦ 没有匹配「{}」的待办", module.filter),
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::ITALIC),
            )),
            Line::from(Span::styled(
                "   按 / 修改关键词，Esc 清除过滤",
                Style::default().fg(theme::border_inactive()),
            )),
        ])]
    } else if items.is_empty() {
        let (line1, line2) = match &entry {
            SidebarEntry::All => (" ✦ 还没有待办".to_string(), "   按 n 新建一条".to_string()),
            SidebarEntry::Collection(name) => (
                " ✦ 这个集合还是空的".to_string(),
                format!("   按 n 在「{name}」中新建待办"),
            ),
            SidebarEntry::Archive => (
                " ✦ 归档是空的".to_string(),
                "   完成超过 7 天的待办会自动归档到这里".to_string(),
            ),
        };
        vec![ListItem::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                line1,
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::ITALIC),
            )),
            Line::from(Span::styled(
                line2,
                Style::default().fg(theme::border_inactive()),
            )),
        ])]
    } else if is_archive {
        items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let selected = i == sel;
                let marker = if selected {
                    Span::styled(
                        " ▌ ",
                        Style::default()
                            .fg(theme::cyan())
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    Span::styled("   ", Style::default())
                };
                let mut head_spans = vec![marker];
                head_spans.push(Span::styled(
                    item.title.clone(),
                    Style::default().fg(theme::fg()),
                ));
                if let Some(name) = &item.collection {
                    head_spans.push(Span::styled(
                        format!("  @{name}"),
                        Style::default().fg(theme::magenta()),
                    ));
                }
                let meta = Line::from(vec![
                    Span::styled("     ", Style::default()),
                    Span::styled(
                        "✓ ",
                        Style::default()
                            .fg(theme::green())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("完成 ", Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        item.completed_at.clone().unwrap_or_else(|| "-".to_string()),
                        Style::default().fg(theme::green()),
                    ),
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        "⇩ ",
                        Style::default()
                            .fg(theme::cyan())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("归档 ", Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        item.archived_at.clone().unwrap_or_else(|| "-".to_string()),
                        Style::default().fg(theme::cyan()),
                    ),
                ]);
                ListItem::new(vec![Line::from(head_spans), meta])
            })
            .collect()
    } else {
        items
            .iter()
            .enumerate()
            .map(|(i, item)| ListItem::new(item_line(item, i == sel, show_collection)))
            .collect()
    };

    // Register row hit regions using each item's rendered line count.
    click::add(
        area,
        Click::Module(LIST_ITEM, sel.min(u16::MAX as usize) as u16, 0),
    );
    let inner = theme::rounded_block().inner(area);
    let mut y = inner.y;
    for (idx, item) in list_items.iter().enumerate() {
        let height = item
            .height()
            .min(u16::MAX as usize)
            .min(inner.height.saturating_sub(y.saturating_sub(inner.y)) as usize)
            as u16;
        if height == 0 {
            break;
        }
        click::add(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height,
            },
            Click::Module(LIST_ITEM, idx.min(u16::MAX as usize) as u16, 0),
        );
        y = y.saturating_add(height);
    }

    let block = theme::rounded_block()
        .title(Line::from(title_spans))
        .border_style(Style::default().fg(if focused {
            theme::border_active()
        } else {
            title_color
        }));
    let list = List::new(list_items)
        .block(block)
        .highlight_style(selected_row_style(focused));

    if count == 0 {
        module.list_state.select(None);
    } else {
        module.list_state.select(Some(sel));
    }
    frame.render_stateful_widget(list, area, &mut module.list_state);
}

fn render_footer(module: &TodoModule, frame: &mut Frame, area: Rect) {
    let (hint, color) = match module.filter.is_empty() {
        false => (
            format!(
                "  过滤 /{}：仅显示匹配待办，/ 修改 · Esc 清除",
                module.filter
            ),
            theme::yellow(),
        ),
        true => (default_footer_hint(module), theme::fg_muted()),
    };
    let line = truncate_width(&hint, area.width as usize);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(line, Style::default().fg(color)))),
        area,
    );
}

fn default_footer_hint(module: &TodoModule) -> String {
    if module.space_pending {
        " Space 已按下：按 h/l 把选中待办移到左/右列，Space/Esc 取消".to_string()
    } else if module.focus == TodoFocus::Sidebar {
        " j/k 选集合 · Enter/l 列表 · / 过滤 · s 跳转 · n 新建 · e 重命名 · d 删除".to_string()
    } else if matches!(module.current_entry(), SidebarEntry::Archive) {
        " j/k 选择 · Enter/u 恢复 · d 删除 · C 清空 · v 返回 · / 过滤 · Tab 集合".to_string()
    } else {
        " h/l 切列 · Space+h/l 移动 · / 过滤 · s 跳转 · n 新建 · e 编辑 · r 提醒".to_string()
    }
}
