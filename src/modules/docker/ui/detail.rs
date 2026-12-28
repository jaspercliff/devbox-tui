use super::modals::{kv_line, section_line};
use super::*;
use crate::click::{self, Click};

pub(super) fn detail_pill(label: &str, active: bool) -> Span<'static> {
    Span::styled(format!(" {label} "), theme::pill_style(active))
}

const DETAIL_TABS: [(&str, DetailTab); 3] = [
    ("Logs", DetailTab::Logs),
    ("Inspect", DetailTab::Inspect),
    ("Stats", DetailTab::Stats),
];

pub(super) fn render_detail_pane(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 1, 0));
    let mut x = area.x.saturating_add(1);
    for (idx, (label, _)) in DETAIL_TABS.iter().enumerate() {
        let width = label.len() as u16 + 2;
        click::add(
            Rect {
                x,
                y: area.y,
                width,
                height: 1,
            },
            Click::Module(DETAIL_TAB, idx as u16, 0),
        );
        x = x.saturating_add(width + 1);
    }
    let active = module.focus == FocusPane::Detail;
    let sep = Span::styled(" ", Style::default());

    let mut title_spans = vec![Span::raw(" ")];
    for (idx, (label, tab)) in DETAIL_TABS.iter().enumerate() {
        if idx > 0 {
            title_spans.push(sep.clone());
        }
        title_spans.push(detail_pill(label, module.detail_tab == *tab));
    }
    if module.detail_tab == DetailTab::Logs {
        let searching = module.log_search_mode || !module.log_search.is_empty();
        if module.auto_follow && !searching {
            title_spans.push(Span::raw(" "));
            title_spans.push(Span::styled(
                " F ",
                Style::default()
                    .bg(theme::green())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ));
        }
        if searching {
            title_spans.push(Span::raw(" "));
            title_spans.push(Span::styled(
                "/",
                Style::default()
                    .fg(theme::orange())
                    .add_modifier(Modifier::BOLD),
            ));
            title_spans.push(Span::styled(
                format!(
                    "{}{} ",
                    module.log_search,
                    if module.log_search_mode { "▏" } else { "" }
                ),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ));
            let total = module.log_matches().len();
            if total > 0 {
                let pos = module
                    .log_match_pos
                    .map(|p| (p + 1).min(total))
                    .unwrap_or(0);
                title_spans.push(Span::styled(
                    format!("[{pos}/{total}] "),
                    Style::default().fg(theme::orange()),
                ));
            } else if !module.log_search.trim().is_empty() {
                title_spans.push(Span::styled("[0/0] ", Style::default().fg(theme::red())));
            }
        }
    }

    let block = theme::panel_block(active).title(Line::from(title_spans));

    match module.detail_tab {
        DetailTab::Logs => {
            if module.logs.is_empty() {
                let p = Paragraph::new("No logs yet. Select a container to stream logs.")
                    .style(Style::default().fg(theme::fg_muted()))
                    .block(block);
                frame.render_widget(p, area);
                return;
            }

            let inner_height = area.height.saturating_sub(2) as usize;
            let total = module.logs.len();
            let scroll = if module.auto_follow {
                total.saturating_sub(inner_height) as u16
            } else {
                module.log_scroll.min(total.saturating_sub(1) as u16)
            };

            let q = module.log_search.trim().to_lowercase();
            let matches = module.log_matches();
            let current_line = module
                .log_match_pos
                .and_then(|pos| matches.get(pos).copied());

            let lines: Vec<Line> = module
                .logs
                .iter()
                .enumerate()
                .map(|(idx, l)| {
                    if q.is_empty() || !l.to_lowercase().contains(&q) {
                        Line::from(l.as_str())
                    } else {
                        Line::from(highlight_log_line(l, &q, Some(idx) == current_line))
                    }
                })
                .collect();
            let p = Paragraph::new(lines)
                .block(block)
                .scroll((scroll, 0))
                .wrap(Wrap { trim: false });
            frame.render_widget(p, area);
        }
        DetailTab::Inspect => {
            let Some(detail) = &module.inspect_detail else {
                let p = Paragraph::new("Select a container to inspect details.")
                    .style(Style::default().fg(theme::fg_muted()))
                    .block(block);
                frame.render_widget(p, area);
                return;
            };

            let mut lines = vec![
                kv_line("Name", &detail.name),
                kv_line("ID", &detail.id),
                kv_line("Image", &detail.image),
                kv_line("State", &detail.state),
                kv_line("Command", &detail.cmd),
                Line::from(""),
                section_line("Ports"),
            ];
            if detail.ports.is_empty() {
                lines.push(Line::from("  (none)"));
            } else {
                for p in &detail.ports {
                    lines.push(Line::from(format!("  • {p}")));
                }
            }

            lines.push(Line::from(""));
            lines.push(section_line("Networks"));
            if detail.networks.is_empty() {
                lines.push(Line::from("  (none)"));
            } else {
                for n in &detail.networks {
                    lines.push(Line::from(format!("  • {n}")));
                }
            }

            lines.push(Line::from(""));
            lines.push(section_line("Mounts"));
            if detail.mounts.is_empty() {
                lines.push(Line::from("  (none)"));
            } else {
                for m in &detail.mounts {
                    lines.push(Line::from(format!("  • {m}")));
                }
            }

            lines.push(Line::from(""));
            lines.push(section_line("Environment"));
            for e in &detail.env {
                lines.push(Line::from(format!("  {e}")));
            }

            let p = Paragraph::new(lines)
                .block(block)
                .scroll((module.inspect_scroll, 0))
                .wrap(Wrap { trim: false });
            frame.render_widget(p, area);
        }
        DetailTab::Stats => {
            let inner = block.inner(area);
            frame.render_widget(block, area);
            render_stats_content(module, frame, inner);
        }
    }
}

