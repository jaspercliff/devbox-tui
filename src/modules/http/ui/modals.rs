use super::*;

pub(crate) fn render_input_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    border: Color,
    buffer: &str,
    placeholder: &str,
    action: &str,
) {
    let modal_area = theme::centered_rect(area, 66, 8);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title.to_string(),
            Style::default().fg(border).add_modifier(Modifier::BOLD),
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
                    .bg(border)
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {action}     "),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Cancel", Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(3);
    register_modal_buttons(
        modal_area,
        &lines[3],
        button_y,
        " Enter ",
        Click::Module(INPUT, 255, 0),
        Click::Module(INPUT, 254, 0),
    );
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(crate) fn render_save_modal(frame: &mut Frame, area: Rect, buffer: &str, current_name: &str) {
    let placeholder = if current_name.trim().is_empty() {
        "(request name)"
    } else {
        current_name
    };
    render_input_modal(
        frame,
        area,
        " ✎ Save to Collections ",
        theme::blue(),
        buffer,
        placeholder,
        "Save",
    );
}

pub(crate) fn render_env_modal(
    module: &HttpModule,
    frame: &mut Frame,
    area: Rect,
    var_idx: usize,
    editing_kv: Option<&(bool, String)>,
) {
    let modal_area = theme::centered_rect(area, 88, 20);

    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme::blue()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⚙ Environments ({{var}} substitution) ",
            Style::default()
                .fg(theme::blue())
                .add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(4),
            Constraint::Length(1),
        ])
        .split(inner);

    let mut env_spans = vec![
        Span::raw(" "),
        pill("0 none".to_string(), module.active_env.is_none()),
    ];

    for (idx, env) in module.environments.iter().enumerate() {
        env_spans.push(Span::raw(" "));
        let active = module.active_env == Some(idx);
        let style = if active {
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::fg_muted())
                .add_modifier(Modifier::BOLD)
        };
        env_spans.push(Span::styled(format!(" {} {} ", idx + 1, env.name), style));
    }
    frame.render_widget(Paragraph::new(Line::from(env_spans)), chunks[0]);

    if let Some(env_idx) = module.active_env
        && let Some(env) = module.environments.get(env_idx)
    {
        let rows: Vec<Row> = env
            .vars
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let check = if !p.disabled { "[✓]" } else { "[ ]" };
                let (mut k, mut v) = (p.key.clone(), p.value.clone());
                if i == var_idx
                    && let Some((editing_val, buf)) = editing_kv
                {
                    if *editing_val {
                        v = format!("{buf}▏");
                    } else {
                        k = format!("{buf}▏");
                    }
                }
                let style = if i == var_idx {
                    theme::highlight_row_style()
                } else {
                    Style::default()
                };
                Row::new(vec![Cell::from(check), Cell::from(k), Cell::from(v)]).style(style)
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(5),
                Constraint::Percentage(35),
                Constraint::Percentage(60),
            ],
        )
        .header(
            Row::new(vec!["On", "Variable", "Value"]).style(
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
        );
        frame.render_widget(table, chunks[1]);
    } else {
        frame.render_widget(
            Paragraph::new("No environment active. Select 1-9 to enable variable substitution, N to create one.")
                .style(Style::default().fg(theme::fg_muted())),
            chunks[1],
        );
    }

    let footer = Line::from(vec![
        Span::styled("0-9/hl", Style::default().fg(theme::magenta())),
        Span::styled(":Env ", Style::default().fg(theme::fg_muted())),
        Span::styled("a", Style::default().fg(theme::green())),
        Span::styled(":Add ", Style::default().fg(theme::fg_muted())),
        Span::styled("Enter", Style::default().fg(theme::cyan())),
        Span::styled(":Edit ", Style::default().fg(theme::fg_muted())),
        Span::styled("Space", Style::default().fg(theme::yellow())),
        Span::styled(":Toggle ", Style::default().fg(theme::fg_muted())),
        Span::styled("x", Style::default().fg(theme::red())),
        Span::styled(":DelVar ", Style::default().fg(theme::fg_muted())),
        Span::styled("N", Style::default().fg(theme::green())),
        Span::styled(":New ", Style::default().fg(theme::fg_muted())),
        Span::styled("R", Style::default().fg(theme::cyan())),
        Span::styled(":Rename ", Style::default().fg(theme::fg_muted())),
        Span::styled("D", Style::default().fg(theme::red())),
        Span::styled(":DelEnv ", Style::default().fg(theme::fg_muted())),
        Span::styled("Esc", Style::default().fg(theme::fg_muted())),
        Span::styled(":Close", Style::default().fg(theme::fg_muted())),
    ]);
    frame.render_widget(Paragraph::new(footer), chunks[2]);
}

pub(crate) fn render_env_name_modal(frame: &mut Frame, area: Rect, is_new: bool, buffer: &str) {
    let (title, action) = if is_new {
        (" ✎ New Environment ", "Create")
    } else {
        (" ✎ Rename Environment ", "Save")
    };
    render_input_modal(
        frame,
        area,
        title,
        theme::blue(),
        buffer,
        "environment name",
        action,
    );
}

pub(crate) fn render_delete_confirm_modal(frame: &mut Frame, area: Rect, target: &DeleteTarget) {
    let (msg, detail, title) = match target {
        DeleteTarget::Folder {
            path,
            requests,
            folders,
        } => (
            format!("Delete folder '{path}'?"),
            format!("{requests} request(s) and {folders} folder(s) will be removed (u to undo)"),
            "⚠ Confirm Delete",
        ),
        DeleteTarget::Request { name, .. } => (
            format!("Delete request '{name}'?"),
            "1 request will be removed (u to undo)".to_string(),
            "⚠ Confirm Delete",
        ),
    };
    let modal_w = (msg.chars().count().max(detail.chars().count()) as u16 + 8)
        .max(52)
        .min(area.width.saturating_sub(4));
    let modal_area = theme::centered_rect(area, modal_w, 9);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("  {msg}"),
            Style::default()
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!("  {detail}"),
            Style::default().fg(theme::fg_muted()),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  y ",
                Style::default()
                    .bg(theme::red())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" 确认删除   ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                " n ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" / Esc 取消", Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(4);
    register_modal_buttons(
        modal_area,
        &lines[4],
        button_y,
        " y ",
        Click::Module(CONFIRM, 1, 0),
        Click::Module(CONFIRM, 0, 0),
    );
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}
