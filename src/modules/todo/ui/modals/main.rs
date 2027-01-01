use super::*;

/// Make a modal's confirm/cancel buttons clickable: clicking anywhere in the
/// dialog cancels, clicking the highlighted confirm button confirms.
pub(crate) fn register_confirm(
    modal_area: Rect,
    button_line: &Line<'_>,
    button_y: u16,
    marker: &str,
) {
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

pub(crate) fn render_modal(module: &TodoModule, frame: &mut Frame, area: Rect) {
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
        TodoModal::AiSubtasks { viewer, .. } => {
            viewer.render(frame, area);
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
