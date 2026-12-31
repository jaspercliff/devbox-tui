use super::*;
use crate::click::{self, Click};
use std::path::PathBuf;
use unicode_width::UnicodeWidthStr;

const COMPOSE_ACTION_BUTTONS: &[(&str, u16)] = &[
    ("Up ", MODAL_UP),
    ("Down ", MODAL_DOWN),
    ("Restart ", MODAL_RESTART),
    ("Logs ", MODAL_LOGS),
    ("Edit ", MODAL_EDIT),
];
const LABEL_CONFIG: &str = "Config";
const CONFIG_EMPTY: &str = "-";
const CONFIG_SEPARATOR: &str = ", ";
/// Line offset of the Config row inside the compose summary block
/// (Project / Services / Workdir / Config).
const CONFIG_LINE_OFFSET: u16 = 3;
const NO_COMPOSE_PROJECT: &str = "No compose project selected.";
const NO_COMPOSE_LOGS: &str = "No compose logs.";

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
            Paragraph::new(NO_COMPOSE_PROJECT)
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

    let inner_area = theme::panel_block(active).inner(area);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner_area);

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
    let config_line = compose_config_line(&project.config_files);
    let summary = vec![
        kv_line("Project", &project.name),
        kv_line("Services", &services),
        kv_line("Workdir", &workdir),
        config_line,
    ];
    frame.render_widget(Paragraph::new(summary), chunks[0]);
    register_config_clicks(&project.config_files, chunks[0]);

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
        x = x.saturating_add(width);
    }
    let buttons: Vec<Span<'static>> = COMPOSE_ACTION_BUTTONS
        .iter()
        .map(|(label, _)| {
            Span::styled(
                (*label).to_string(),
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            )
        })
        .collect();
    frame.render_widget(Paragraph::new(Line::from(buttons)), chunks[1]);

    if module.compose_logs.is_empty() {
        frame.render_widget(
            Paragraph::new(NO_COMPOSE_LOGS).style(Style::default().fg(theme::fg_muted())),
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
}

/// Summary row for the compose project's config files. Each path is styled as
/// an underlined link; clicking one opens it in the external editor.
fn compose_config_line(config_files: &[PathBuf]) -> Line<'static> {
    let mut spans = vec![kv_label(LABEL_CONFIG)];
    if config_files.is_empty() {
        spans.push(Span::raw(CONFIG_EMPTY));
        return Line::from(spans);
    }
    for (idx, path) in config_files.iter().enumerate() {
        if idx > 0 {
            spans.push(Span::raw(CONFIG_SEPARATOR));
        }
        spans.push(Span::styled(
            path.display().to_string(),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        ));
    }
    Line::from(spans)
}

/// Register one click hit region per visible config path inside `area`.
fn register_config_clicks(config_files: &[PathBuf], area: Rect) {
    if config_files.is_empty() || area.height <= CONFIG_LINE_OFFSET {
        return;
    }
    let right = area.x.saturating_add(area.width);
    let label = format!("{LABEL_CONFIG:<10}: ");
    let mut x = area
        .x
        .saturating_add(UnicodeWidthStr::width(label.as_str()) as u16);
    let y = area.y.saturating_add(CONFIG_LINE_OFFSET);
    for (idx, path) in config_files.iter().enumerate() {
        if idx > 0 {
            x = x.saturating_add(UnicodeWidthStr::width(CONFIG_SEPARATOR) as u16);
        }
        let text = path.display().to_string();
        let cols = UnicodeWidthStr::width(text.as_str()) as u16;
        let visible = cols.min(right.saturating_sub(x));
        if visible > 0 {
            click::add(
                Rect {
                    x,
                    y,
                    width: visible,
                    height: 1,
                },
                Click::Module(COMPOSE_CONFIG, idx as u16, 0),
            );
        }
        x = x.saturating_add(cols);
    }
}
