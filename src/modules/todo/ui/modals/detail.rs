use super::*;

pub(crate) fn detail_line(label: &'static str, value: String, style: Style) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {label}"), muted()),
        Span::styled(value, style),
    ])
}

/// Lines shown in the read-only detail modal.
pub(crate) fn detail_lines(module: &TodoModule, id: u64) -> Vec<Line<'static>> {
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

pub(crate) fn render_detail_modal(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    scroll: usize,
) {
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
