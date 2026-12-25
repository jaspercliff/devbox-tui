use super::detail::*;
use super::*;
use crate::click::{self, Click};

fn register_modal_buttons(
    modal_area: Rect,
    button_line: &Line<'_>,
    button_y: u16,
    confirm_marker: &str,
    on_confirm: Click,
    on_cancel: Click,
) {
    click::add(modal_area, on_cancel);
    let inner = theme::rounded_block().inner(modal_area);
    let mut x = inner.x;
    for span in &button_line.spans {
        let width = span.content.chars().count() as u16;
        if span.content.contains(confirm_marker) {
            click::add(
                Rect {
                    x,
                    y: button_y,
                    width,
                    height: 1,
                },
                on_confirm,
            );
            break;
        }
        x = x.saturating_add(width);
    }
}

pub(super) fn render_modal(module: &DockerModule, frame: &mut Frame, area: Rect) {
    match &module.modal {
        DockerModal::None => {}
        DockerModal::Pull { buffer } => render_input_modal(
            frame,
            area,
            " ⇣ Pull Image ",
            "Image",
            "nginx:latest",
            buffer,
            "Pull",
        ),
        DockerModal::Exec { buffer } => {
            let name = module
                .selected_container()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "container".to_string());
            let title = format!(" ⌘ Exec in {name} (runs: sh -c) ");
            render_input_modal(frame, area, &title, "$", "command...", buffer, "Run");
        }
        DockerModal::ExecOutput {
            container,
            command,
            output,
            scroll,
            is_error,
            running,
        } => {
            render_exec_output_modal(
                frame, area, container, command, output, *scroll, *is_error, *running,
            );
        }
        DockerModal::CopyFile { buffer } => {
            let name = module
                .selected_container()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "container".to_string());
            let title = format!(" ⇩ Copy file from {name} → ./ ");
            render_input_modal(
                frame,
                area,
                &title,
                "Path",
                "/etc/hosts",
                buffer,
                "Copy to cwd",
            );
        }
        DockerModal::Run { focus, fields } => render_run_modal(frame, area, *focus, fields),
    }
}

pub(super) fn clear_area(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
}

pub(super) fn render_input_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    label: &str,
    placeholder: &str,
    buffer: &str,
    action: &str,
) {
    let modal_area = theme::centered_rect(area, 68, 7);
    clear_area(frame, modal_area);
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
                format!("  {label} › "),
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

pub(super) fn render_run_modal(frame: &mut Frame, area: Rect, focus: usize, fields: &[String; 5]) {
    let modal_area = theme::centered_rect(area, 76, 14);
    clear_area(frame, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::green()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ▶ Run Container ",
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ));

    let labels = [
        ("Image *", "nginx:latest"),
        ("Name", "my-container"),
        ("Ports", "8080:80, 443:443"),
        ("Env", "K=V, K2=V2"),
        ("Cmd", "/bin/sh -c ..."),
    ];

    let mut lines = vec![Line::from("")];
    for (idx, (label, placeholder)) in labels.iter().enumerate() {
        let focused = idx == focus;
        let marker = if focused {
            Span::styled(
                "  ▸ ",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("    ", Style::default())
        };
        let label_style = if focused {
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::fg_muted())
        };
        let value = &fields[idx];
        let value_span = if value.is_empty() {
            Span::styled(
                placeholder.to_string(),
                Style::default()
                    .fg(theme::border_inactive())
                    .add_modifier(Modifier::ITALIC),
            )
        } else {
            Span::styled(value.clone(), Style::default().fg(theme::fg()))
        };
        let mut row = vec![
            marker,
            Span::styled(format!("{label:<9} "), label_style),
            value_span,
        ];
        if focused {
            row.push(Span::styled(
                "▏",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ));
        }
        lines.push(Line::from(row));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            "  Tab ",
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Next field   ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            " Enter ",
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Create & Start   ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            " Esc ",
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Cancel", Style::default().fg(theme::fg_muted())),
    ]));

    let inner = theme::rounded_block().inner(modal_area);
    click::add(modal_area, Click::Module(INPUT, 254, 0));
    for idx in 0..5 {
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(1 + idx as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(INPUT, idx as u16, 0),
        );
    }
    let button_y = inner.y.saturating_add(7);
    register_modal_buttons(
        modal_area,
        &lines[7],
        button_y,
        " Enter ",
        Click::Module(INPUT, 255, 0),
        Click::Module(INPUT, 254, 0),
    );
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_exec_output_modal(
    frame: &mut Frame,
    area: Rect,
    container: &str,
    command: &str,
    output: &str,
    scroll: u16,
    is_error: bool,
    running: bool,
) {
    let modal_area = theme::centered_rect(area, 96, 24);
    clear_area(frame, modal_area);
    click::add(modal_area, Click::Module(INPUT, 254, 0));
    let border_color = if is_error {
        theme::red()
    } else {
        theme::blue()
    };
    let title = format!(
        " ⌘ Exec {container} $ {} ",
        truncate_chars(command, modal_area.width.saturating_sub(18) as usize)
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title,
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .split(inner);

    let status = if running {
        Span::styled(
            " ● Running...",
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        )
    } else if is_error {
        Span::styled(
            " ● Failed",
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " ● Completed",
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        )
    };
    frame.render_widget(Paragraph::new(Line::from(status)), chunks[0]);

    let body_text = if output.is_empty() {
        if running {
            "Waiting for command output..."
        } else {
            "(no output)"
        }
    } else {
        output
    };
    let p = Paragraph::new(body_text)
        .style(Style::default().fg(if is_error { theme::red() } else { theme::fg() }))
        .scroll((scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(p, chunks[1]);

    let footer = Line::from(vec![
        Span::styled(" j/k", Style::default().fg(theme::magenta())),
        Span::styled(":Scroll  ", Style::default().fg(theme::fg_muted())),
        Span::styled("g/G", Style::default().fg(theme::magenta())),
        Span::styled(":Top/Bottom  ", Style::default().fg(theme::fg_muted())),
        Span::styled("y", Style::default().fg(theme::cyan())),
        Span::styled(":Copy  ", Style::default().fg(theme::fg_muted())),
        Span::styled("Esc/q", Style::default().fg(theme::red())),
        Span::styled(":Close", Style::default().fg(theme::fg_muted())),
    ]);
    frame.render_widget(Paragraph::new(footer), chunks[2]);
}

pub(super) fn kv_line<'a>(k: &'a str, v: &'a str) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!("{k:<10}: "),
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(v),
    ])
}