pub(super) fn render_stats_content(module: &DockerModule, frame: &mut Frame, area: Rect) {
    let Some(container) = module.selected_container() else {
        frame.render_widget(
            Paragraph::new("Select a container to view live resource stats.")
                .style(Style::default().fg(theme::fg_muted())),
            area,
        );
        return;
    };

    if !container.state.eq_ignore_ascii_case("running") && module.stats.is_none() {
        let msg = format!(
            "Container '{}' is {} — live stats are only available while running.",
            container.name, container.state
        );
        frame.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(theme::yellow()))
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let Some(stats) = &module.stats else {
        let msg = match &module.stats_error {
            Some(err) => format!("Stats unavailable: {err}"),
            None => "Waiting for first stats sample...".to_string(),
        };
        frame.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(theme::fg_muted()))
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // cpu label
            Constraint::Length(1), // cpu gauge
            Constraint::Length(1), // mem label
            Constraint::Length(1), // mem gauge
            Constraint::Length(1), // spacer
            Constraint::Length(1), // net
            Constraint::Length(1), // block io
            Constraint::Length(1), // pids
            Constraint::Length(1), // spacer
            Constraint::Min(6),    // sparklines
        ])
        .split(area);

    let cpu_color = if stats.cpu_percent < 50.0 {
        theme::green()
    } else if stats.cpu_percent < 80.0 {
        theme::yellow()
    } else {
        theme::red()
    };
    let mem_color = if stats.mem_percent < 70.0 {
        theme::cyan()
    } else if stats.mem_percent < 90.0 {
        theme::yellow()
    } else {
        theme::red()
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " CPU     ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:.1}%", stats.cpu_percent),
                Style::default().fg(cpu_color).add_modifier(Modifier::BOLD),
            ),
        ])),
        chunks[0],
    );
    frame.render_widget(
        Gauge::default()
            .ratio((stats.cpu_percent / 100.0).clamp(0.0, 1.0))
            .gauge_style(Style::default().fg(cpu_color).bg(theme::bg_highlight()))
            .label(""),
        chunks[1],
    );

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " Memory  ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "{} / {} ({:.1}%)",
                    format_bytes_adaptive(stats.mem_usage),
                    if stats.mem_limit > 0 {
                        format_bytes_adaptive(stats.mem_limit)
                    } else {
                        "-".to_string()
                    },
                    stats.mem_percent
                ),
                Style::default().fg(mem_color).add_modifier(Modifier::BOLD),
            ),
        ])),
        chunks[2],
    );
    frame.render_widget(
        Gauge::default()
            .ratio((stats.mem_percent / 100.0).clamp(0.0, 1.0))
            .gauge_style(Style::default().fg(mem_color).bg(theme::bg_highlight()))
            .label(""),
        chunks[3],
    );

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " Net I/O ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("↓ {}", format_bytes_adaptive(stats.net_rx)),
                Style::default().fg(theme::green()),
            ),
            Span::raw("   "),
            Span::styled(
                format!("↑ {}", format_bytes_adaptive(stats.net_tx)),
                Style::default().fg(theme::blue()),
            ),
        ])),
        chunks[5],
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " Blk I/O ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("R {}", format_bytes_adaptive(stats.blk_read)),
                Style::default().fg(theme::cyan()),
            ),
            Span::raw("   "),
            Span::styled(
                format!("W {}", format_bytes_adaptive(stats.blk_write)),
                Style::default().fg(theme::magenta()),
            ),
        ])),
        chunks[6],
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " PIDs    ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(stats.pids.to_string(), Style::default().fg(theme::fg())),
            Span::styled(
                format!("   ({} samples)", module.cpu_history.len()),
                Style::default().fg(theme::fg_muted()),
            ),
        ])),
        chunks[7],
    );

    let spark_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[9]);

    let cpu_spark = Sparkline::default()
        .block(
            theme::rounded_block()
                .border_style(Style::default().fg(theme::border_inactive()))
                .title(" CPU % (last 60 samples) "),
        )
        .data(&module.cpu_history)
        .max(100)
        .style(Style::default().fg(theme::green()));
    frame.render_widget(cpu_spark, spark_chunks[0]);

    let mem_spark = Sparkline::default()
        .block(
            theme::rounded_block()
                .border_style(Style::default().fg(theme::border_inactive()))
                .title(" Memory % (last 60 samples) "),
        )
        .data(&module.mem_history)
        .max(100)
        .style(Style::default().fg(theme::cyan()));
    frame.render_widget(mem_spark, spark_chunks[1]);
}

