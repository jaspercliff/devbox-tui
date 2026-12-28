use super::*;
use crate::click::{self, Click};
use crate::modules::docker::client::CONTAINER_STATE_RUNNING;

/// The name cell carries the tree prefix and the state label, so it needs
/// more space than the remaining columns.
const NAME_COLUMN_WEIGHT: u16 = 4;
const OTHER_COLUMN_WEIGHT: u16 = 2;
const NO_CONTAINERS: &str = "No containers found.";
const NO_IMAGES: &str = "No images.";
const NO_NETWORKS: &str = "No networks found.";
const NO_VOLUMES: &str = "No volumes found.";

fn state_dot(state: &str) -> (&'static str, Color) {
    if state.eq_ignore_ascii_case(CONTAINER_STATE_RUNNING) {
        (TREE_STATE_FULL, theme::green())
    } else if state.eq_ignore_ascii_case(CONTAINER_STATE_PAUSED) {
        (TREE_STATE_PARTIAL, theme::yellow())
    } else if state.eq_ignore_ascii_case(CONTAINER_STATE_RESTARTING) {
        (TREE_STATE_RESTARTING, theme::cyan())
    } else {
        (TREE_STATE_NONE, theme::red())
    }
}

/// Name cell with the state marker and label directly in front of the name.
/// Keeping the state inside the name cell avoids a detached "State" column
/// that does not line up with the compose tree indentation.
fn state_name_cell(name: &str, state: &str, tree_prefix: &str) -> Cell<'static> {
    let (dot, color) = state_dot(state);
    Cell::from(Line::from(vec![
        Span::raw(tree_prefix.to_string()),
        Span::styled(
            format!("{dot} {state} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(name.to_string(), Style::default().fg(theme::fg())),
    ]))
}

/// Register hit regions for a table pane: background focuses the list, header
/// and each visible data row map to their row index.
pub(super) fn register_table_hits(area: Rect, row_count: usize) {
    click::add(area, Click::Module(PANE, 0, 0));
    let inner = theme::panel_block(true).inner(area);
    click::add(
        Rect {
            x: area.x,
            y: inner.y,
            width: area.width,
            height: 1,
        },
        Click::Module(PANE, 0, 0),
    );
    for idx in 0..row_count.min(u16::MAX as usize) {
        let y = inner.y.saturating_add(1 + idx as u16);
        if y >= inner.y.saturating_add(inner.height) {
            break;
        }
        click::add(
            Rect {
                x: area.x,
                y,
                width: area.width,
                height: 1,
            },
            Click::Module(ROW, idx as u16, 0),
        );
    }
}

pub(super) fn table_header(cells: Vec<&'static str>) -> Row<'static> {
    Row::new(cells.into_iter().map(Cell::from).collect::<Vec<_>>()).style(
        Style::default()
            .fg(theme::yellow())
            .add_modifier(Modifier::BOLD),
    )
}

pub(super) fn panel_title(
    icon: &str,
    label: &str,
    color: Color,
    count: usize,
    extra: Option<&str>,
) -> Line<'static> {
    let mut spans = vec![
        Span::styled(
            format!(" {icon} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{label} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("· {count} "),
            Style::default().fg(theme::fg_muted()),
        ),
    ];
    if let Some(extra) = extra {
        spans.push(Span::styled(
            format!(" {extra} "),
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw(" "));
    }
    Line::from(spans)
}

pub(super) fn render_containers_table(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == FocusPane::List;
    let grouped = module.group_by_compose;

    let filtered = module.filtered_containers();
    let tree_rows = module.container_tree_rows();
    let visible_count = if grouped {
        tree_rows.len()
    } else {
        filtered.len()
    };
    register_table_hits(area, visible_count);
    let rows: Vec<Row> = if grouped {
        tree_rows
            .iter()
            .map(|row| match row {
                ContainerTreeRow::Group {
                    name,
                    running,
                    total,
                    collapsed,
                } => {
                    let (dot, color) = if *total > 0 && *running == *total {
                        (TREE_STATE_FULL, theme::green())
                    } else if *running > 0 {
                        (TREE_STATE_PARTIAL, theme::yellow())
                    } else {
                        (TREE_STATE_NONE, theme::red())
                    };
                    let marker = if *collapsed {
                        TREE_GROUP_COLLAPSED
                    } else {
                        TREE_GROUP_EXPANDED
                    };
                    Row::new(vec![
                        Cell::from(Line::from(vec![
                            Span::styled(
                                format!("{dot} "),
                                Style::default().fg(color).add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(
                                format!("{marker} {name} ({running}/{total})"),
                                Style::default()
                                    .fg(theme::cyan())
                                    .add_modifier(Modifier::BOLD),
                            ),
                        ])),
                        Cell::from(""),
                        Cell::from(""),
                        Cell::from(""),
                    ])
                }
                ContainerTreeRow::Container(index) => {
                    let c = &filtered[*index];
                    Row::new(vec![
                        state_name_cell(&c.name, &c.state, TREE_CHILD_PREFIX),
                        Cell::from(Span::styled(
                            c.image.clone(),
                            Style::default().fg(theme::fg_muted()),
                        )),
                        Cell::from(Span::styled(
                            c.compose_project.clone().unwrap_or_default(),
                            Style::default().fg(theme::cyan()),
                        )),
                        Cell::from(Span::styled(
                            c.ports.clone(),
                            Style::default().fg(theme::fg_muted()),
                        )),
                    ])
                }
            })
            .collect()
    } else {
        filtered
            .iter()
            .map(|c| {
                Row::new(vec![
                    state_name_cell(&c.name, &c.state, TREE_ROOT_PREFIX),
                    Cell::from(Span::styled(
                        c.image.clone(),
                        Style::default().fg(theme::fg_muted()),
                    )),
                    Cell::from(Span::styled(
                        c.status.clone(),
                        Style::default().fg(theme::fg_muted()),
                    )),
                    Cell::from(Span::styled(
                        c.ports.clone(),
                        Style::default().fg(theme::fg_muted()),
                    )),
                ])
            })
            .collect()
    };

    let mut headers = vec!["Name", "Image"];
    if grouped {
        headers.push("Project");
    } else {
        headers.push("Status");
    }
    headers.push("Ports");

    let mut widths = vec![
        Constraint::Fill(NAME_COLUMN_WEIGHT),
        Constraint::Fill(OTHER_COLUMN_WEIGHT),
    ];
    if grouped {
        widths.push(Constraint::Length(13));
    } else {
        widths.push(Constraint::Fill(OTHER_COLUMN_WEIGHT));
    }
    widths.push(Constraint::Fill(OTHER_COLUMN_WEIGHT));

    let extra = if grouped {
        Some(TREE_GROUP_TITLE)
    } else {
        None
    };
    let block = theme::panel_block(active).title(panel_title(
        "▣",
        "Containers",
        theme::blue(),
        filtered.len(),
        extra,
    ));

    if visible_count == 0 {
        let hint = if module.containers.is_empty() {
            NO_CONTAINERS
        } else {
            "No containers match the current filter."
        };
        let p = Paragraph::new(hint)
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        module.container_table_state.select(None);
        frame.render_widget(p, area);
        return;
    }

    let table = Table::new(rows, widths)
        .header(table_header(headers))
        .block(block)
        .row_highlight_style(theme::highlight_row_style());

    frame.render_stateful_widget(table, area, &mut module.container_table_state);
}

pub(super) fn render_compose_projects_table(
    module: &mut DockerModule,
    frame: &mut Frame,
    area: Rect,
) {
    let active = module.focus == FocusPane::List;
    let filtered = module.compose_projects();
    register_table_hits(area, filtered.len());
    let rows: Vec<Row> = filtered
        .iter()
        .map(|p| {
            let running = p.running_count();
            let state = if running == p.containers.len() && running > 0 {
                ("●", theme::green())
            } else if running > 0 {
                ("◐", theme::yellow())
            } else {
                ("○", theme::red())
            };
            Row::new(vec![
                Cell::from(Span::styled(
                    format!("{} {}", state.0, p.name),
                    Style::default().fg(state.1).add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    format!("{running}/{}", p.containers.len()),
                    Style::default().fg(theme::fg()),
                )),
                Cell::from(Span::styled(
                    if p.services.is_empty() {
                        "-".to_string()
                    } else {
                        p.services.join(", ")
                    },
                    Style::default().fg(theme::cyan()),
                )),
                Cell::from(Span::styled(
                    p.working_dir
                        .as_ref()
                        .map(|d| d.display().to_string())
                        .unwrap_or_else(|| "-".to_string()),
                    Style::default().fg(theme::fg_muted()),
                )),
            ])
        })
        .collect();

    let block = theme::panel_block(active).title(panel_title(
        "▦",
        "Compose Projects",
        theme::cyan(),
        filtered.len(),
        Some("u/d/R/l"),
    ));

    if filtered.is_empty() {
        let p = Paragraph::new(
            "No compose projects found (requires com.docker.compose.project label).",
        )
        .style(Style::default().fg(theme::fg_muted()))
        .block(block);
        module.compose_table_state.select(None);
        frame.render_widget(p, area);
        return;
    }

    let table = Table::new(
        rows,
        [
            Constraint::Fill(2),
            Constraint::Length(7),
            Constraint::Fill(2),
            Constraint::Fill(2),
        ],
    )
    .header(table_header(vec!["Project", "Up", "Services", "Workdir"]))
    .block(block)
    .row_highlight_style(theme::highlight_row_style());

    frame.render_stateful_widget(table, area, &mut module.compose_table_state);
}

pub(super) fn render_images_table(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == FocusPane::List;

    let filtered = module.filtered_images();
    register_table_hits(area, filtered.len());
    let rows: Vec<Row> = filtered
        .iter()
        .map(|img| {
            Row::new(vec![
                Cell::from(Span::styled(
                    img.short_id.clone(),
                    Style::default()
                        .fg(theme::cyan())
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    img.repo_tags.clone(),
                    Style::default().fg(theme::fg()),
                )),
                Cell::from(Span::styled(
                    img.size.clone(),
                    Style::default().fg(theme::green()),
                )),
                Cell::from(Span::styled(
                    img.created.clone(),
                    Style::default().fg(theme::fg_muted()),
                )),
            ])
        })
        .collect();

    let block = theme::panel_block(active).title(panel_title(
        "◈",
        "Images",
        theme::magenta(),
        filtered.len(),
        None,
    ));

    if filtered.is_empty() {
        let p = Paragraph::new(NO_IMAGES)
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        module.image_table_state.select(None);
        frame.render_widget(p, area);
        return;
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(12),
            Constraint::Fill(1),
            Constraint::Length(9),
            Constraint::Length(16),
        ],
    )
    .header(table_header(vec![
        "ID",
        "Repository:Tag",
        "Size",
        "Created",
    ]))
    .block(block)
    .row_highlight_style(theme::highlight_row_style());

    frame.render_stateful_widget(table, area, &mut module.image_table_state);
}

pub(super) fn render_networks_table(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == FocusPane::List;
    let filtered = module.filtered_networks();
    register_table_hits(area, filtered.len());
    let rows: Vec<Row> = filtered
        .iter()
        .map(|n| {
            let driver_color = match n.driver.as_str() {
                "bridge" => theme::blue(),
                "host" => theme::orange(),
                "none" => theme::fg_muted(),
                _ => theme::cyan(),
            };
            let name_style = if n.name == "bridge" || n.name == "host" || n.name == "none" {
                Style::default().fg(theme::fg_muted())
            } else {
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD)
            };
            let mut cells = vec![
                Cell::from(Span::styled(n.name.clone(), name_style)),
                Cell::from(Span::styled(
                    n.driver.clone(),
                    Style::default()
                        .fg(driver_color)
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    n.scope.clone(),
                    Style::default().fg(theme::fg_muted()),
                )),
                Cell::from(Span::styled(
                    if n.subnet.is_empty() {
                        "-".to_string()
                    } else {
                        n.subnet.clone()
                    },
                    Style::default().fg(theme::cyan()),
                )),
            ];
            if n.internal {
                cells.push(Cell::from(Span::styled(
                    " internal ",
                    Style::default()
                        .bg(theme::yellow())
                        .fg(theme::bg())
                        .add_modifier(Modifier::BOLD),
                )));
            } else {
                cells.push(Cell::from(""));
            }
            cells.push(Cell::from(Span::styled(
                if n.gateway.is_empty() {
                    "-".to_string()
                } else {
                    n.gateway.clone()
                },
                Style::default().fg(theme::fg_muted()),
            )));
            cells.push(Cell::from(Span::styled(
                n.containers.to_string(),
                Style::default().fg(theme::fg()),
            )));
            cells.push(Cell::from(Span::styled(
                n.short_id.clone(),
                Style::default().fg(theme::fg_muted()),
            )));
            Row::new(cells)
        })
        .collect();

    let block = theme::panel_block(active).title(panel_title(
        "◈",
        "Networks",
        theme::cyan(),
        filtered.len(),
        None,
    ));

    if filtered.is_empty() {
        let p = Paragraph::new(NO_NETWORKS)
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        module.network_table_state.select(None);
        frame.render_widget(p, area);
        return;
    }

    let table = Table::new(
        rows,
        [
            Constraint::Fill(3),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Fill(2),
            Constraint::Length(10),
            Constraint::Length(14),
            Constraint::Length(5),
            Constraint::Length(12),
        ],
    )
    .header(table_header(vec![
        "Name", "Driver", "Scope", "Subnet", "Internal", "Gateway", "Cont", "ID",
    ]))
    .block(block)
    .row_highlight_style(theme::highlight_row_style());

    frame.render_stateful_widget(table, area, &mut module.network_table_state);
}

pub(super) fn render_volumes_table(module: &mut DockerModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == FocusPane::List;
    let filtered = module.filtered_volumes();
    register_table_hits(area, filtered.len());
    let rows: Vec<Row> = filtered
        .iter()
        .map(|v| {
            let driver_color = match v.driver.as_str() {
                "local" => theme::blue(),
                _ => theme::cyan(),
            };
            let ref_style = if v.ref_count > 0 {
                Style::default()
                    .fg(theme::green())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::fg_muted())
            };
            Row::new(vec![
                Cell::from(Span::styled(
                    v.name.clone(),
                    Style::default()
                        .fg(theme::fg())
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    v.driver.clone(),
                    Style::default()
                        .fg(driver_color)
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    v.size.clone(),
                    Style::default().fg(theme::cyan()),
                )),
                Cell::from(Span::styled(v.ref_count.to_string(), ref_style)),
                Cell::from(Span::styled(
                    v.created.clone(),
                    Style::default().fg(theme::fg_muted()),
                )),
                Cell::from(Span::styled(
                    v.mountpoint.clone(),
                    Style::default().fg(theme::fg_muted()),
                )),
            ])
        })
        .collect();

    let block = theme::panel_block(active).title(panel_title(
        "◈",
        "Volumes",
        theme::magenta(),
        filtered.len(),
        None,
    ));

    if filtered.is_empty() {
        let p = Paragraph::new(NO_VOLUMES)
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        module.volume_table_state.select(None);
        frame.render_widget(p, area);
        return;
    }

    let table = Table::new(
        rows,
        [
            Constraint::Fill(3),
            Constraint::Length(8),
            Constraint::Length(9),
            Constraint::Length(5),
            Constraint::Length(16),
            Constraint::Fill(3),
        ],
    )
    .header(table_header(vec![
        "Name",
        "Driver",
        "Size",
        "Refs",
        "Created",
        "Mountpoint",
    ]))
    .block(block)
    .row_highlight_style(theme::highlight_row_style());

    frame.render_stateful_widget(table, area, &mut module.volume_table_state);
}
