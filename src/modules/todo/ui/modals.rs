use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph, Wrap},
};

use super::super::click_kind::*;
use super::super::constants::*;
use super::super::git_bridge;
use super::super::{
    ParsedChecklistItem, REMINDER_PRESETS, ReminderRepeat, TodoModal, TodoModule, TodoStatus,
    due_preset_date, format_due, today_date,
};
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
        TodoModal::New { buffer } => render_input_modal(
            frame,
            area,
            UI_NEW_TODO_TITLE,
            buffer,
            UI_NEW_TODO_PLACEHOLDER,
        ),
        TodoModal::Edit { buffer, .. } => render_input_modal(
            frame,
            area,
            UI_EDIT_TODO_TITLE,
            buffer,
            UI_EDIT_TODO_PLACEHOLDER,
        ),
        TodoModal::NewCollection { buffer, repo } => {
            let title = if repo.is_some() {
                UI_NEW_SUB_COLLECTION_TITLE
            } else {
                UI_NEW_COLLECTION_TITLE
            };
            render_input_modal(frame, area, title, buffer, UI_NEW_COLLECTION_PLACEHOLDER)
        }
        TodoModal::RenameCollection { buffer, .. } => render_input_modal(
            frame,
            area,
            UI_RENAME_COLLECTION_TITLE,
            buffer,
            UI_RENAME_COLLECTION_PLACEHOLDER,
        ),
        TodoModal::ReminderPicker { id, selected } => {
            render_reminder_picker(module, frame, area, *id, *selected);
        }
        TodoModal::ReminderInput { buffer, .. } => render_input_modal(
            frame,
            area,
            UI_CUSTOM_REMINDER_TITLE,
            buffer,
            UI_CUSTOM_REMINDER_PLACEHOLDER,
        ),
        TodoModal::Tags { ids, buffer } => {
            let (title, placeholder) = if ids.len() == 1 {
                (UI_EDIT_TAGS_TITLE, UI_EDIT_TAGS_PLACEHOLDER)
            } else {
                (UI_BATCH_TAGS_TITLE, UI_BATCH_TAGS_PLACEHOLDER)
            };
            render_input_modal(frame, area, title, buffer, placeholder);
        }
        TodoModal::ExportMarkdown { buffer } => render_input_modal_with_hint(
            frame,
            area,
            EXPORT_TITLE,
            buffer,
            EXPORT_PLACEHOLDER,
            EXPORT_COPY_HINT,
        ),
        TodoModal::ImportMarkdown { buffer } => {
            render_input_modal(frame, area, IMPORT_TITLE, buffer, IMPORT_PLACEHOLDER)
        }
        TodoModal::ImportPreview {
            path,
            entries,
            duplicates,
            selected,
        } => render_import_preview(frame, area, path, entries, *duplicates, *selected),
        TodoModal::ReminderList { selected } => {
            render_reminder_list(module, frame, area, *selected);
        }
        TodoModal::MovePicker { ids, selected } => {
            render_move_picker(module, frame, area, ids, *selected);
        }
        TodoModal::DuePicker { ids, selected } => {
            render_due_picker(module, frame, area, ids, *selected);
        }
        TodoModal::DueInput { buffer, .. } => {
            render_input_modal(frame, area, DUE_MODAL_TITLE, buffer, DUE_PLACEHOLDER)
        }
        TodoModal::Notes { buffer, .. } => {
            render_input_modal(frame, area, NOTES_TITLE, buffer, NOTES_PLACEHOLDER)
        }
        TodoModal::Subtasks { id, selected } => {
            render_subtasks_modal(module, frame, area, *id, *selected);
        }
        TodoModal::SubtaskInput {
            edit_index, buffer, ..
        } => {
            let title = if edit_index.is_some() {
                SUBTASK_EDIT_TITLE
            } else {
                SUBTASK_NEW_TITLE
            };
            render_input_modal_with_hint(
                frame,
                area,
                title,
                buffer,
                SUBTASK_PLACEHOLDER,
                SUBTASK_INPUT_HINT,
            );
        }
        TodoModal::Detail { id, scroll } => {
            render_detail_modal(module, frame, area, *id, *scroll);
        }
        TodoModal::SnoozePicker { id, selected } => {
            render_snooze_picker(module, frame, area, *id, *selected);
        }
        TodoModal::ConfirmDeleteBatch { ids } => {
            render_batch_delete_confirm(frame, area, ids.len());
        }
        TodoModal::TagPicker { selected } => {
            render_tag_picker(module, frame, area, *selected);
        }
        TodoModal::Filter { buffer, .. } => {
            render_input_modal(frame, area, UI_FILTER_TITLE, buffer, UI_FILTER_PLACEHOLDER)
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
                    UI_DELETE_COLLECTION_TITLE,
                    Style::default()
                        .fg(theme::red())
                        .add_modifier(Modifier::BOLD),
                ));
            let detail = if count > 0 {
                format!(
                    "{UI_DELETE_COLLECTION_MOVE_PREFIX}{count}{UI_DELETE_COLLECTION_MOVE_SUFFIX}"
                )
            } else {
                UI_DELETE_COLLECTION_EMPTY.to_string()
            };
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        format!(
                            "{UI_CONFIRM_DELETE_COLLECTION_PREFIX}{name}{UI_CONFIRM_DELETE_COLLECTION_SUFFIX}"
                        ),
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
                    Span::styled(UI_CONFIRM_BUTTON, Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        " n / Esc ",
                        Style::default()
                            .bg(theme::border_inactive())
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(UI_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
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
        TodoModal::BranchName {
            id,
            prefixes,
            prefix_index,
            buffer,
            candidates,
            selected,
            create_repo,
        } => render_branch_modal(
            module,
            frame,
            area,
            *id,
            prefixes,
            *prefix_index,
            buffer,
            candidates,
            *selected,
            *create_repo,
        ),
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
                    UI_CLEAR_ARCHIVE_TITLE,
                    Style::default()
                        .fg(theme::red())
                        .add_modifier(Modifier::BOLD),
                ));
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  ", Style::default()),
                    Span::styled(
                        format!(
                            "{UI_CONFIRM_CLEAR_ARCHIVE_PREFIX}{count}{UI_CONFIRM_CLEAR_ARCHIVE_SUFFIX}"
                        ),
                        Style::default()
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(
                    UI_CLEAR_ARCHIVE_HINT,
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
                    Span::styled(UI_CONFIRM_BUTTON, Style::default().fg(theme::fg_muted())),
                    Span::styled(
                        " n / Esc ",
                        Style::default()
                            .bg(theme::border_inactive())
                            .fg(theme::fg())
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(UI_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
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
    let mut tags = vec![SIDEBAR_ALL_KEY.to_string()];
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
            UI_TAG_FILTER_TITLE,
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
                SIDEBAR_ALL_KEY => module.tag_filter.is_none(),
                other => module.tag_filter.as_deref() == Some(other),
            };
            let label = if i == 0 {
                UI_TAG_ALL_OPTION.to_string()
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
        UI_HINT_SELECT_APPLY,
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
    options.push(REMINDER_PICKER_CUSTOM.to_string());
    let repeat_option = |rule: ReminderRepeat, label: &str| {
        if current_repeat == Some(rule) {
            format!("{label}{REMINDER_PICKER_CHECKED}")
        } else {
            label.to_string()
        }
    };
    options.push(repeat_option(ReminderRepeat::Daily, REMINDER_PICKER_DAILY));
    options.push(repeat_option(
        ReminderRepeat::Weekly,
        REMINDER_PICKER_WEEKLY,
    ));
    options.push(repeat_option(
        ReminderRepeat::Weekdays,
        REMINDER_PICKER_WEEKDAYS,
    ));
    options.push(repeat_option(
        ReminderRepeat::Monthly,
        REMINDER_PICKER_MONTHLY,
    ));
    options.push(REMINDER_PICKER_CLEAR.to_string());
    let sel = selected.min(options.len().saturating_sub(1));

    let modal_area = centered(area, 64, (options.len() + 8) as u16);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::yellow()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            UI_REMINDER_TITLE,
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ));

    let cur_spans = {
        let mut spans = vec![Span::styled(
            UI_CURRENT_PREFIX,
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
                UI_NOT_SET,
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
        } else if idx > REMINDER_PRESETS.len() {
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
        UI_HINT_SELECT_CONFIRM,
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
            UI_DELETE_TODO_TITLE,
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));

    // Truncate long titles so the dialog stays one line wide.
    let shown = truncate_chars(title, 46);
    let question = if from_archive {
        UI_CONFIRM_DELETE_ARCHIVED
    } else {
        UI_CONFIRM_DELETE_TODO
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
            UI_DELETE_UNDO_HINT,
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
            Span::styled(
                UI_CONFIRM_DELETE_BUTTON,
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                " n / Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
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
            Span::styled(UI_SAVE_BUTTON, Style::default().fg(theme::fg_muted())),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(3);
    register_confirm(modal_area, &lines[3], button_y, " Enter ");
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

/// Dialog shown for Chinese titles (or when `B` forces it): pick a prefix,
/// choose a suggested English name or type one, then confirm.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_branch_modal(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    prefixes: &[String],
    prefix_index: usize,
    buffer: &str,
    candidates: &[String],
    selected: Option<usize>,
    create_repo: bool,
) {
    let modal_area = centered(area, BRANCH_MODAL_WIDTH, BRANCH_MODAL_HEIGHT);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            BRANCH_MODAL_TITLE.to_string(),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    let muted = || Style::default().fg(theme::fg_muted());
    let label = |text: &str| Span::styled(text.to_string(), muted());

    let title = module.item_title(id).unwrap_or_default();
    let repo = module
        .repo_collection
        .as_deref()
        .unwrap_or(BRANCH_MODAL_NO_REPO)
        .to_string();
    let mut lines: Vec<Line> = vec![
        Line::from(""),
        Line::from(vec![
            label(BRANCH_MODAL_REPO_LABEL),
            Span::styled(repo, Style::default().fg(theme::magenta())),
        ]),
        Line::from(vec![
            label(BRANCH_MODAL_TODO_LABEL),
            Span::styled(
                truncate_chars(&title, BRANCH_MODAL_TITLE_TRUNCATE),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
    ];

    // Prefixes are rendered as a small moving window around the active one.
    let prefix_y_offset = lines.len() as u16;
    let start = prefix_index
        .saturating_sub(BRANCH_MODAL_PREFIX_WINDOW / 2)
        .min(prefixes.len().saturating_sub(BRANCH_MODAL_PREFIX_WINDOW));
    let mut prefix_spans = vec![label(BRANCH_MODAL_PREFIX_LABEL)];
    let mut prefix_clicks: Vec<(u16, u16, usize)> = Vec::new();
    let mut offset = display_width(BRANCH_MODAL_PREFIX_LABEL) as u16;
    for (idx, prefix) in prefixes
        .iter()
        .enumerate()
        .skip(start)
        .take(BRANCH_MODAL_PREFIX_WINDOW)
    {
        let active = idx == prefix_index;
        let text = if active {
            format!("{BRANCH_MODAL_ACTIVE_MARK}{prefix}{BRANCH_MODAL_ACTIVE_MARK_END}")
        } else {
            prefix.clone()
        };
        let width = display_width(&text) as u16;
        prefix_clicks.push((offset, width, idx));
        let style = if active {
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD)
        } else {
            muted()
        };
        prefix_spans.push(Span::styled(text, style));
        offset = offset.saturating_add(width);
        offset = offset.saturating_add(display_width(BRANCH_MODAL_PREFIX_SEPARATOR) as u16);
        prefix_spans.push(Span::styled(
            BRANCH_MODAL_PREFIX_SEPARATOR,
            Style::default(),
        ));
    }
    if start + BRANCH_MODAL_PREFIX_WINDOW < prefixes.len() {
        prefix_spans.push(Span::styled(BRANCH_MODAL_MORE_MARK, muted()));
    }
    lines.push(Line::from(prefix_spans));

    let input_width = (inner.width as usize).saturating_sub(
        display_width(BRANCH_MODAL_NAME_LABEL)
            + display_width(BRANCH_MODAL_PROMPT)
            + display_width(BRANCH_MODAL_CURSOR),
    );
    let name_input = if buffer.is_empty() {
        Span::styled(
            BRANCH_MODAL_PLACEHOLDER.to_string(),
            muted().add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(
            fit_tail(buffer, input_width),
            Style::default().fg(theme::fg()),
        )
    };
    lines.push(Line::from(vec![
        label(BRANCH_MODAL_NAME_LABEL),
        Span::styled(
            BRANCH_MODAL_PROMPT,
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
        name_input,
        Span::styled(
            BRANCH_MODAL_CURSOR,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
    ]));

    let prefix = prefixes
        .get(prefix_index)
        .map(String::as_str)
        .unwrap_or(DEFAULT_BRANCH_PREFIX);
    let preview = git_bridge::branch_name(prefix, buffer);
    let preview_color = if git_bridge::validate_branch_name(&preview).is_ok() {
        theme::green()
    } else {
        theme::red()
    };
    lines.push(Line::from(vec![
        label(BRANCH_MODAL_PREVIEW_LABEL),
        Span::styled(preview, Style::default().fg(preview_color)),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(label(BRANCH_MODAL_CANDIDATES_LABEL)));

    let candidate_y_offset = lines.len() as u16;
    if candidates.is_empty() {
        lines.push(Line::from(Span::styled(
            BRANCH_MODAL_NO_CANDIDATES,
            muted(),
        )));
    }
    for (idx, candidate) in candidates.iter().enumerate() {
        let is_selected = selected == Some(idx);
        let marker = if is_selected {
            BRANCH_MODAL_SELECTED_MARK
        } else {
            BRANCH_MODAL_UNSELECTED_MARK
        };
        let style = if is_selected {
            selected_row_style(true)
        } else {
            Style::default().fg(theme::fg())
        };
        lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(theme::cyan())),
            Span::styled(candidate.clone(), style),
        ]));
    }

    lines.push(Line::from(""));
    let hint = if module.ai_pending {
        BRANCH_MODAL_HINT_AI_PENDING
    } else if create_repo {
        BRANCH_MODAL_HINT_REPO
    } else {
        BRANCH_MODAL_HINT_NO_REPO
    };
    lines.push(Line::from(Span::styled(hint, muted())));
    lines.push(Line::from(vec![
        Span::styled(
            BRANCH_MODAL_CONFIRM,
            Style::default()
                .bg(theme::cyan())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(BRANCH_MODAL_CONFIRM_SUFFIX, muted()),
        Span::styled(
            BRANCH_MODAL_CANCEL,
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(BRANCH_MODAL_CANCEL_SUFFIX, muted()),
    ]));

    // Clickable regions: register the dialog-wide cancel first, then the more
    // specific chips/rows so later hits win (see `click::hit`).
    let button_y = inner.y.saturating_add(lines.len() as u16 - 1);
    register_confirm(
        modal_area,
        lines.last().unwrap(),
        button_y,
        BRANCH_MODAL_CONFIRM,
    );
    for (x, width, idx) in prefix_clicks {
        click::add(
            Rect {
                x: inner.x.saturating_add(x),
                y: inner.y.saturating_add(prefix_y_offset),
                width,
                height: 1,
            },
            Click::Module(BRANCH_PREFIX, idx.min(u16::MAX as usize) as u16, 0),
        );
    }
    for idx in 0..candidates.len() {
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(candidate_y_offset + idx as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(MODAL_OPTION, idx.min(u16::MAX as usize) as u16, 0),
        );
    }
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

fn muted() -> Style {
    Style::default().fg(theme::fg_muted())
}

/// Like `render_input_modal` but adds a hint line under the buttons.
pub(super) fn render_input_modal_with_hint(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    buffer: &str,
    placeholder: &str,
    hint: &str,
) {
    let modal_area = centered(area, 70, 9);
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
            muted().add_modifier(Modifier::ITALIC),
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
            Span::styled(UI_SAVE_BUTTON, muted()),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_CANCEL_LABEL, muted()),
        ]),
        Line::from(Span::styled(format!("  {hint}"), muted())),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(3);
    register_confirm(modal_area, &lines[3], button_y, " Enter ");
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

/// Shared single-column option picker for move / due / snooze / subtasks.
#[allow(clippy::too_many_arguments)]
fn render_picker_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    color: Color,
    header: Vec<Line<'static>>,
    options: &[String],
    selected: usize,
    hint: &str,
) {
    let full_height = (header.len() + options.len() + 6) as u16;
    let modal_area = centered(area, 70, full_height.max(8));
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title.to_string(),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    let mut lines: Vec<Line> = vec![Line::from("")];
    lines.extend(header);
    lines.push(Line::from(""));
    let options_start = lines.len();
    if options.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {SUBTASK_EMPTY}"),
            muted(),
        )));
    }
    for (idx, option) in options.iter().enumerate() {
        let is_sel = idx == selected;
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
        let mut style = Style::default().fg(theme::fg());
        if is_sel {
            style = style.bg(theme::bg_highlight()).add_modifier(Modifier::BOLD);
        }
        lines.push(Line::from(vec![
            marker,
            Span::styled(option.clone(), style),
        ]));
    }
    lines.push(Line::from(""));
    let hint_idx = lines.len();
    lines.push(Line::from(Span::styled(
        format!("  {}", hint.trim_start()),
        muted(),
    )));
    let hint_y = inner.y.saturating_add(hint_idx as u16);
    click::add(
        Rect {
            x: inner.x,
            y: hint_y,
            width: inner.width,
            height: 1,
        },
        Click::Module(CONFIRM, 0, 0),
    );
    for idx in 0..options.len() {
        let y = inner.y.saturating_add((options_start + idx) as u16);
        if y >= hint_y {
            break;
        }
        click::add(
            Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 1,
            },
            Click::Module(MODAL_OPTION, idx.min(u16::MAX as usize) as u16, 0),
        );
    }
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

fn target_summary(module: &TodoModule, ids: &[u64]) -> String {
    if ids.len() == 1 {
        module.item_title(ids[0]).unwrap_or_default()
    } else {
        format!(
            "{UI_SELECTED_COUNT_PREFIX}{}{UI_SELECTED_COUNT_SUFFIX}",
            ids.len()
        )
    }
}

fn render_move_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    ids: &[u64],
    selected: usize,
) {
    let header = vec![Line::from(vec![
        Span::styled(UI_TODO_LABEL, muted()),
        Span::styled(
            truncate_chars(&target_summary(module, ids), 48),
            Style::default()
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
    ])];
    let options: Vec<String> = module
        .move_targets()
        .into_iter()
        .map(|target| match target {
            None => MOVE_UNCATEGORIZED_LABEL.to_string(),
            Some(name) => name,
        })
        .collect();
    render_picker_modal(
        frame,
        area,
        MOVE_PICKER_TITLE,
        theme::magenta(),
        header,
        &options,
        selected,
        MOVE_HINT,
    );
}

fn render_due_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    ids: &[u64],
    selected: usize,
) {
    let header = vec![Line::from(vec![
        Span::styled(UI_TODO_LABEL, muted()),
        Span::styled(
            truncate_chars(&target_summary(module, ids), 48),
            Style::default()
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
    ])];
    let has_due = module
        .store
        .items
        .iter()
        .any(|i| ids.contains(&i.id) && i.due_at.is_some());
    let mut options: Vec<String> = Vec::new();
    for (idx, label) in DUE_PRESETS.iter().enumerate() {
        let date = due_preset_date(idx).map(format_due).unwrap_or_default();
        options.push(format!("{label}（{date}）"));
    }
    options.push(DUE_OPTION_CUSTOM.to_string());
    if has_due {
        options.push(DUE_OPTION_CLEAR.to_string());
    }
    debug_assert_eq!(options.len(), DUE_CLEAR_INDEX + usize::from(has_due));
    render_picker_modal(
        frame,
        area,
        DUE_PICKER_TITLE,
        theme::cyan(),
        header,
        &options,
        selected,
        UI_HINT_SELECT_CONFIRM_ONE,
    );
}

fn render_snooze_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    selected: usize,
) {
    let item = module.store.items.iter().find(|i| i.id == id);
    let title = item.map(|i| i.title.clone()).unwrap_or_default();
    let current = item
        .and_then(|i| i.remind_at.clone())
        .unwrap_or_else(|| DETAIL_EMPTY.to_string());
    let header = vec![
        Line::from(vec![
            Span::styled(UI_TODO_LABEL, muted()),
            Span::styled(
                truncate_chars(&title, 48),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled(UI_ORIGINAL_REMINDER_LABEL, muted()),
            Span::styled(current, Style::default().fg(theme::yellow())),
        ]),
    ];
    let options: Vec<String> = SNOOZE_PRESETS.iter().map(|s| s.to_string()).collect();
    render_picker_modal(
        frame,
        area,
        SNOOZE_TITLE,
        theme::yellow(),
        header,
        &options,
        selected,
        UI_HINT_SELECT_CONFIRM_ONE,
    );
}

fn render_subtasks_modal(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    selected: usize,
) {
    let item = module.store.items.iter().find(|i| i.id == id);
    let title = item.map(|i| i.title.clone()).unwrap_or_default();
    let subtasks = item.map(|i| i.subtasks.clone()).unwrap_or_default();
    let done = subtasks.iter().filter(|s| s.done).count();
    let mut header = vec![
        Line::from(vec![
            Span::styled(UI_TODO_LABEL, muted()),
            Span::styled(
                truncate_chars(&title, 48),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled(UI_PROGRESS_LABEL, muted()),
            Span::styled(
                format!("{done}/{}", subtasks.len()),
                Style::default().fg(theme::green()),
            ),
        ]),
    ];
    if subtasks.is_empty() {
        header.push(Line::from(Span::styled(
            format!("  {SUBTASK_EMPTY}"),
            muted(),
        )));
    }
    // Row 0 always represents the parent todo itself (`own`), followed by its
    // subtasks. It can be selected / toggled like the subtask rows.
    let status_label = item.map(|i| i.status.label()).unwrap_or_default();
    let mut options: Vec<String> = vec![format!(
        "{SUBTASK_OWN_LABEL} · {SUBTASK_OWN_DESCRIPTION}（{status_label}）"
    )];
    options.extend(subtasks.iter().map(|sub| {
        let mark = if sub.done {
            SUBTASK_DONE_BOX
        } else {
            SUBTASK_OPEN_BOX
        };
        format!("{mark} {}", sub.title)
    }));
    render_picker_modal(
        frame,
        area,
        SUBTASKS_TITLE,
        theme::green(),
        header,
        &options,
        selected,
        SUBTASK_HINT,
    );
}

fn detail_line(label: &'static str, value: String, style: Style) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {label}"), muted()),
        Span::styled(value, style),
    ])
}

/// Lines shown in the read-only detail modal.
pub(super) fn detail_lines(module: &TodoModule, id: u64) -> Vec<Line<'static>> {
    let Some(item) = module.store.items.iter().find(|i| i.id == id) else {
        return vec![Line::from(Span::styled(UI_TODO_MISSING, muted()))];
    };
    let value_style = Style::default().fg(theme::fg());
    let today = today_date();
    let mut lines: Vec<Line<'static>> = vec![
        Line::from(vec![
            Span::styled(
                format!("  {} ", item.status.icon()),
                Style::default()
                    .fg(status_color(item.status))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                item.title.clone(),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            format!("  {}", DETAIL_SEPARATOR.trim()),
            Style::default().fg(theme::border_inactive()),
        )),
        detail_line(
            DETAIL_STATUS_LABEL,
            item.status.label().to_string(),
            Style::default().fg(status_color(item.status)),
        ),
        detail_line(
            DETAIL_COLLECTION_LABEL,
            item.collection
                .clone()
                .unwrap_or_else(|| DETAIL_EMPTY.to_string()),
            Style::default().fg(theme::magenta()),
        ),
        detail_line(
            DETAIL_PRIORITY_LABEL,
            item.priority
                .map(|p| p.label().to_string())
                .unwrap_or_else(|| PRIORITY_NONE_LABEL.to_string()),
            value_style,
        ),
    ];
    let due_text = match item.due_at.as_deref() {
        Some(raw) => {
            let overdue = chrono::NaiveDate::parse_from_str(raw, DATE_FMT)
                .ok()
                .is_some_and(|d| {
                    d < today && item.status != TodoStatus::Done && !item.is_archived()
                });
            if overdue {
                format!("{raw}{DUE_OVERDUE_SUFFIX}")
            } else {
                raw.to_string()
            }
        }
        None => DETAIL_EMPTY.to_string(),
    };
    lines.push(detail_line(
        DETAIL_DUE_LABEL,
        due_text,
        Style::default().fg(theme::cyan()),
    ));
    let reminder_text = match (&item.remind_at, item.remind_repeat) {
        (Some(at), Some(repeat)) => format!("{at} {}", repeat.label()),
        (Some(at), None) => at.clone(),
        _ => DETAIL_EMPTY.to_string(),
    };
    lines.push(detail_line(
        DETAIL_REMINDER_LABEL,
        reminder_text,
        Style::default().fg(theme::yellow()),
    ));
    lines.push(detail_line(
        DETAIL_TASK_REPEAT_LABEL,
        item.task_repeat
            .map(|r| r.label().to_string())
            .unwrap_or_else(|| DETAIL_EMPTY.to_string()),
        Style::default().fg(theme::orange()),
    ));
    let tags = if item.tags.is_empty() {
        DETAIL_EMPTY.to_string()
    } else {
        item.tags
            .iter()
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    lines.push(detail_line(
        DETAIL_TAGS_LABEL,
        tags,
        Style::default().fg(theme::cyan()),
    ));
    lines.push(detail_line(
        DETAIL_BRANCH_LABEL,
        item.branch
            .clone()
            .unwrap_or_else(|| DETAIL_EMPTY.to_string()),
        Style::default().fg(theme::orange()),
    ));
    lines.push(detail_line(
        DETAIL_CREATED_LABEL,
        item.created_at.clone(),
        value_style,
    ));
    lines.push(detail_line(
        DETAIL_COMPLETED_LABEL,
        item.completed_at
            .clone()
            .unwrap_or_else(|| DETAIL_EMPTY.to_string()),
        Style::default().fg(theme::green()),
    ));
    lines.push(detail_line(
        DETAIL_ARCHIVED_LABEL,
        item.archived_at
            .clone()
            .unwrap_or_else(|| DETAIL_EMPTY.to_string()),
        Style::default().fg(theme::cyan()),
    ));
    lines.push(detail_line(
        DETAIL_NOTES_LABEL,
        truncate_chars(
            &item
                .notes
                .clone()
                .unwrap_or_else(|| DETAIL_EMPTY.to_string()),
            56,
        ),
        value_style,
    ));
    lines.push(detail_line(
        DETAIL_SUBTASKS_LABEL,
        format!("{}{UI_ITEMS_COUNT_SUFFIX}", item.subtasks.len()),
        value_style,
    ));
    if item.subtasks.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("    {DETAIL_EMPTY}"),
            muted(),
        )));
    } else {
        for sub in &item.subtasks {
            let mark = if sub.done {
                SUBTASK_DONE_BOX
            } else {
                SUBTASK_OPEN_BOX
            };
            let style = if sub.done {
                Style::default().fg(theme::fg_muted())
            } else {
                Style::default().fg(theme::fg())
            };
            lines.push(Line::from(Span::styled(
                format!("    {mark} {}", truncate_chars(&sub.title, 52)),
                style,
            )));
        }
    }
    lines
}

