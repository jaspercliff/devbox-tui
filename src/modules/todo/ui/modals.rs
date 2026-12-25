use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph, Wrap},
};

use super::super::{REMINDER_PRESETS, ReminderRepeat, TodoModal, TodoModule};
use super::super::click_kind::*;
use super::helpers::*;
use crate::click::{self, Click};
use crate::theme;

/// Make a modal's confirm/cancel buttons clickable: clicking anywhere in the
/// dialog cancels, clicking the highlighted confirm button confirms.
fn register_confirm(modal_area: Rect, button_line: &Line<'_>, button_y: u16, marker: &str) {
    click::add(modal_area, Click::Module(CONFIRM, 0, 0));
    let inner = theme::rounded_block().inner(modal_area);
    let mut x = inner.x;
    for span in &button_line.spans {
        let width = span.content.chars().count() as u16;
        if span.content.contains(marker) {
            click::add(
                Rect {
                    x,
                    y: button_y,
                    width,
                    height: 1,
                },
                Click::Module(CONFIRM, 1, 0),
            );
            break;
        }
        x = x.saturating_add(width);
    }
}

pub(super) fn render_modal(module: &TodoModule, frame: &mut Frame, area: Rect) {
    match &module.modal {
        TodoModal::None => {}
        TodoModal::New { buffer } => {
            render_input_modal(frame, area, " ✎ 新建待办 ", buffer, "输入待办标题...")
        }
        TodoModal::Edit { buffer, .. } => {
            render_input_modal(frame, area, " ✎ 编辑待办 ", buffer, "输入新的标题...")
        }
        TodoModal::NewCollection { buffer } => {
            render_input_modal(frame, area, " ✎ 新建集合 ", buffer, "输入集合名称...")
        }
        TodoModal::RenameCollection { buffer, .. } => {
            render_input_modal(frame, area, " ✎ 重命名集合 ", buffer, "输入新的集合名称...")
        }
        TodoModal::ReminderPicker { id, selected } => {
            render_reminder_picker(module, frame, area, *id, *selected);
        }
        TodoModal::ReminderInput { buffer, .. } => render_input_modal(
            frame,
            area,
            " ⏰ 自定义提醒时间 ",
            buffer,
            "YYYY-MM-DD HH:MM 或 HH:MM",
        ),
        TodoModal::Tags { buffer, .. } => render_input_modal(
            frame,
            area,
            " 🏷 编辑标签 ",
            buffer,
            "空格分隔，如 rust 紧急 release",
        ),
        TodoModal::ExportMarkdown { buffer } => render_input_modal(
            frame,
            area,
            " ⇩ 导出 Markdown ",
            buffer,
            "输入输出路径，如 todos.md 或 ~/todo.md",
        ),
        TodoModal::TagPicker { selected } => {
            render_tag_picker(module, frame, area, *selected);
        }
        TodoModal::Filter { buffer, .. } => {
            render_input_modal(frame, area, " ⌕ 搜索过滤 ", buffer, "输入关键词过滤标题...")
        }
        TodoModal::ConfirmDelete {
            title,
            from_archive,
            ..
        } => {
            render_delete_confirm(frame, area, title, *from_archive);
        }
        TodoModal::ConfirmDeleteCollection { name } => {
            let count = module.collection_count(name);
            let modal_area = centered(area, 62, 9);

            frame.render_widget(Clear, modal_area);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme::red()))
                .style(Style::default().bg(theme::bg_float()))
                .title(Span::styled(
                    " ⚠ 删除集合 ",
                    Style::default()
                        .fg(theme::red())
                        .add_modifier(Modifier::BOLD),
                ));
            let detail = if count > 0 {
                format!("集合中的 {count} 项待办会移到 All，不会删除待办。")
            } else {
                "该集合是空的，删除不会影响任何待办。".to_string()
            };
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        format!("确定删除集合 '{name}'？"),
                        Style::default()
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(
                    format!("  {detail}"),
                    Style::default().fg(theme::fg_muted()),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        " y ",
                        Style::default()
                            .bg(theme::red())
                            .fg(theme::bg())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" 确认     ", Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        " n / Esc ",
                        Style::default()
                            .bg(theme::border_inactive())
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" 取消", Style::default().fg(theme::fg_muted())),
                ]),
            ];
            let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(4);
            register_confirm(modal_area, &lines[4], button_y, " y ");
            frame.render_widget(
                Paragraph::new(lines)
                    .block(block)
                    .wrap(Wrap { trim: false }),
                modal_area,
            );
        }
        TodoModal::ConfirmClearArchive => {
            let count = module.archived_count();
            let modal_area = centered(area, 60, 9);

            frame.render_widget(Clear, modal_area);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme::red()))
                .style(Style::default().bg(theme::bg_float()))
                .title(Span::styled(
                    " ⚠ 清空归档 ",
                    Style::default()
                        .fg(theme::red())
                        .add_modifier(Modifier::BOLD),
                ));
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        format!("确定永久删除归档中的 {count} 项待办？"),
                        Style::default()
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(
                    "  此操作不可恢复。",
                    Style::default().fg(theme::fg_muted()),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        " y ",
                        Style::default()
                            .bg(theme::red())
                            .fg(theme::bg())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" 确认     ", Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        " n / Esc ",
                        Style::default()
                            .bg(theme::border_inactive())
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" 取消", Style::default().fg(theme::fg_muted())),
                ]),
            ];
            let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(4);
            register_confirm(modal_area, &lines[4], button_y, " y ");
            frame.render_widget(
                Paragraph::new(lines)
                    .block(block)
                    .wrap(Wrap { trim: false }),
                modal_area,
            );
        }
    }
}

