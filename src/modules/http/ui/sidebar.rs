use super::*;
use crate::click::{self, Click};

pub(crate) fn render_sidebar(module: &mut HttpModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 0, 0));
    // Title pills on the top border.
    let mut px = area.x.saturating_add(2);
    let coll_w = "Collections".len() as u16 + 2;
    click::add(
        Rect {
            x: px,
            y: area.y,
            width: coll_w,
            height: 1,
        },
        Click::Module(SIDEBAR_TAB, 0, 0),
    );
    px = px.saturating_add(coll_w + 1);
    let hist_w = format!("History {}", module.history.len()).len() as u16 + 2;
    click::add(
        Rect {
            x: px,
            y: area.y,
            width: hist_w,
            height: 1,
        },
        Click::Module(SIDEBAR_TAB, 1, 0),
    );

    let active = module.focus == HttpFocus::Sidebar;
    let show_hint = active && area.height > 4;
    let list_area = if show_hint {
        Rect {
            height: area.height - 1,
            ..area
        }
    } else {
        area
    };

    let mut title = Line::from(vec![
        Span::raw(" "),
        pill(
            "Collections".to_string(),
            module.sidebar_tab == SidebarTab::Collections,
        ),
        Span::raw(" "),
        pill(
            format!("History {}", module.history.len()),
            module.sidebar_tab == SidebarTab::History,
        ),
        Span::raw(" "),
    ]);
    if !module.sidebar_search.is_empty() {
        title.spans.push(Span::styled(
            format!(" ⌕ /{} ", module.sidebar_search),
            Style::default()
                .bg(theme::orange())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }

    match module.sidebar_tab {
        SidebarTab::Collections => {
            let rows = module.collection_rows();
            let items: Vec<ListItem> = if rows.is_empty() {
                vec![ListItem::new(vec![
                    Line::from(""),
                    Line::from(Span::styled(
                        " ✦ 还没有保存的请求",
                        Style::default()
                            .fg(theme::fg_muted())
                            .add_modifier(Modifier::ITALIC),
                    )),
                    Line::from(Span::styled(
                        "   w 保存请求  N 新建目录",
                        Style::default().fg(theme::border_inactive()),
                    )),
                ])]
            } else {
                rows.iter()
                    .map(|row| match row {
                        CollectionRow::Folder {
                            path,
                            depth,
                            count,
                            collapsed,
                        } => {
                            let indent = "  ".repeat(*depth);
                            let name = path.rsplit('/').next().unwrap_or(path.as_str());
                            let arrow = if *collapsed { "▸" } else { "▾" };
                            ListItem::new(Line::from(vec![
                                Span::raw(indent),
                                Span::styled(
                                    format!(" {arrow} "),
                                    Style::default()
                                        .fg(theme::cyan())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!("{name}/"),
                                    Style::default()
                                        .fg(theme::cyan())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!("  {count}"),
                                    Style::default().fg(theme::fg_muted()),
                                ),
                            ]))
                        }
                        CollectionRow::Request { index, depth } => {
                            let Some(req) = module.collections.get(*index) else {
                                return ListItem::new("");
                            };
                            let m_color = method_color(req.method);
                            let indent = "  ".repeat(*depth);
                            ListItem::new(Line::from(vec![
                                Span::raw(indent),
                                Span::styled(
                                    format!(" {} ", req.method.as_str()),
                                    Style::default()
                                        .bg(m_color)
                                        .fg(theme::bg())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!(" {}", req.name),
                                    Style::default().fg(theme::fg()),
                                ),
                            ]))
                        }
                    })
                    .collect()
            };

            let inner = theme::panel_block(true).inner(list_area);
            for idx in 0..rows.len() {
                let y = inner.y.saturating_add(idx as u16);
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
                    Click::Module(SIDEBAR_ROW, idx.min(u16::MAX as usize) as u16, 0),
                );
            }

            let list = List::new(items)
                .block(theme::panel_block(active).title(title))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, list_area, &mut module.sidebar_state);
        }
        SidebarTab::History => {
            let items: Vec<ListItem> = if module.history.is_empty() {
                vec![ListItem::new(vec![
                    Line::from(""),
                    Line::from(Span::styled(
                        " ✦ 还没有请求记录",
                        Style::default()
                            .fg(theme::fg_muted())
                            .add_modifier(Modifier::ITALIC),
                    )),
                    Line::from(Span::styled(
                        "   发送请求后会出现在这里",
                        Style::default().fg(theme::border_inactive()),
                    )),
                ])]
            } else {
                module
                    .filtered_history_indices()
                    .into_iter()
                    .filter_map(|idx| module.history.get(idx))
                    .map(|h| {
                        let m_color = method_color(h.spec.method);
                        let status_span = match h.status {
                            Some(code) => {
                                let c = match code {
                                    200..=299 => theme::green(),
                                    300..=399 => theme::cyan(),
                                    400..=499 => theme::yellow(),
                                    _ => theme::red(),
                                };
                                Span::styled(
                                    format!(" {code} "),
                                    Style::default()
                                        .bg(c)
                                        .fg(theme::bg())
                                        .add_modifier(Modifier::BOLD),
                                )
                            }
                            None => Span::styled(
                                " ERR ",
                                Style::default()
                                    .bg(theme::red())
                                    .fg(theme::bg())
                                    .add_modifier(Modifier::BOLD),
                            ),
                        };
                        let duration_span = match h.duration_ms {
                            Some(ms) => {
                                Span::styled(format!("{ms}ms "), Style::default().fg(theme::cyan()))
                            }
                            None => Span::styled("- ", Style::default().fg(theme::fg_muted())),
                        };
                        ListItem::new(vec![
                            Line::from(vec![
                                Span::styled(
                                    format!(" {} ", h.spec.method.as_str()),
                                    Style::default()
                                        .bg(m_color)
                                        .fg(theme::bg())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::raw(" "),
                                status_span,
                                Span::raw(" "),
                                duration_span,
                            ]),
                            Line::from({
                                let mut spans = vec![Span::styled(
                                    format!(" {}", h.timestamp),
                                    Style::default().fg(theme::fg_muted()),
                                )];
                                if module.workspace.aggregated
                                    && let Some(collection) = h.collection.as_deref()
                                    && !collection.is_empty()
                                {
                                    spans.push(Span::styled(
                                        format!(" [{collection}]"),
                                        Style::default().fg(theme::cyan()),
                                    ));
                                }
                                spans.push(Span::styled(
                                    format!(
                                        " {}",
                                        h.spec
                                            .url
                                            .trim_start_matches("https://")
                                            .trim_start_matches("http://")
                                    ),
                                    Style::default().fg(theme::fg()),
                                ));
                                spans
                            }),
                        ])
                    })
                    .collect()
            };

            if !module.history.is_empty() {
                let inner = theme::panel_block(true).inner(list_area);
                let mut y = inner.y;
                for (idx, item) in items.iter().enumerate() {
                    let height = item
                        .height()
                        .min(inner.height.saturating_sub(y.saturating_sub(inner.y)) as usize)
                        as u16;
                    if height == 0 {
                        break;
                    }
                    click::add(
                        Rect {
                            x: area.x,
                            y,
                            width: area.width,
                            height,
                        },
                        Click::Module(SIDEBAR_ROW, idx.min(u16::MAX as usize) as u16, 0),
                    );
                    y = y.saturating_add(height);
                }
            }

            let list = List::new(items)
                .block(theme::panel_block(active).title(title))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, list_area, &mut module.history_state);
        }
    }

    if show_hint {
        let hint = match module.sidebar_tab {
            SidebarTab::Collections => " /:Filter a:New A:Dir Space w:Save dd/x:Del ↵:Open",
            SidebarTab::History => " /:Filter  dd/x:Del  Enter:Load  Space s:Send",
        };
        let hint_area = Rect {
            y: area.y + area.height - 1,
            height: 1,
            ..area
        };
        frame.render_widget(
            Paragraph::new(Span::styled(hint, Style::default().fg(theme::fg_muted()))),
            hint_area,
        );
    }
}