pub(super) fn section_line(title: &str) -> Line<'_> {
    Line::from(Span::styled(
        format!("[{title}]"),
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    ))
}

fn confirm_message(module: &DockerModule, target: &ConfirmTarget) -> (String, String) {
    match target {
        ConfirmTarget::Container { name, .. } => (
            format!("Remove container '{name}'? (force)"),
            "⚠ Confirm Delete".to_string(),
        ),
        ConfirmTarget::Image { name, .. } => (
            format!("Remove image '{name}'? (force)"),
            "⚠ Confirm Delete".to_string(),
        ),
        ConfirmTarget::Network { name, .. } => (
            format!("Remove network '{name}'?"),
            "⚠ Confirm Delete".to_string(),
        ),
        ConfirmTarget::Volume { name } => (
            format!("Remove volume '{name}'? Data will be lost."),
            "⚠ Confirm Delete".to_string(),
        ),
        ConfirmTarget::PruneContainers => {
            let stopped = module
                .containers
                .iter()
                .filter(|c| c.state != "running")
                .count();
            (
                format!("Prune {stopped} stopped container(s)?"),
                "⚠ Confirm Prune".to_string(),
            )
        }
        ConfirmTarget::PruneImages => {
            let dangling = module
                .images
                .iter()
                .filter(|i| i.repo_tags.trim().is_empty() || i.repo_tags == "<none>")
                .count();
            (
                format!("Prune {dangling} dangling image(s)?"),
                "⚠ Confirm Prune".to_string(),
            )
        }
        ConfirmTarget::PruneVolumes => {
            let unused = module.volumes.len();
            (
                format!("Prune {unused} volume(s)? Data will be lost."),
                "⚠ Confirm Prune".to_string(),
            )
        }
        ConfirmTarget::PruneNetworks => {
            let unused = module.networks.len();
            (
                format!("Prune {unused} unused network(s)?"),
                "⚠ Confirm Prune".to_string(),
            )
        }
    }
}

pub(super) fn render_confirm_modal(
    module: &DockerModule,
    frame: &mut Frame,
    area: Rect,
    target: &ConfirmTarget,
) {
    let (msg, title) = confirm_message(module, target);
    let msg_w = msg.chars().count() as u16;
    let modal_w = (msg_w + 8).max(46).min(area.width.saturating_sub(4));
    let modal_area = theme::centered_rect(area, modal_w, 9);
    clear_area(frame, modal_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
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
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                msg,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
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
            Span::styled(" Confirm     ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                " n / Esc ",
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
        " y ",
        Click::Module(CONFIRM, 1, 0),
        Click::Module(CONFIRM, 0, 0),
    );
    let p = Paragraph::new(lines).block(block);
    frame.render_widget(p, modal_area);
}
