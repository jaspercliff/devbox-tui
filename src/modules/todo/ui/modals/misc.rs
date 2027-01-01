use super::*;

pub(crate) fn render_batch_delete_confirm(frame: &mut Frame, area: Rect, count: usize) {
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

pub(crate) fn render_import_preview(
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

pub(crate) fn render_reminder_list(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
) {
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
