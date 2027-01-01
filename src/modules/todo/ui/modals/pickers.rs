use super::*;

pub(crate) fn render_move_picker(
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

pub(crate) fn render_due_picker(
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

pub(crate) fn render_snooze_picker(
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

pub(crate) fn render_subtasks_modal(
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