fn render_detail_modal(module: &TodoModule, frame: &mut Frame, area: Rect, id: u64, scroll: usize) {
    let lines = detail_lines(module, id);
    let modal_area = centered(
        area,
        78,
        (lines.len() as u16 + 4)
            .min(area.height.saturating_sub(4))
            .max(10),
    );
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::blue()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            DETAIL_TITLE.to_string(),
            Style::default()
                .fg(theme::blue())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    let visible = inner.height.saturating_sub(2).max(1) as usize;
    let max_scroll = lines.len().saturating_sub(visible);
    let scroll = scroll.min(max_scroll);
    let mut shown: Vec<Line> = vec![Line::from("")];
    shown.extend(lines.into_iter().skip(scroll).take(visible));
    shown.push(Line::from(""));
    shown.push(Line::from(Span::styled(
        format!("  {DETAIL_HINT}"),
        muted(),
    )));
    frame.render_widget(Paragraph::new(shown).block(block), modal_area);
}

fn render_batch_delete_confirm(frame: &mut Frame, area: Rect, count: usize) {
    let modal_area = centered(area, 62, 9);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            CONFIRM_BATCH_DELETE_TITLE.to_string(),
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let question = format!(
        "{CONFIRM_BATCH_DELETE_QUESTION_PREFIX}{count}{CONFIRM_BATCH_DELETE_QUESTION_SUFFIX}"
    );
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
        Line::from(Span::styled(
            UI_DELETE_UNDO_HINT,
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
            Span::styled(UI_CONFIRM_BUTTON, muted()),
            Span::styled(
                " n / Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_CANCEL_LABEL, muted()),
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

fn render_import_preview(
    frame: &mut Frame,
    area: Rect,
    path: &str,
    entries: &[ParsedChecklistItem],
    duplicates: usize,
    selected: usize,
) {
    let limit = 12usize;
    let row_count = entries.len().min(limit);
    let height = (row_count + 8).min(area.height.saturating_sub(2) as usize) as u16;
    let modal_area = centered(area, 76, height.max(8));
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            IMPORT_PREVIEW_TITLE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    let start = selected
        .saturating_sub(limit / 2)
        .min(entries.len().saturating_sub(limit));
    let mut lines = vec![
        Line::from(Span::styled(format!("  {path}"), muted())),
        Line::from(Span::styled(
            format!(
                "{}{}{IMPORT_PREVIEW_SUMMARY_MIDDLE}{}{duplicates}{IMPORT_PREVIEW_DUPLICATES_SUFFIX}",
                IMPORT_PREVIEW_SUMMARY_PREFIX,
                entries.len(),
                IMPORT_PREVIEW_DUPLICATES_PREFIX
            ),
            muted(),
        )),
        Line::from(""),
    ];
    for (offset, entry) in entries.iter().enumerate().skip(start).take(limit) {
        let idx = start + offset;
        let is_sel = idx == selected;
        let marker = if is_sel {
            IMPORT_PREVIEW_SELECTED_PREFIX
        } else {
            IMPORT_PREVIEW_ROW_PREFIX
        };
        let check = if entry.done {
            STATUS_DONE_ICON
        } else {
            STATUS_TODO_ICON
        };
        let mut text = format!(
            "{}{}{}{}{IMPORT_PREVIEW_COUNTER_SUFFIX}{check} {}",
            IMPORT_PREVIEW_COUNTER_PREFIX,
            idx + 1,
            IMPORT_PREVIEW_COUNTER_MIDDLE,
            entries.len(),
            entry.title
        );
        if let Some(collection) = &entry.collection {
            text.push_str(&format!(" · {collection}{IMPORT_PREVIEW_COLLECTION_NEW}"));
        }
        if !entry.subtasks.is_empty() {
            text.push_str(&format!(
                " · {}{}",
                IMPORT_META_SUBTASKS_PREFIX,
                entry.subtasks.len()
            ));
        }
        let style = if is_sel {
            Style::default()
                .bg(theme::bg_highlight())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::fg())
        };
        lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(theme::cyan())),
            Span::styled(text, style),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", IMPORT_PREVIEW_HINT.trim_start()),
        muted(),
    )));
    let confirm_line = Line::from(vec![
        Span::styled(
            " Enter ",
            Style::default()
                .fg(theme::bg())
                .bg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(UI_IMPORT_BUTTON, Style::default()),
        Span::styled(
            " Esc ",
            Style::default()
                .fg(theme::bg())
                .bg(theme::border_inactive())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(UI_CANCEL_LABEL, Style::default()),
    ]);
    let button_y = inner
        .y
        .saturating_add((lines.len() as u16).saturating_sub(2));
    register_confirm(modal_area, &confirm_line, button_y, " Enter ");
    lines.push(confirm_line);
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

fn render_reminder_list(module: &TodoModule, frame: &mut Frame, area: Rect, selected: usize) {
    let (missed, upcoming) = module.reminder_list_entries();
    let mut lines: Vec<Line> = vec![Line::from("")];
    let mut row = 0usize;
    for (heading, group, heading_style) in [
        (REMINDER_LIST_MISSED, &missed, theme::orange()),
        (REMINDER_LIST_UPCOMING, &upcoming, theme::cyan()),
    ] {
        if group.is_empty() {
            continue;
        }
        lines.push(Line::from(Span::styled(
            heading,
            Style::default()
                .fg(heading_style)
                .add_modifier(Modifier::BOLD),
        )));
        for id in group {
            let Some(item) = module.store.items.iter().find(|i| i.id == *id) else {
                continue;
            };
            let is_sel = row == selected;
            let marker = if is_sel { "▸ " } else { REMINDER_LIST_PREFIX };
            let fresh = if module.last_notified_ids.contains(id) {
                REMINDER_LIST_NEW_MARK
            } else {
                ""
            };
            let stamp = item.remind_at.as_deref().unwrap_or_default();
            let text = format!(
                "{fresh}{IMPORT_META_REMINDER_ICON}{stamp} {}{}",
                item.title,
                item.collection
                    .as_deref()
                    .map(|c| format!(" [{c}]"))
                    .unwrap_or_default()
            );
            let style = if is_sel {
                Style::default()
                    .bg(theme::bg_highlight())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::fg())
            };
            lines.push(Line::from(vec![
                Span::styled(marker, Style::default().fg(theme::cyan())),
                Span::styled(text, style),
            ]));
            row += 1;
        }
    }
    if row == 0 {
        lines.push(Line::from(Span::styled(REMINDER_LIST_EMPTY, muted())));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!("  {}", REMINDER_LIST_HINT.trim_start()),
        muted(),
    )));
    let height = (lines.len() + 2).min(area.height.saturating_sub(2) as usize) as u16;
    let modal_area = centered(area, 76, height.max(8));
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            REMINDER_LIST_TITLE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    let visible = inner.height.saturating_sub(1) as usize;
    let offset = selected.saturating_sub(visible / 2);
    let paragraph = Paragraph::new(lines)
        .block(block)
        .scroll((offset as u16, 0));
    frame.render_widget(paragraph, modal_area);
}
