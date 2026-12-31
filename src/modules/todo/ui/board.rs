use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph},
};

use super::super::click_kind::*;
use super::super::constants::*;
use super::super::{SidebarEntry, TodoColumn, TodoFocus, TodoItem, TodoModule, TodoStatus};
use super::helpers::*;
use super::modals::render_modal;
use crate::click::{self, Click};
use crate::theme;

pub fn render_todo(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    module.last_area = area;
    let sidebar_w = sidebar_width(area.width);
    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(sidebar_w), Constraint::Min(0)])
        .split(area);

    render_sidebar(module, frame, body[0]);
    if module.is_board() {
        render_board(module, frame, body[1]);
    } else {
        render_list(module, frame, body[1]);
    }
    render_modal(module, frame, area);
}

pub(crate) fn sidebar_width(total: u16) -> u16 {
    let max = 26.min(total.saturating_sub(20));
    24.min(max).max(16).min(total)
}

fn collection_theme_color(module: &TodoModule, name: &str, fallback: Color) -> Color {
    match module.collection_color_override(name) {
        Some(COLLECTION_COLOR_RED) => theme::red(),
        Some(COLLECTION_COLOR_GREEN) => theme::green(),
        Some(COLLECTION_COLOR_YELLOW) => theme::yellow(),
        Some(COLLECTION_COLOR_BLUE) => theme::blue(),
        Some(COLLECTION_COLOR_MAGENTA) => theme::magenta(),
        Some(COLLECTION_COLOR_CYAN) => theme::cyan(),
        Some(COLLECTION_COLOR_ORANGE) => theme::orange(),
        Some(COLLECTION_COLOR_GRAY) => theme::fg_muted(),
        _ => fallback,
    }
}

fn collection_theme_icon(module: &TodoModule, name: &str, fallback: &str) -> String {
    module
        .collection_icon_override(name)
        .unwrap_or(fallback)
        .to_string()
}