pub(super) fn render_image_detail(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 1, 0));
    let active = module.focus == FocusPane::Detail;
    let block = theme::panel_block(active).title(Line::from(vec![
        Span::styled(
            " ◈ ",
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "Image Details ",
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "· p Pull · x Remove ",
            Style::default().fg(theme::fg_muted()),
        ),
    ]));

    if let Some(err) = &module.image_detail_error {
        let p = Paragraph::new(format!("Failed to inspect image: {err}"))
            .style(Style::default().fg(theme::red()))
            .block(block)
            .wrap(Wrap { trim: false });
        frame.render_widget(p, area);
        return;
    }

    let Some(img) = &module.image_detail else {
        let msg = if module.selected_image().is_some() {
            "Loading image details..."
        } else {
            "Select an image to inspect its configuration."
        };
        let p = Paragraph::new(msg)
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        frame.render_widget(p, area);
        return;
    };

    let tags = if img.tags.is_empty() {
        "<none>:<none>".to_string()
    } else {
        img.tags.join(", ")
    };
    let platform = format!("{}/{}", img.os, img.arch);
    let layers = img.layers.to_string();
    let mut lines = vec![
        kv_line("ID", &img.id),
        kv_line("Tags", &tags),
        kv_line("Size", &img.size),
        kv_line("Created", &img.created),
        kv_line("Platform", &platform),
        kv_line("Layers", &layers),
        kv_line("Entrypoint", &img.entrypoint),
        kv_line("Cmd", &img.cmd),
        kv_line("WorkDir", &img.workdir),
        kv_line("User", &img.user),
    ];

    lines.push(Line::from(""));
    lines.push(section_line("Exposed Ports"));
    if img.exposed_ports.is_empty() {
        lines.push(Line::from("  (none)"));
    } else {
        for p in &img.exposed_ports {
            lines.push(Line::from(format!("  • {p}")));
        }
    }

    lines.push(Line::from(""));
    lines.push(section_line("Volumes"));
    if img.volumes.is_empty() {
        lines.push(Line::from("  (none)"));
    } else {
        for v in &img.volumes {
            lines.push(Line::from(format!("  • {v}")));
        }
    }

    lines.push(Line::from(""));
    lines.push(section_line("Environment"));
    if img.env.is_empty() {
        lines.push(Line::from("  (none)"));
    } else {
        for e in &img.env {
            lines.push(Line::from(format!("  {e}")));
        }
    }

    let p = Paragraph::new(lines)
        .block(block)
        .scroll((module.inspect_scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(p, area);
}

pub(super) fn highlight_log_line(line: &str, q: &str, current: bool) -> Vec<Span<'static>> {
    let lower = line.to_lowercase();
    let match_style = if current {
        Style::default()
            .bg(theme::yellow())
            .fg(theme::bg())
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .bg(theme::orange())
            .fg(theme::bg())
            .add_modifier(Modifier::BOLD)
    };
    if lower.len() != line.len() {
        if lower.contains(q) {
            return vec![Span::styled(line.to_string(), match_style)];
        }
        return vec![Span::raw(line.to_string())];
    }
    let mut out = Vec::new();
    let mut last = 0usize;
    for (idx, _) in lower.match_indices(q) {
        if idx > last {
            out.push(Span::raw(line[last..idx].to_string()));
        }
        let end = idx + q.len();
        out.push(Span::styled(line[idx..end].to_string(), match_style));
        last = end;
    }
    if last < line.len() {
        out.push(Span::raw(line[last..].to_string()));
    }
    if out.is_empty() {
        out.push(Span::raw(line.to_string()));
    }
    out
}

pub(super) fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