pub(super) fn render_tag_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
) {
    let mut tags = vec!["All".to_string()];
    tags.extend(module.available_tags());
    let height = (tags.len() as u16 + 4).min(area.height.saturating_sub(4));
    let modal_area = centered(area, 40, height.max(6));

    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::blue()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " 🏷 按标签过滤 ",
            Style::default()
                .fg(theme::blue())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);

    let line_height = 1u16;
    let visible = (inner.height.saturating_sub(1) / line_height).max(1) as usize;
    let start = selected
        .saturating_sub(visible - 1)
        .min(tags.len().saturating_sub(visible));
    let rows: Vec<ListItem> = tags
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, tag)| {
            let is_current = match tag.as_str() {
                "All" => module.tag_filter.is_none(),
                other => module.tag_filter.as_deref() == Some(other),
            };
            let label = if i == 0 {
                "  All（清除标签过滤）".to_string()
            } else if is_current {
                format!("  #{tag} ✓")
            } else {
                format!("  #{tag}")
            };
            let style = if i == selected {
                selected_row_style(true)
            } else if is_current {
                Style::default().fg(theme::green())
            } else {
                Style::default().fg(theme::fg())
            };
            ListItem::new(Line::from(Span::styled(label, style)))
        })
        .collect();
    let row_count = rows.len();
    let list = List::new(rows);
    frame.render_widget(list, inner);

    let hint = Line::from(Span::styled(
        " j/k 选择 · Enter 应用 · Esc 取消",
        Style::default().fg(theme::fg_muted()),
    ));
    if inner.height > 0 {
        let hint_area = Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };
        click::add(hint_area, Click::Module(CONFIRM, 0, 0));
        for n in 0..row_count {
            let y = inner.y.saturating_add(n as u16);
            if y >= hint_area.y {
                break;
            }
            click::add(
                Rect {
                    x: inner.x,
                    y,
                    width: inner.width,
                    height: 1,
                },
                Click::Module(MODAL_OPTION, (start + n).min(u16::MAX as usize) as u16, 0),
            );
        }
        frame.render_widget(Paragraph::new(hint), hint_area);
    }
}

