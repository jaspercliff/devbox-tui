use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Cell, Clear, Gauge, Paragraph, Row, Sparkline, Table,
        TableState, Wrap,
    },
};

use super::click_kind::*;
use super::{
    CONTAINER_STATE_PAUSED, CONTAINER_STATE_RESTARTING, ConfirmTarget, ConnectionSpec,
    ContainerTreeRow, DetailTab, DockerModal, DockerModule, DockerSubTab, FileBrowserState,
    FocusPane, TREE_CHILD_PREFIX, TREE_GROUP_COLLAPSED, TREE_GROUP_EXPANDED, TREE_GROUP_TITLE,
    TREE_ROOT_PREFIX, TREE_STATE_FULL, TREE_STATE_NONE, TREE_STATE_PARTIAL, TREE_STATE_RESTARTING,
};
use crate::click::{self, Click};
use crate::{modules::docker::client::format_bytes_adaptive, theme};
mod compose;
mod detail;
mod modals;
mod tables;
#[cfg(test)]
mod tests;

use compose::*;
use detail::*;
use modals::*;
use tables::*;

pub fn render_docker(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Sub-tab + status + filter bar
            Constraint::Min(0),    // Main view
        ])
        .split(area);

    render_sub_header(module, frame, chunks[0]);

    match module.sub_tab {
        DockerSubTab::Containers | DockerSubTab::Images => {
            let body_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
                .split(chunks[1]);
            match module.sub_tab {
                DockerSubTab::Containers => {
                    render_containers_table(module, frame, body_chunks[0]);
                    render_detail_pane(module, frame, body_chunks[1]);
                }
                _ => {
                    render_images_table(module, frame, body_chunks[0]);
                    render_image_detail(module, frame, body_chunks[1]);
                }
            }
        }
        DockerSubTab::Networks => render_networks_table(module, frame, chunks[1]),
        DockerSubTab::Volumes => render_volumes_table(module, frame, chunks[1]),
        DockerSubTab::Compose => {
            let body_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
                .split(chunks[1]);
            render_compose_projects_table(module, frame, body_chunks[0]);
            render_compose_detail(module, frame, body_chunks[1]);
        }
    }

    if let Some(target) = &module.confirm_modal {
        render_confirm_modal(module, frame, area, target);
    }

    render_modal(module, frame, area);

    if let Some(viewer) = &module.ai_viewer {
        viewer.render(frame, area);
    }
}

pub(super) fn header_pill(label: String, active: bool) -> Span<'static> {
    Span::styled(format!(" {label} "), theme::pill_style(active))
}

pub(super) fn render_sub_header(module: &DockerModule, frame: &mut Frame, area: Rect) {
    let sep = Span::styled(" │ ", Style::default().fg(theme::border_inactive()));

    let running = module
        .containers
        .iter()
        .filter(|c| c.state.eq_ignore_ascii_case("running"))
        .count();

    let status_span = if module.connected {
        Span::styled(
            "● Connected",
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            "○ Disconnected (r)",
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        )
    };

    // Sub-tab pills are clickable; positions mirror the spans below.
    let mut x = area.x.saturating_add(1);
    for (idx, label_len) in [
        format!("Containers {} ▶{running}", module.containers.len()).len(),
        format!("Images {}", module.images.len()).len(),
        format!("Networks {}", module.networks.len()).len(),
        format!("Volumes {}", module.volumes.len()).len(),
        format!("Compose {}", module.compose_projects().len()).len(),
    ]
    .into_iter()
    .enumerate()
    {
        // " " + pill(" {label} ") + " "
        let seg = label_len as u16 + 4;
        click::add(
            Rect {
                x,
                y: area.y,
                width: seg,
                height: area.height,
            },
            Click::Module(SUB_TAB, idx as u16, 0),
        );
        x = x.saturating_add(seg);
    }

    let mut spans = vec![
        Span::raw(" "),
        header_pill(
            format!("Containers {} ▶{running}", module.containers.len()),
            module.sub_tab == DockerSubTab::Containers,
        ),
        Span::raw(" "),
        header_pill(
            format!("Images {}", module.images.len()),
            module.sub_tab == DockerSubTab::Images,
        ),
        Span::raw(" "),
        header_pill(
            format!("Networks {}", module.networks.len()),
            module.sub_tab == DockerSubTab::Networks,
        ),
        Span::raw(" "),
        header_pill(
            format!("Volumes {}", module.volumes.len()),
            module.sub_tab == DockerSubTab::Volumes,
        ),
        Span::raw(" "),
        header_pill(
            format!("Compose {}", module.compose_projects().len()),
            module.sub_tab == DockerSubTab::Compose,
        ),
        sep.clone(),
        status_span,
    ];

    spans.push(sep.clone());
    spans.push(Span::styled(
        format!(" ◈ {} ", module.active_connection),
        Style::default()
            .fg(theme::magenta())
            .add_modifier(Modifier::BOLD),
    ));

    if module.group_by_compose && module.sub_tab == DockerSubTab::Containers {
        spans.push(sep.clone());
        spans.push(Span::styled(
            format!(" ▦ Compose {} ", module.compose_project_count()),
            Style::default()
                .bg(theme::cyan())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }

    if module.filter_mode || !module.filter_text.is_empty() {
        spans.push(sep.clone());
        spans.push(Span::styled(
            " / ",
            Style::default()
                .fg(theme::orange())
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(
                "{}{}",
                module.filter_text,
                if module.filter_mode { "▏" } else { "" }
            ),
            Style::default()
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ));
    }

    if let Some(status) = &module.pull_status {
        spans.push(sep);
        spans.push(Span::styled(
            format!("⇣ {}", truncate_chars(status, 36)),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    }

    let block = theme::rounded_block().border_style(Style::default().fg(theme::border_inactive()));
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}
