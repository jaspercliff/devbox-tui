use super::*;
use crate::click::{self, Click};

const COMPOSE_ACTION_BUTTONS: &[(&str, u16)] = &[
    ("Space u Up ", MODAL_UP),
    ("Space d Down ", MODAL_DOWN),
    ("Space R Restart ", MODAL_RESTART),
    ("Space l Logs ", MODAL_LOGS),
];

pub(super) fn render_compose_detail(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 1, 0));
    let active = module.focus == FocusPane::Detail;
    let Some(project) = module.selected_compose_project() else {
        let block = theme::panel_block(active).title(panel_title(
            "▦",
            "Compose Project",
            theme::cyan(),
            0,
            None,
        ));
        frame.render_widget(
            Paragraph::new("No compose project selected. Press m to open Compose view.")
                .style(Style::default().fg(theme::fg_muted()))
                .block(block),
            area,
        );
        return;
    };

    let block = theme::panel_block(active).title(panel_title(
        "▦",
        &project.name,
        theme::cyan(),
        project.containers.len(),
        Some(&format!("{} running", project.running_count())),
    ));
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(theme::panel_block(active).inner(area));

    let services = if project.services.is_empty() {
        "-".to_string()
    } else {
        project.services.join(", ")
    };
    let workdir = project
        .working_dir
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let configs = if project.config_files.is_empty() {
        "-".to_string()
    } else {
        project
            .config_files
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let summary = vec![
        kv_line("Project", &project.name),
        kv_line("Services", &services),
        kv_line("Workdir", &workdir),
        kv_line("Config", &configs),
    ];
    frame.render_widget(Paragraph::new(summary), chunks[0]);

    let mut x = chunks[1].x;
    for (label, action) in COMPOSE_ACTION_BUTTONS {
        let width = label.chars().count() as u16;
        click::add(
            Rect {
                x,
                y: chunks[1].y,
                width,
                height: 1,
            },
            Click::Module(MODAL_ACTION, *action, 0),
        );
        x = x.saturating_add(width + 1);
    }
    let buttons: Vec<Span<'static>> = COMPOSE_ACTION_BUTTONS
        .iter()
        .map(|(label, _)| {
            Span::styled(
                format!("{label} "),
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            )
        })
        .collect();
    frame.render_widget(Paragraph::new(Line::from(buttons)), chunks[1]);

    if module.compose_logs.is_empty() {
        frame.render_widget(
            Paragraph::new("No compose logs. Press Space l to stream project logs.")
                .style(Style::default().fg(theme::fg_muted())),
            chunks[2],
        );
    } else {
        let inner_height = chunks[2].height as usize;
        let total = module.compose_logs.len();
        let scroll = if module.compose_log_follow {
            total.saturating_sub(inner_height) as u16
        } else {
            module
                .compose_log_scroll
                .min(total.saturating_sub(1) as u16)
        };
        let lines: Vec<Line> = module
            .compose_logs
            .iter()
            .map(|l| Line::from(l.as_str()))
            .collect();
        frame.render_widget(Paragraph::new(lines).scroll((scroll, 0)), chunks[2]);
    }

    let footer = Line::from(vec![
        Span::styled(
            if module.compose_log_follow {
                " F "
            } else {
                "   "
            },
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            ":Follow (Space F)  ",
            Style::default().fg(theme::fg_muted()),
        ),
        Span::styled("j/k", Style::default().fg(theme::magenta())),
        Span::styled(":Scroll  ", Style::default().fg(theme::fg_muted())),
        Span::styled("Space C", Style::default().fg(theme::magenta())),
        Span::styled(":Clear", Style::default().fg(theme::fg_muted())),
    ]);
    frame.render_widget(footer, chunks[3]);
}
