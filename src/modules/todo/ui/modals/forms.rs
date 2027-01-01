use super::*;

pub(crate) fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(4));
    let h = height.min(area.height.saturating_sub(2));
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

pub(crate) fn muted() -> Style {
    Style::default().fg(theme::fg_muted())
}

/// Like `render_input_modal` but adds a hint line under the buttons.
pub(crate) fn render_input_modal_with_hint(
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
pub(crate) fn render_picker_modal(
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

pub(crate) fn target_summary(module: &TodoModule, ids: &[u64]) -> String {
    if ids.len() == 1 {
        module.item_title(ids[0]).unwrap_or_default()
    } else {
        format!(
            "{UI_SELECTED_COUNT_PREFIX}{}{UI_SELECTED_COUNT_SUFFIX}",
            ids.len()
        )
    }
}