fn render_sidebar(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    let entries = module.sidebar_entries();
    let selected = module.sidebar_selected.min(entries.len().saturating_sub(1));
    let focused = module.focus == TodoFocus::Sidebar;
    let inner = area.width.saturating_sub(2) as usize;
    module.sidebar_hit_rows.clear();
    // Collection drag feedback: dim the dragged row and mark the hovered sibling.
    let drag = module.collection_drag.clone();
    let drag_from = drag
        .as_ref()
        .and_then(|d| entries.iter().position(|e| e == &d.entry));
    let drag_target = drag.as_ref().and_then(|d| {
        let from = entries.iter().position(|e| e == &d.entry)?;
        (d.target != from
            && entries
                .get(d.target)
                .is_some_and(|e| TodoModule::same_collection_group(&d.entry, e)))
        .then_some(d.target)
    });

    let separator = || {
        ListItem::new(Line::from(Span::styled(
            SIDEBAR_SEPARATOR_CHAR.to_string().repeat(inner),
            Style::default().fg(theme::border_inactive()),
        )))
    };
    let repo_header = || {
        ListItem::new(Line::from(Span::styled(
            SIDEBAR_REPO_GROUP_LABEL.to_string(),
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        )))
    };

    // `row_entries` maps each rendered row back to its sidebar entry index;
    // separators and group headers have no entry and are not clickable.
    let mut rows: Vec<ListItem> = Vec::new();
    let mut row_entries: Vec<Option<usize>> = Vec::new();
    let mut selected_row = 0usize;
    for (idx, entry) in entries.iter().enumerate() {
        if idx > 1 && matches!(entry, SidebarEntry::Archive) {
            rows.push(separator());
            row_entries.push(None);
        }
        let first_repo = matches!(entry, SidebarEntry::RepoCollection(_))
            && (idx == 0
                || !matches!(
                    entries.get(idx - 1),
                    Some(SidebarEntry::RepoCollection(_) | SidebarEntry::RepoSubCollection { .. })
                ));
        if first_repo {
            rows.push(separator());
            row_entries.push(None);
            rows.push(repo_header());
            row_entries.push(None);
        }
        let is_current = idx == selected;
        let marker = if drag_target == Some(idx) {
            Span::styled(
                SIDEBAR_DROP_MARKER,
                Style::default()
                    .fg(theme::orange())
                    .add_modifier(Modifier::BOLD),
            )
        } else if is_current {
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
            SidebarEntry::All => (
                "≡".to_string(),
                "All".to_string(),
                module.all_count(),
                theme::blue(),
            ),
            SidebarEntry::Collection(name) => (
                collection_theme_icon(module, name, DEFAULT_COLLECTION_ICON),
                name.clone(),
                module.collection_count(name),
                collection_theme_color(module, name, theme::magenta()),
            ),
            SidebarEntry::RepoCollection(name) => (
                collection_theme_icon(module, name, SIDEBAR_REPO_ICON),
                name.clone(),
                module.collection_count(name),
                collection_theme_color(module, name, theme::green()),
            ),
            SidebarEntry::RepoSubCollection { name, .. } => (
                collection_theme_icon(module, name, DEFAULT_COLLECTION_ICON),
                name.clone(),
                module.collection_count(name),
                collection_theme_color(module, name, theme::magenta()),
            ),
            SidebarEntry::Archive => (
                "⇩".to_string(),
                SIDEBAR_ARCHIVE_LABEL.to_string(),
                module.archived_count(),
                theme::cyan(),
            ),
        };
        let indent = if matches!(entry, SidebarEntry::RepoSubCollection { .. }) {
            SIDEBAR_SUB_INDENT
        } else {
            ""
        };
        let disclosure = match entry {
            SidebarEntry::RepoCollection(name) if module.repo_has_sub_collections(name) => {
                Some(if module.repo_is_collapsed(name) {
                    SIDEBAR_REPO_COLLAPSED_ICON
                } else {
                    SIDEBAR_REPO_EXPANDED_ICON
                })
            }
            _ => None,
        };
        let indent_width = display_width(indent);
        let disclosure_width = disclosure.map_or(0, display_width);
        let name_width = inner.saturating_sub(1 + 4);
        let mut label_style = Style::default().fg(color);
        if is_current {
            label_style = label_style.add_modifier(Modifier::BOLD);
        }
        if drag_from == Some(idx) {
            label_style = label_style.add_modifier(Modifier::DIM);
        }
        let icon_text = format!("{icon} ");
        let label_width = name_width.saturating_sub(indent_width + 2 + disclosure_width);
        let mut spans = vec![marker];
        if !indent.is_empty() {
            spans.push(Span::styled(indent.to_string(), label_style));
        }
        spans.push(Span::styled(icon_text.clone(), label_style));
        spans.push(Span::styled(
            truncate_width(&label, label_width),
            label_style,
        ));
        if let Some(arrow) = disclosure {
            spans.push(Span::styled(arrow.to_string(), label_style));
        }
        let used = 1 + indent_width + display_width(&icon_text) + label_width + disclosure_width;
        if used < name_width {
            spans.push(Span::styled(" ".repeat(name_width - used), label_style));
        }
        spans.push(Span::styled(
            format!("{count:>4}"),
            Style::default().fg(theme::fg_muted()),
        ));
        if is_current {
            selected_row = rows.len();
        }
        rows.push(ListItem::new(Line::from(spans)));
        row_entries.push(Some(idx));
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
            UI_SIDEBAR_TITLE,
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

    module.sidebar_state.select(Some(selected_row));
    frame.render_stateful_widget(list, area, &mut module.sidebar_state);

    // Clicking the sidebar chrome focuses it; rows below get precise hit regions.
    // Registered after rendering so the list scroll offset is up to date.
    click::add(
        area,
        Click::Module(SIDEBAR, selected.min(u16::MAX as usize) as u16, 0),
    );
    let inner_top = area.y.saturating_add(1);
    let inner_bottom = area.y.saturating_add(area.height).saturating_sub(1);
    let offset = module.sidebar_state.offset();
    module.sidebar_hit_rows.clear();
    for (row, entry_idx) in row_entries.iter().enumerate().skip(offset) {
        let Some(idx) = entry_idx else {
            continue;
        };
        let y = inner_top.saturating_add((row - offset) as u16);
        if y >= inner_bottom {
            break;
        }
        module.sidebar_hit_rows.push((y, *idx));
        click::add(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            Click::Module(SIDEBAR, (*idx).min(u16::MAX as usize) as u16, 0),
        );
    }
}

pub(super) fn item_line(
    item: &TodoItem,
    selected: bool,
    show_collection: bool,
    current_branch: Option<&str>,
) -> Line<'static> {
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
            format!("  @{}", name),
            Style::default().fg(theme::magenta()),
        ));
    }
    if !item.tags.is_empty() {
        spans.push(Span::styled("  ", Style::default()));
        spans.extend(tag_spans(&item.tags, 4));
    }
    spans.extend(item_meta_badges(item, current_branch, false));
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
        SidebarEntry::Collection(name) | SidebarEntry::RepoSubCollection { name, .. } => {
            let color = collection_theme_color(module, name, theme::magenta());
            let icon = collection_theme_icon(module, name, DEFAULT_COLLECTION_ICON);
            (
                color,
                vec![
                    Span::styled(
                        format!(" {icon} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("{name} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("· {count} "),
                        Style::default().fg(theme::fg_muted()),
                    ),
                ],
            )
        }
        SidebarEntry::RepoCollection(name) => {
            let color = collection_theme_color(module, name, theme::green());
            let icon = collection_theme_icon(module, name, SIDEBAR_REPO_ICON);
            (
                color,
                vec![
                    Span::styled(
                        format!(" {icon} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("{name} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("· {count} "),
                        Style::default().fg(theme::fg_muted()),
                    ),
                ],
            )
        }
        SidebarEntry::Archive => {
            let mut archive_spans = vec![
                Span::styled(
                    " ⇩ ",
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    UI_ARCHIVE_TITLE,
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("· {count} "),
                    Style::default().fg(theme::fg_muted()),
                ),
            ];
            if module.archive_time_filter != super::super::ArchiveTimeFilter::All {
                archive_spans.push(Span::styled(
                    format!("[{}] ", module.archive_time_filter.label()),
                    Style::default()
                        .fg(theme::yellow())
                        .add_modifier(Modifier::BOLD),
                ));
            }
            if let Some(col_filter) = &module.archive_collection_filter {
                let col_label = col_filter.as_deref().unwrap_or("未分类");
                archive_spans.push(Span::styled(
                    format!("[@{col_label}] "),
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ));
            }
            (theme::cyan(), archive_spans)
        }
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
    if module.board_sort.is_read_only() {
        spans.push(Span::styled(
            format!("{SORT_INDICATOR}{} ", module.board_sort.label()),
            Style::default()
                .fg(theme::orange())
                .add_modifier(Modifier::BOLD),
        ));
    }
    (color, spans)
}

pub(crate) fn board_item_line(
    item: &TodoItem,
    selected: bool,
    multi: bool,
    col_width: usize,
    current_branch: Option<&str>,
    selected_subtask: Option<usize>,
) -> Vec<Line<'static>> {
    let prefix = if multi {
        Span::styled(
            "●",
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        )
    } else if selected {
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
    let mut meta_spans: Vec<Span<'static>> = item_meta_badges(item, current_branch, true);
    if !item.tags.is_empty() {
        meta_spans.push(Span::styled("  ", Style::default()));
        meta_spans.extend(tag_spans(&item.tags, 3));
    }
    if !meta_spans.is_empty() {
        lines.push(Line::from(meta_spans));
    }
    lines.extend(subtask_lines(
        item,
        SUBTASK_LINE_INDENT_BOARD,
        SUBTASK_LINE_INDENT_BOARD_SELECTED,
        col_width,
        selected_subtask,
        Style::default()
            .bg(theme::selected_bg())
            .add_modifier(Modifier::BOLD),
    ));
    lines
}

fn render_board(module: &mut TodoModule, frame: &mut Frame, area: Rect) {
    click::add(
        area,
        Click::Module(BOARD_COL, module.board_column.index() as u16, 0),
    );
    let focused = module.focus == TodoFocus::List;
    let selected_subtask = module.selected_subtask_index();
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
                BOARD_EMPTY_PLACEHOLDER,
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
                    let row_selected = active && i == module.board_selected;
                    let focused_subtask = row_selected.then_some(selected_subtask).flatten();
                    let mut lines = board_item_line(
                        item,
                        row_selected && focused_subtask.is_none(),
                        module.is_multi_selected(item.id),
                        col_width,
                        module.current_branch.as_deref(),
                        focused_subtask,
                    );
                    if module.collapsed_todos.contains(&item.id) {
                        lines.truncate(lines.len().saturating_sub(item.subtasks.len()));
                    }
                    if dim == Some(item.id) {
                        // Dim the dragged item's text while it hovers over another column.
                        lines = dim_lines(lines);
                    }
                    ListItem::new(lines)
                })
                .collect()
        };
        // Insertion indicator at the hovered column's target row.
        let drag_marker = module.drag.filter(|drag| {
            drag.target_col == col
                && (drag.target_col != drag.from_col || drag.target_row != drag.from_row)
        });
        let marker_pos = drag_marker.map(|drag| drag.target_row.min(rows.len()));
        if let Some(idx) = marker_pos {
            let marker = ListItem::new(Line::from(Span::styled(
                pad_right(BOARD_DROP_MARKER, col_width),
                Style::default()
                    .fg(theme::orange())
                    .add_modifier(Modifier::BOLD),
            )));
            rows.insert(idx, marker);
        }

        // Rendered row heights and what each row belongs to: `Some((todo_row,
        // parent_line_count))` for a todo block, `None` for the drop marker or
        // the empty placeholder.
        let mut row_heights: Vec<usize> = Vec::with_capacity(rows.len());
        let mut row_owners: Vec<Option<(usize, usize)>> = Vec::with_capacity(rows.len());
        let mut next_item_row = 0usize;
        for (row_idx, row) in rows.iter().enumerate() {
            let height = row.height();
            row_heights.push(height);
            if items.is_empty() || marker_pos == Some(row_idx) {
                row_owners.push(None);
                continue;
            }
            let subtask_count = items
                .get(next_item_row)
                .map(|item| visible_subtask_count(module, item))
                .unwrap_or(0)
                .min(height.saturating_sub(1));
            row_owners.push(Some((next_item_row, height - subtask_count)));
            next_item_row += 1;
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

        let mut state = ratatui::widgets::ListState::default();
        if active && !items.is_empty() {
            // Keep the row selected so the list scrolls the todo into view, but
            // skip the whole-item highlight while one of its subtasks is focused.
            let selected_item = module.board_selected.min(items.len() - 1);
            let selected_row = match marker_pos {
                Some(pos) if pos <= selected_item => selected_item + 1,
                _ => selected_item,
            };
            state.select(Some(selected_row.min(rows.len().saturating_sub(1))));
        }
        let highlight = if active && selected_subtask.is_some() && !items.is_empty() {
            Style::default()
        } else {
            selected_row_style(focused)
        };
        let list = List::new(rows).highlight_style(highlight);
        frame.render_stateful_widget(list, content[2], &mut state);

        // `ListState::offset` is the first rendered row after scrolling; use it
        // so click hit areas and board drag hit-testing follow the viewport.
        let offset = state.offset();
        if active {
            module.board_scroll_col = col;
            module.board_scroll_offset = offset;
        }
        let list_bottom = content[2].y.saturating_add(content[2].height);
        let mut line_y = content[2].y;
        for (row_idx, height) in row_heights.iter().enumerate() {
            if row_idx < offset {
                continue;
            }
            if line_y >= list_bottom {
                break;
            }
            match row_owners[row_idx] {
                Some((item_row, parent_lines)) => {
                    let item_target =
                        Click::Module(BOARD_ITEM, col_idx, item_row.min(u16::MAX as usize) as u16);
                    for line_idx in 0..*height {
                        if line_y >= list_bottom {
                            break;
                        }
                        let click = match line_idx.checked_sub(parent_lines) {
                            Some(subtask_row) => pack_board_subtask(item_row, subtask_row)
                                .map(|packed| Click::Module(BOARD_SUBTASK, col_idx, packed))
                                .unwrap_or(item_target),
                            None => item_target,
                        };
                        click::add(
                            Rect {
                                x: rect.x,
                                y: line_y,
                                width: rect.width,
                                height: 1,
                            },
                            click,
                        );
                        // Clicking the status icon toggles the subtask directly.
                        if let Some(sub_idx) = line_idx.checked_sub(parent_lines)
                            && let Some(packed) = pack_board_subtask(item_row, sub_idx)
                        {
                            let indent = if active && selected_subtask == Some(sub_idx) {
                                SUBTASK_LINE_INDENT_BOARD_SELECTED
                            } else {
                                SUBTASK_LINE_INDENT_BOARD
                            };
                            click::add(
                                Rect {
                                    x: rect.x.saturating_add(display_width(indent) as u16),
                                    y: line_y,
                                    width: (display_width(TodoStatus::Done.icon()) + 1) as u16,
                                    height: 1,
                                },
                                Click::Module(BOARD_SUBTASK_TOGGLE, col_idx, packed),
                            );
                        }
                        line_y = line_y.saturating_add(1);
                    }
                }
                None => {
                    line_y = line_y
                        .saturating_add((*height).min(u16::MAX as usize) as u16)
                        .min(list_bottom);
                }
            }
        }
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
    let inner = theme::rounded_block().inner(area);
    let inner_width = inner.width as usize;

    let list_items: Vec<ListItem> = if items.is_empty() && module.has_active_filter() {
        let active_q = if !module.filter.is_empty() {
            module.filter.clone()
        } else if let Some(tag) = &module.tag_filter {
            format!("#{tag}")
        } else {
            "筛选条件".to_string()
        };
        vec![ListItem::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                format!("{UI_NO_FILTER_MATCH_PREFIX}{active_q}{UI_NO_FILTER_MATCH_SUFFIX}"),
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::ITALIC),
            )),
            Line::from(Span::styled(
                UI_FILTER_CLEAR_HINT,
                Style::default().fg(theme::border_inactive()),
            )),
        ])]
    } else if items.is_empty() {
        let (line1, line2) = match &entry {
            SidebarEntry::All => (
                UI_EMPTY_ALL_TITLE.to_string(),
                UI_EMPTY_ALL_HINT.to_string(),
            ),
            SidebarEntry::Collection(name) | SidebarEntry::RepoSubCollection { name, .. } => (
                UI_EMPTY_COLLECTION_TITLE.to_string(),
                format!("{UI_EMPTY_COLLECTION_HINT_PREFIX}{name}{UI_EMPTY_COLLECTION_HINT_SUFFIX}"),
            ),
            SidebarEntry::RepoCollection(name) => (
                REPO_COLLECTION_EMPTY_TITLE.to_string(),
                format!("{REPO_COLLECTION_EMPTY_HINT}{name}{REPO_COLLECTION_EMPTY_HINT_END}"),
            ),
            SidebarEntry::Archive => (
                UI_EMPTY_ARCHIVE_TITLE.to_string(),
                UI_EMPTY_ARCHIVE_HINT.to_string(),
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
                        format!("  @{}", name),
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
                    Span::styled(UI_COMPLETED_LABEL, Style::default().fg(theme::fg_muted())),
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
                    Span::styled(UI_ARCHIVE_TITLE, Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        item.archived_at.clone().unwrap_or_else(|| "-".to_string()),
                        Style::default().fg(theme::cyan()),
                    ),
                ]);
                let mut lines = vec![Line::from(head_spans), meta];
                let badges = item_meta_badges(item, module.current_branch.as_deref(), false);
                if !badges.is_empty() {
                    lines.push(Line::from(badges));
                }
                lines.extend(subtask_lines(
                    item,
                    SUBTASK_LINE_INDENT_ARCHIVE,
                    SUBTASK_LINE_INDENT_ARCHIVE_SELECTED,
                    inner_width,
                    None,
                    Style::default(),
                ));
                ListItem::new(lines)
            })
            .collect()
    } else {
        items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let mut lines = vec![item_line(
                    item,
                    i == sel,
                    show_collection,
                    module.current_branch.as_deref(),
                )];
                lines.extend(subtask_lines(
                    item,
                    SUBTASK_LINE_INDENT_LIST,
                    SUBTASK_LINE_INDENT_LIST_SELECTED,
                    inner_width,
                    None,
                    Style::default(),
                ));
                ListItem::new(lines)
            })
            .collect()
    };

    let row_heights: Vec<usize> = list_items.iter().map(|item| item.height()).collect();
    // Fallback hit region for clicks on rows without an entry (empty hints,
    // list chrome); precise per-row rectangles are registered after rendering.
    click::add(
        area,
        Click::Module(LIST_ITEM, sel.min(u16::MAX as usize) as u16, 0),
    );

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

    // Align row hit areas with the scrolled viewport.
    let offset = module.list_state.offset();
    if count > 0 {
        let bottom = inner.y.saturating_add(inner.height);
        let mut y = inner.y;
        for (idx, height) in row_heights.iter().enumerate() {
            if idx < offset {
                continue;
            }
            if y >= bottom {
                break;
            }
            let visible = (*height).min((bottom - y) as usize) as u16;
            if visible == 0 {
                break;
            }
            click::add(
                Rect {
                    x: area.x,
                    y,
                    width: area.width,
                    height: visible,
                },
                Click::Module(LIST_ITEM, idx.min(u16::MAX as usize) as u16, 0),
            );
            y = y.saturating_add(visible);
        }
    }
}

fn visible_subtask_count(module: &TodoModule, item: &TodoItem) -> usize {
    if module.collapsed_todos.contains(&item.id) {
        0
    } else {
        item.subtasks.len()
    }
}