pub(super) fn render_reminder_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    selected: usize,
) {
    let item = module.store.items.iter().find(|i| i.id == id);
    let title = item.map(|i| i.title.clone()).unwrap_or_default();
    let current = item.and_then(|i| i.remind_at.clone());
    let current_repeat = item.and_then(|i| i.remind_repeat);

    // Mirror the index layout used by the key handler:
    //   0..PRESETS  → presets
    //   PRESETS     → custom time
    //   +1          → repeat daily
    //   +2          → repeat weekly
    //   +3          → clear reminder (always shown, last)
    let mut options: Vec<String> = REMINDER_PRESETS.iter().map(|s| s.to_string()).collect();
    options.push("自定义时间…".to_string());
    let daily_label = match current_repeat {
        Some(ReminderRepeat::Daily) => "重复：每天 ✓",
        _ => "重复：每天",
    };
    let weekly_label = match current_repeat {
        Some(ReminderRepeat::Weekly) => "重复：每周 ✓",
        _ => "重复：每周",
    };
    options.push(daily_label.to_string());
    options.push(weekly_label.to_string());
    options.push("清除提醒".to_string());
    let sel = selected.min(options.len().saturating_sub(1));

    let modal_area = centered(area, 64, (options.len() + 8) as u16);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::yellow()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⏰ 设置提醒 ",
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ));

    let cur_spans = {
        let mut spans = vec![Span::styled(
            "    当前: ",
            Style::default().fg(theme::fg_muted()),
        )];
        match &current {
            Some(at) => {
                spans.push(Span::styled(
                    at.clone(),
                    Style::default().fg(theme::yellow()),
                ));
                if let Some(r) = current_repeat {
                    spans.push(Span::styled(
                        format!("  {}", r.badge()),
                        Style::default()
                            .fg(theme::orange())
                            .add_modifier(Modifier::BOLD),
                    ));
                }
            }
            None => spans.push(Span::styled(
                "未设置",
                Style::default().fg(theme::fg_muted()),
            )),
        }
        spans
    };
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  › ", Style::default().fg(theme::yellow())),
            Span::styled(
                truncate_chars(&title, 48),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(cur_spans),
        Line::from(""),
    ];

    for (idx, option) in options.iter().enumerate() {
        let is_sel = idx == sel;
        let marker = if is_sel {
            Span::styled(
                "  ▸ ",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("    ", Style::default())
        };
        let color = if idx == options.len() - 1 {
            theme::red()
        } else if idx == options.len() - 2 || idx == options.len() - 3 {
            theme::orange()
        } else {
            theme::fg()
        };
        let mut style = Style::default().fg(color);
        if is_sel {
            style = style.bg(theme::bg_highlight()).add_modifier(Modifier::BOLD);
        }
        lines.push(Line::from(vec![
            marker,
            Span::styled(option.clone(), style),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  j/k 选择 · Enter 确认 · Esc 取消",
        Style::default().fg(theme::fg_muted()),
    )));

    let inner = theme::rounded_block().inner(modal_area);
    click::add(
        Rect {
            x: inner.x,
            y: inner.y.saturating_add(lines.len() as u16 - 1),
            width: inner.width,
            height: 1,
        },
        Click::Module(CONFIRM, 0, 0),
    );
    for idx in 0..options.len() {
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(4 + idx as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(MODAL_OPTION, idx.min(u16::MAX as usize) as u16, 0),
        );
    }

    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        modal_area,
    );
}

pub(super) fn render_delete_confirm(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    from_archive: bool,
) {
    let modal_area = centered(area, 60, 9);

    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⚠ 删除待办 ",
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));

    // Truncate long titles so the dialog stays one line wide.
    let shown = truncate_chars(title, 46);
    let question = if from_archive {
        "确定从归档中永久删除该待办？"
    } else {
        "确定永久删除该待办？"
    };

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                question,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  › ", Style::default().fg(theme::red())),
            Span::styled(
                shown,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            "  此操作不可恢复。",
            Style::default().fg(theme::fg_muted()),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                " y ",
                Style::default()
                    .bg(theme::red())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 确认删除     ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                " n / Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 取消", Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(5);
    register_confirm(modal_area, &lines[5], button_y, " y ");
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        modal_area,
    );
}

pub(super) fn render_input_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    buffer: &str,
    placeholder: &str,
) {
    let modal_area = centered(area, 66, 7);

    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::blue()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title.to_string(),
            Style::default()
                .fg(theme::blue())
                .add_modifier(Modifier::BOLD),
        ));

    let input = if buffer.is_empty() {
        Span::styled(
            placeholder.to_string(),
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(buffer.to_string(), Style::default().fg(theme::fg()))
    };
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  › ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            input,
            Span::styled(
                "▏",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  Enter ",
                Style::default()
                    .bg(theme::blue())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 保存     ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 取消", Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(3);
    register_confirm(modal_area, &lines[3], button_y, " Enter ");
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(4));
    let h = height.min(area.height.saturating_sub(2));
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}
