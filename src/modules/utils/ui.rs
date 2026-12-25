use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, Wrap},
};

use super::{PortConfirm, UtilsFocus, UtilsModule, UtilsSubTab, click_kind, tools::DiffKind};
use crate::click::{self, Click};
use crate::theme;

pub fn render_utils(module: &mut UtilsModule, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Sub-tool switcher
            Constraint::Min(0),    // Active tool workspace
        ])
        .split(area);

    render_sub_header(module, frame, chunks[0]);

    match module.sub_tab {
        UtilsSubTab::Json => render_json_tool(module, frame, chunks[1]),
        UtilsSubTab::Base64 => render_base64_tool(module, frame, chunks[1]),
        UtilsSubTab::Diff => render_diff_tool(module, frame, chunks[1]),
        UtilsSubTab::Jwt => render_jwt_tool(module, frame, chunks[1]),
        UtilsSubTab::KillPort => render_killport_tool(module, frame, area, chunks[1]),
    }
}

fn pill(label: String, active: bool) -> Span<'static> {
    Span::styled(format!(" {label} "), theme::pill_style(active))
}

fn pane_title(icon: &str, label: &str, color: Color, hint: Option<&str>) -> Line<'static> {
    let mut spans = vec![
        Span::styled(
            format!(" {icon} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{label} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ];
    if let Some(hint) = hint {
        spans.push(Span::styled(
            format!("· {hint} "),
            Style::default().fg(theme::fg_muted()),
        ));
    }
    Line::from(spans)
}

fn render_sub_header(module: &UtilsModule, frame: &mut Frame, area: Rect) {
    let sep = Span::styled(" │ ", Style::default().fg(theme::border_inactive()));

    let mut spans = vec![
        Span::raw(" "),
        pill("J JSON".to_string(), module.sub_tab == UtilsSubTab::Json),
        Span::raw(" "),
        pill(
            "B Base64".to_string(),
            module.sub_tab == UtilsSubTab::Base64,
        ),
        Span::raw(" "),
        pill("D Diff".to_string(), module.sub_tab == UtilsSubTab::Diff),
        Span::raw(" "),
        pill("W JWT".to_string(), module.sub_tab == UtilsSubTab::Jwt),
        Span::raw(" "),
        pill(
            "P KillPort".to_string(),
            module.sub_tab == UtilsSubTab::KillPort,
        ),
    ];

    if module.sub_tab == UtilsSubTab::Base64 {
        let mode_str = if module.b64_url_safe {
            "URL_SAFE"
        } else {
            "STANDARD"
        };
        spans.push(sep);
        spans.push(Span::styled(
            format!(" Variant: {mode_str} (u) "),
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    }

    // Register hit rects for the sub-tool pills (1-cell gap between pills).
    let labels = [
        " J JSON ",
        " B Base64 ",
        " D Diff ",
        " W JWT ",
        " P KillPort ",
    ];
    let inner = theme::rounded_block().inner(area);
    let mut tx = inner.x.saturating_add(1);
    for (idx, label) in labels.iter().enumerate() {
        let w = label.chars().count() as u16;
        click::add(
            Rect {
                x: tx,
                y: inner.y,
                width: w,
                height: 1,
            },
            Click::Module(click_kind::SUB_TAB, idx as u16, 0),
        );
        tx = tx.saturating_add(w + 1);
    }

    let block = theme::rounded_block().border_style(Style::default().fg(theme::border_inactive()));
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

fn render_json_tool(module: &mut UtilsModule, frame: &mut Frame, area: Rect) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
        .split(area);

    click::add(panes[0], Click::Module(click_kind::PANE_EDIT, 0, 0));
    click::add(panes[1], Click::Module(click_kind::PANE, 1, 0));
    let left_active = module.focus == UtilsFocus::InputA;
    let right_active = module.focus == UtilsFocus::InputBOrOutput;

    let left_title = if module.insert_mode && left_active {
        pane_title(
            "✎",
            "JSON Input",
            theme::cyan(),
            Some("INSERT · Esc to format"),
        )
    } else {
        pane_title(
            "✎",
            "JSON Input",
            theme::cyan(),
            Some("i:Edit  f:Format  m:Minify"),
        )
    };

    let left_block = theme::panel_block(left_active).title(left_title);

    module.json_input.set_block(left_block);
    module.json_input.set_cursor_line_style(Style::default());
    frame.render_widget(&module.json_input, panes[0]);

    let right_block = theme::panel_block(right_active).title(pane_title(
        "✦",
        "Formatted Output",
        theme::green(),
        Some("y:Copy"),
    ));

    if let Some(err) = &module.json_error {
        let p = Paragraph::new(err.as_str())
            .style(Style::default().fg(theme::red()))
            .block(right_block)
            .wrap(Wrap { trim: false });
        frame.render_widget(p, panes[1]);
    } else {
        let lines: Vec<Line> = module
            .json_output
            .lines()
            .map(highlight_json_line)
            .collect();
        let p = Paragraph::new(lines)
            .block(right_block)
            .scroll((module.json_scroll, 0))
            .wrap(Wrap { trim: false });
        frame.render_widget(p, panes[1]);
    }
}

fn render_base64_tool(module: &mut UtilsModule, frame: &mut Frame, area: Rect) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(area);

    click::add(panes[0], Click::Module(click_kind::PANE_EDIT, 0, 0));
    click::add(panes[1], Click::Module(click_kind::PANE, 1, 0));
    let left_active = module.focus == UtilsFocus::InputA;
    let right_active = module.focus == UtilsFocus::InputBOrOutput;

    let left_title = if module.insert_mode && left_active {
        pane_title("✎", "Input", theme::cyan(), Some("INSERT · Esc to finish"))
    } else {
        pane_title(
            "✎",
            "Input",
            theme::cyan(),
            Some("i:Edit  e:Encode  d:Decode"),
        )
    };

    let left_block = theme::panel_block(left_active).title(left_title);

    module.b64_input.set_block(left_block);
    module.b64_input.set_cursor_line_style(Style::default());
    frame.render_widget(&module.b64_input, panes[0]);

    let right_block = theme::panel_block(right_active).title(pane_title(
        "✦",
        "Output",
        theme::green(),
        Some("y:Copy"),
    ));

    if let Some(err) = &module.b64_error {
        let p = Paragraph::new(err.as_str())
            .style(Style::default().fg(theme::red()))
            .block(right_block)
            .wrap(Wrap { trim: false });
        frame.render_widget(p, panes[1]);
    } else {
        let p = Paragraph::new(module.b64_output.as_str())
            .style(Style::default().fg(theme::green()))
            .block(right_block)
            .scroll((module.b64_scroll, 0))
            .wrap(Wrap { trim: false });
        frame.render_widget(p, panes[1]);
    }
}

fn render_diff_tool(module: &mut UtilsModule, frame: &mut Frame, area: Rect) {
    let v_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);

    let top_panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(v_chunks[0]);

    click::add(top_panes[0], Click::Module(click_kind::PANE_EDIT, 0, 0));
    click::add(top_panes[1], Click::Module(click_kind::PANE_EDIT, 1, 0));
    click::add(v_chunks[1], Click::Module(click_kind::PANE, 2, 0));
    let a_active = module.focus == UtilsFocus::InputA;
    let b_active = module.focus == UtilsFocus::InputBOrOutput;
    let diff_active = module.focus == UtilsFocus::DiffOutput;

    let a_title = if module.insert_mode && a_active {
        pane_title(
            "A",
            "Original",
            theme::yellow(),
            Some("INSERT · Esc to diff"),
        )
    } else {
        pane_title("A", "Original", theme::yellow(), Some("i:Edit"))
    };
    let b_title = if module.insert_mode && b_active {
        pane_title("B", "Modified", theme::cyan(), Some("INSERT · Esc to diff"))
    } else {
        pane_title("B", "Modified", theme::cyan(), Some("i:Edit"))
    };

    module
        .diff_left
        .set_block(theme::panel_block(a_active).title(a_title));
    module.diff_left.set_cursor_line_style(Style::default());
    frame.render_widget(&module.diff_left, top_panes[0]);

    module
        .diff_right
        .set_block(theme::panel_block(b_active).title(b_title));
    module.diff_right.set_cursor_line_style(Style::default());
    frame.render_widget(&module.diff_right, top_panes[1]);

    let added = module
        .diff_lines
        .iter()
        .filter(|d| d.kind == DiffKind::Added)
        .count();
    let removed = module
        .diff_lines
        .iter()
        .filter(|d| d.kind == DiffKind::Removed)
        .count();

    let diff_title = Line::from(vec![
        Span::styled(
            " ± ",
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "Unified Diff ",
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" +{added} "),
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            format!(" -{removed} "),
            Style::default()
                .bg(theme::red())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " · j/k/gg/G:Scroll  y:Copy ",
            Style::default().fg(theme::fg_muted()),
        ),
    ]);
    let diff_block = theme::panel_block(diff_active).title(diff_title);

    let lines: Vec<Line> = module
        .diff_lines
        .iter()
        .map(|d| {
            let old_s = d
                .old_line
                .map(|n| format!("{n:>3}"))
                .unwrap_or_else(|| "   ".to_string());
            let new_s = d
                .new_line
                .map(|n| format!("{n:>3}"))
                .unwrap_or_else(|| "   ".to_string());
            let (sigil, color) = match d.kind {
                DiffKind::Same => (" ", theme::fg_muted()),
                DiffKind::Added => ("+", theme::green()),
                DiffKind::Removed => ("-", theme::red()),
            };
            Line::from(vec![
                Span::styled(
                    format!("{old_s} {new_s} "),
                    Style::default().fg(theme::border_inactive()),
                ),
                Span::styled(format!("{sigil} {}", d.text), Style::default().fg(color)),
            ])
        })
        .collect();

    let p = Paragraph::new(lines)
        .block(diff_block)
        .scroll((module.diff_scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(p, v_chunks[1]);
}

fn render_jwt_tool(module: &mut UtilsModule, frame: &mut Frame, area: Rect) {
    let v_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(6)])
        .split(area);

    click::add(v_chunks[0], Click::Module(click_kind::PANE_EDIT, 0, 0));
    click::add(v_chunks[1], Click::Module(click_kind::PANE, 1, 0));
    let top_active = module.focus == UtilsFocus::InputA;
    let bot_active = module.focus != UtilsFocus::InputA;

    let top_title = if module.insert_mode && top_active {
        pane_title(
            "✎",
            "JWT Token",
            theme::cyan(),
            Some("INSERT · Esc to decode"),
        )
    } else {
        pane_title(
            "✎",
            "JWT Token",
            theme::cyan(),
            Some("i:Paste/Edit  r:Decode  C:Clear"),
        )
    };

    module
        .jwt_input
        .set_block(theme::panel_block(top_active).title(top_title));
    module.jwt_input.set_cursor_line_style(Style::default());
    frame.render_widget(&module.jwt_input, v_chunks[0]);

    let bot_block = theme::panel_block(bot_active).title(pane_title(
        "✦",
        "Decoded Header & Payload",
        theme::green(),
        Some("y:Copy JSON"),
    ));

    if let Some(err) = &module.jwt_error {
        let p = Paragraph::new(err.as_str())
            .style(Style::default().fg(theme::red()))
            .block(bot_block)
            .wrap(Wrap { trim: false });
        frame.render_widget(p, v_chunks[1]);
        return;
    }

    let Some(decoded) = &module.jwt_decoded else {
        let p = Paragraph::new("Paste a JWT token above and press Esc or r to decode.")
            .style(Style::default().fg(theme::fg_muted()))
            .block(bot_block);
        frame.render_widget(p, v_chunks[1]);
        return;
    };

    let mut lines = Vec::new();
    if let Some((msg, is_expired)) = &decoded.exp_status {
        lines.push(Line::from(vec![
            Span::styled(
                "Status   : ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                msg.as_str(),
                Style::default()
                    .fg(if *is_expired {
                        theme::red()
                    } else {
                        theme::green()
                    })
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
    }
    if let Some(iat) = &decoded.iat_str {
        lines.push(Line::from(vec![
            Span::styled(
                "Issued At: ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(iat.as_str(), Style::default().fg(theme::fg())),
        ]));
    }
    lines.push(Line::from(vec![
        Span::styled(
            "Signature: ",
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{} ({} chars)", decoded.signature, decoded.signature.len()),
            Style::default().fg(theme::fg_muted()),
        ),
    ]));
    lines.push(Line::from(""));

    lines.push(Line::from(vec![
        Span::styled(
            " Header ",
            Style::default()
                .bg(theme::magenta())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ]));
    for l in decoded.header_pretty.lines() {
        lines.push(highlight_json_line(l));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            " Payload ",
            Style::default()
                .bg(theme::blue())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ]));
    for l in decoded.payload_pretty.lines() {
        lines.push(highlight_json_line(l));
    }

    let p = Paragraph::new(lines)
        .block(bot_block)
        .scroll((module.jwt_scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(p, v_chunks[1]);
}

fn render_killport_tool(module: &mut UtilsModule, frame: &mut Frame, full_area: Rect, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    let port_display = if module.port_filter_mode {
        format!("{}▏", module.port_filter)
    } else if module.port_filter.is_empty() {
        "(all listening TCP ports)".to_string()
    } else {
        module.port_filter.clone()
    };

    let filter_line = Line::from(vec![
        Span::styled(
            " / ",
            Style::default()
                .bg(theme::orange())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " Port Filter: ",
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            port_display,
            Style::default()
                .fg(if module.port_filter_mode {
                    theme::cyan()
                } else {
                    theme::fg()
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("   │   ", Style::default().fg(theme::border_inactive())),
        Span::styled(
            "/:Filter  r:Refresh  x:Kill PID  X:Kill -9  K:Kill All",
            Style::default().fg(theme::fg_muted()),
        ),
    ]);

    click::add(
        Rect {
            x: chunks[0].x.saturating_add(2),
            y: chunks[0].y,
            width: 30.min(chunks[0].width.saturating_sub(2)),
            height: 1,
        },
        Click::Module(click_kind::PANE, 0, 0),
    );
    let filter_block =
        theme::rounded_block().border_style(Style::default().fg(if module.port_filter_mode {
            theme::border_active()
        } else {
            theme::border_inactive()
        }));
    frame.render_widget(Paragraph::new(filter_line).block(filter_block), chunks[0]);

    let rows: Vec<Row> = module
        .port_processes
        .iter()
        .map(|p| {
            Row::new(vec![
                Cell::from(Span::styled(
                    p.pid.clone(),
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    p.command.clone(),
                    Style::default().fg(theme::fg()),
                )),
                Cell::from(Span::styled(
                    p.user.clone(),
                    Style::default().fg(theme::fg_muted()),
                )),
                Cell::from(Span::styled(
                    p.address.clone(),
                    Style::default()
                        .fg(theme::green())
                        .add_modifier(Modifier::BOLD),
                )),
            ])
        })
        .collect();

    let header = Row::new(vec!["PID", "Command", "User", "Listening Address"]).style(
        Style::default()
            .fg(theme::yellow())
            .add_modifier(Modifier::BOLD),
    );

    let table = Table::new(
        rows,
        [
            Constraint::Length(10),
            Constraint::Percentage(25),
            Constraint::Percentage(15),
            Constraint::Percentage(50),
        ],
    )
    .header(header)
    .block(
        theme::panel_block(!module.port_filter_mode).title(pane_title(
            "◈",
            "Listening Ports",
            theme::green(),
            Some(&format!("{}", module.port_processes.len())),
        )),
    )
    .row_highlight_style(theme::highlight_row_style());

    // Register hit rects for visible port rows. The table has a 1-line header
    // and a single-line top border; scrolling follows the selected row.
    let table_inner = theme::panel_block(!module.port_filter_mode).inner(chunks[1]);
    let data_y = table_inner.y.saturating_add(1);
    let data_h = table_inner.height.saturating_sub(1) as usize;
    let selected = module.port_table_state.selected();
    let len = module.port_processes.len();
    let start = match selected {
        Some(s) if data_h > 0 && s >= data_h => s + 1 - data_h,
        _ => 0,
    }
    .min(len.saturating_sub(1));
    for (offset, idx) in (start..len).take(data_h).enumerate() {
        click::add(
            Rect {
                x: table_inner.x,
                y: data_y.saturating_add(offset as u16),
                width: table_inner.width,
                height: 1,
            },
            Click::Module(click_kind::ROW, idx.min(u16::MAX as usize) as u16, 0),
        );
    }

    frame.render_stateful_widget(table, chunks[1], &mut module.port_table_state);

    if let Some(confirm) = &module.port_confirm {
        let msg = match confirm {
            PortConfirm::Pid {
                pid,
                command,
                force,
            } => {
                let sig = if *force { "SIGKILL (-9)" } else { "SIGTERM" };
                format!("Kill {command} (PID {pid}) with {sig}?")
            }
            PortConfirm::Port { port, .. } => {
                format!("Kill ALL processes listening on port {port}?")
            }
        };

        let msg_w = msg.chars().count() as u16;
        let modal_w = (msg_w + 8).max(46);
        let modal_area = theme::centered_rect(full_area, modal_w, 9);
        frame.render_widget(Clear, modal_area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::red()))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                " ⚠ Confirm Kill ",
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
        add_modal_buttons(modal_area, &[(1, 3), (16, 9)], |idx| {
            Click::Module(click_kind::CONFIRM, if idx == 0 { 1 } else { 0 }, 0)
        });
        let p = Paragraph::new(lines).block(block);
        frame.render_widget(p, modal_area);
    }
}

fn add_modal_buttons(modal_area: Rect, buttons: &[(u16, u16)], click: impl Fn(usize) -> Click) {
    let inner = theme::rounded_block().inner(modal_area);
    for (i, (x, w)) in buttons.iter().enumerate() {
        click::add(
            Rect {
                x: inner.x.saturating_add(*x),
                y: inner.y.saturating_add(3),
                width: *w,
                height: 1,
            },
            click(i),
        );
    }
}

fn highlight_json_line(line: &str) -> Line<'_> {
    if let Some((left, right)) = line.split_once(':') {
        let trimmed_left = left.trim_start();
        if trimmed_left.starts_with('"') && trimmed_left.ends_with('"') {
            return Line::from(vec![
                Span::styled(left, Style::default().fg(theme::cyan())),
                Span::raw(":"),
                Span::styled(right, Style::default().fg(json_val_color(right))),
            ]);
        }
    }
    Line::from(Span::styled(
        line,
        Style::default().fg(json_val_color(line)),
    ))
}

fn json_val_color(s: &str) -> ratatui::style::Color {
    let t = s.trim().trim_end_matches(',');
    if t.starts_with('"') {
        theme::green()
    } else if t == "true" || t == "false" {
        theme::yellow()
    } else if t == "null" {
        theme::magenta()
    } else if t
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        && !t.is_empty()
    {
        theme::blue()
    } else {
        theme::fg()
    }
}
