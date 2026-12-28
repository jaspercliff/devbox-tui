use super::*;
use crate::click::{self, Click};

const DOC_PANE_MIN_INNER_WIDTH: u16 = 60;
const DOC_LEFT_PERCENT: u16 = 70;
const DOC_RIGHT_PERCENT: u16 = 30;
const SEND_LABEL: &str = " ▶ Send ";
const SENDING_LABEL: &str = " ⏳ Sending ";
const URL_TITLE_EDITING: &str = " · Editing ";
const URL_TITLE_PAD: &str = " ";

pub(crate) fn render_url_bar(module: &HttpModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 1, 0));
    let active = module.focus == HttpFocus::UrlBar;

    let m_color = method_color(module.current.method);
    let is_editing = module.input_mode == InputMode::EditingUrl;
    let url_display = if is_editing {
        format!("{}▏", module.current.url)
    } else {
        module.current.url.clone()
    };

    let send_label = if module.is_sending {
        Span::styled(
            SENDING_LABEL,
            Style::default()
                .fg(theme::bg())
                .bg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            SEND_LABEL,
            Style::default()
                .fg(theme::bg())
                .bg(theme::green())
                .add_modifier(Modifier::BOLD),
        )
    };

    let inner = theme::rounded_block().inner(area);
    let send_x = inner.x.saturating_add(
        (1 + format!(" {} ", module.current.method.as_str())
            .chars()
            .count()
            + 1
            + format!(" {} ", module.active_env_name()).chars().count()
            + 1
            + url_display.chars().count()
            + 3) as u16,
    );
    // Double-clicking the URL field starts editing it; Send wins on its button.
    click::add(inner, Click::Module(URL_EDIT, 0, 0));
    click::add(
        Rect {
            x: send_x,
            y: inner.y,
            width: send_label.content.chars().count() as u16,
            height: 1,
        },
        Click::Module(SEND, 0, 0),
    );

    let line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            format!(" {} ", module.current.method.as_str()),
            Style::default()
                .fg(theme::bg())
                .bg(m_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            format!(" {} ", module.active_env_name()),
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            url_display,
            Style::default()
                .fg(if is_editing {
                    theme::yellow()
                } else {
                    theme::fg()
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        send_label,
    ]);

    let title = if is_editing {
        format!("{URL_TITLE_PAD}{}{URL_TITLE_EDITING}", module.current.name)
    } else {
        format!("{URL_TITLE_PAD}{}{URL_TITLE_PAD}", module.current.name)
    };

    let dir_label = format!(" 📁 {} ", module.current_working_dir(48));
    let p = Paragraph::new(line).block(
        theme::rounded_block()
            .border_style(theme::border_style(active))
            .title(Span::styled(
                title,
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ))
            .title_bottom(
                Line::from(Span::styled(
                    dir_label,
                    Style::default().fg(theme::fg_muted()),
                ))
                .right_aligned(),
            ),
    );

    frame.render_widget(p, area);
}

pub(crate) fn render_request_pane(module: &mut HttpModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(PANE, 2, 0));
    let active = module.focus == HttpFocus::Request;

    let tabs = [
        (
            RequestTab::Params,
            format!("Params ({})", module.current.params.len()),
        ),
        (
            RequestTab::Headers,
            format!("Headers ({})", module.current.headers.len()),
        ),
        (RequestTab::Body, "Body".to_string()),
        (RequestTab::Auth, "Auth".to_string()),
    ];

    let title_spans: Vec<Span> = tabs
        .iter()
        .enumerate()
        .flat_map(|(i, (tab, label))| {
            let mut v = vec![pill(label.clone(), *tab == module.request_tab)];
            if i + 1 < tabs.len() {
                v.push(Span::raw(" "));
            }
            v
        })
        .collect();

    let mut title_vec = vec![Span::raw(" ")];
    title_vec.extend(title_spans);
    let mut tx = area.x.saturating_add(2);
    for (idx, (_, label)) in tabs.iter().enumerate() {
        let width = label.len() as u16 + 2;
        click::add(
            Rect {
                x: tx,
                y: area.y,
                width,
                height: 1,
            },
            Click::Module(REQUEST_TAB, idx as u16, 0),
        );
        tx = tx.saturating_add(width + 1);
    }
    let block = theme::panel_block(active).title(Line::from(title_vec));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Request builder (left) + request `doc` pane (right).
    let content_area = if inner.width >= DOC_PANE_MIN_INNER_WIDTH {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(DOC_LEFT_PERCENT),
                Constraint::Percentage(DOC_RIGHT_PERCENT),
            ])
            .split(inner);
        render_doc_pane(module, frame, chunks[1]);
        chunks[0]
    } else {
        inner
    };

    match module.request_tab {
        RequestTab::Params => {
            render_kv_editor(
                frame,
                content_area,
                &module.current.params,
                module.param_idx,
                &module.input_mode,
                true,
            );
        }
        RequestTab::Headers => {
            render_kv_editor(
                frame,
                content_area,
                &module.current.headers,
                module.header_idx,
                &module.input_mode,
                false,
            );
        }
        RequestTab::Body => {
            let body_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1), Constraint::Min(1)])
                .split(content_area);

            let mut title_spans = vec![Span::raw(" ")];
            let mut tx = body_chunks[0].x.saturating_add(1);
            for (idx, body_type) in BodyType::ALL.iter().enumerate() {
                let label = body_type.label();
                if idx > 0 {
                    title_spans.push(Span::raw(" "));
                    tx = tx.saturating_add(1);
                }
                let width = label.chars().count() as u16 + 2;
                title_spans.push(pill(
                    label.to_string(),
                    module.current.body_type == *body_type,
                ));
                click::add(
                    Rect {
                        x: tx,
                        y: body_chunks[0].y,
                        width,
                        height: 1,
                    },
                    Click::Module(BODY_TYPE, idx as u16, 0),
                );
                tx = tx.saturating_add(width);
            }
            frame.render_widget(Paragraph::new(Line::from(title_spans)), body_chunks[0]);

            match module.current.body_type {
                BodyType::FormUrlEncoded | BodyType::MultipartForm => {
                    render_form_editor(
                        frame,
                        body_chunks[1],
                        &module.current.form_fields,
                        module.form_idx,
                        &module.input_mode,
                    );
                }
                BodyType::None => {
                    frame.render_widget(Paragraph::new(""), body_chunks[1]);
                }
                _ => {
                    module.body_editor.set_block(Block::default());
                    module.body_editor.set_cursor_line_style(Style::default());
                    click::add(body_chunks[1], Click::Module(URL_EDIT, 1, 0));
                    frame.render_widget(&module.body_editor, body_chunks[1]);
                }
            }
        }
        RequestTab::Auth => {
            render_auth_pane(module, frame, content_area);
        }
    }
}

pub(crate) fn render_kv_editor(
    frame: &mut Frame,
    area: Rect,
    items: &[KeyValuePair],
    selected_idx: usize,
    input_mode: &InputMode,
    is_params: bool,
) {
    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  ✦ 还没有条目",
                    Style::default()
                        .fg(theme::fg_muted())
                        .add_modifier(Modifier::ITALIC),
                )),
            ]),
            area,
        );
        return;
    }

    let rows: Vec<Row> = items
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (check, check_color) = if !p.disabled {
                ("[✓]", theme::green())
            } else {
                ("[ ]", theme::fg_muted())
            };
            let (mut k, mut v) = (p.key.clone(), p.value.clone());

            if let InputMode::EditingKv {
                is_params: ep,
                index,
                editing_value,
                buffer,
            } = input_mode
                && *ep == is_params
                && *index == i
            {
                if *editing_value {
                    v = format!("{buffer}▏");
                } else {
                    k = format!("{buffer}▏");
                }
            }

            let style = if i == selected_idx {
                theme::highlight_row_style()
            } else {
                Style::default()
            };

            Row::new(vec![
                Cell::from(Span::styled(
                    check,
                    Style::default()
                        .fg(check_color)
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(k, Style::default().fg(theme::cyan()))),
                Cell::from(Span::styled(v, Style::default().fg(theme::fg()))),
            ])
            .style(style)
        })
        .collect();

    let editor = if is_params { 0u16 } else { 1u16 };
    let rows_area = area;
    // The Table renders a header row first, then data rows of height 1.
    let data_y = rows_area.y.saturating_add(1);
    let data_h = rows_area.height.saturating_sub(1) as usize;
    let start = if data_h == 0 {
        items.len()
    } else if selected_idx >= data_h {
        selected_idx + 1 - data_h
    } else {
        0
    };
    for (offset, i) in (start..items.len()).take(data_h).enumerate() {
        click::add(
            Rect {
                x: rows_area.x,
                y: data_y.saturating_add(offset as u16),
                width: rows_area.width,
                height: 1,
            },
            Click::Module(KV_ROW, i.min(u16::MAX as usize) as u16, editor),
        );
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(5),
            Constraint::Percentage(40),
            Constraint::Percentage(55),
        ],
    )
    .header(
        Row::new(vec!["On", "Key", "Value"]).style(
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
    );

    frame.render_widget(table, area);
}

pub(crate) fn render_form_editor(
    frame: &mut Frame,
    area: Rect,
    fields: &[FormField],
    selected_idx: usize,
    input_mode: &InputMode,
) {
    if fields.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  ✦ 还没有表单字段",
                    Style::default()
                        .fg(theme::fg_muted())
                        .add_modifier(Modifier::ITALIC),
                )),
            ]),
            area,
        );
        return;
    }

    let rows: Vec<Row> = fields
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let (check, check_color) = if !f.disabled {
                ("[✓]", theme::green())
            } else {
                ("[ ]", theme::fg_muted())
            };
            let type_label = if f.is_file { "File" } else { "Text" };
            let type_color = if f.is_file {
                theme::magenta()
            } else {
                theme::cyan()
            };
            let (mut k, mut v) = (f.key.clone(), f.value.clone());
            if let InputMode::EditingFormField {
                index,
                editing_value,
                buffer,
            } = input_mode
                && *index == i
            {
                if *editing_value {
                    v = format!("{buffer}▏");
                } else {
                    k = format!("{buffer}▏");
                }
            }
            let style = if i == selected_idx {
                theme::highlight_row_style()
            } else {
                Style::default()
            };
            Row::new(vec![
                Cell::from(Span::styled(
                    check,
                    Style::default()
                        .fg(check_color)
                        .add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    type_label,
                    Style::default().fg(type_color).add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(k, Style::default().fg(theme::cyan()))),
                Cell::from(Span::styled(v, Style::default().fg(theme::fg()))),
            ])
            .style(style)
        })
        .collect();

    // Form table: header + data rows of height 1 (no scroll offset in render).
    let data_y = area.y.saturating_add(1);
    let data_h = area.height.saturating_sub(1) as usize;
    for (i, _) in fields.iter().enumerate().take(data_h) {
        click::add(
            Rect {
                x: area.x,
                y: data_y.saturating_add(i as u16),
                width: area.width,
                height: 1,
            },
            Click::Module(KV_ROW, i.min(u16::MAX as usize) as u16, 2),
        );
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(5),
            Constraint::Length(6),
            Constraint::Percentage(32),
            Constraint::Percentage(57),
        ],
    )
    .header(
        Row::new(vec!["On", "Type", "Key", "Value / File Path"]).style(
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
    );
    frame.render_widget(table, area);
}

pub(crate) fn render_auth_pane(module: &HttpModule, frame: &mut Frame, area: Rect) {
    let label = Style::default()
        .fg(theme::yellow())
        .add_modifier(Modifier::BOLD);
    let mut lines: Vec<Line> = Vec::new();

    match &module.current.auth {
        AuthConfig::None | AuthConfig::Inherit => {
            lines.push(Line::from(vec![
                Span::styled(" Type: ", label),
                Span::styled(
                    format!(" {} ", module.current.auth.label()),
                    Style::default()
                        .bg(theme::bg_highlight())
                        .fg(theme::fg_muted())
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        }
        AuthConfig::Bearer { token } => {
            let display = match &module.input_mode {
                InputMode::EditingAuth { buffer, .. } => format!("{buffer}▏"),
                _ => token.clone(),
            };
            lines.push(Line::from(vec![
                Span::styled(" Type : ", label),
                Span::styled(
                    " Bearer Token ",
                    Style::default()
                        .bg(theme::green())
                        .fg(theme::bg())
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::styled(" Token: ", label),
                Span::styled(display, Style::default().fg(theme::fg())),
            ]));
        }
        AuthConfig::Basic { username, password } => {
            let (u_disp, p_disp) = match &module.input_mode {
                InputMode::EditingAuth { field_idx, buffer } => {
                    if *field_idx == 0 {
                        (format!("{buffer}▏"), "*".repeat(password.len()))
                    } else {
                        (username.clone(), format!("{buffer}▏"))
                    }
                }
                _ => (username.clone(), "*".repeat(password.len())),
            };
            lines.push(Line::from(vec![
                Span::styled(" Type    : ", label),
                Span::styled(
                    " Basic Auth ",
                    Style::default()
                        .bg(theme::blue())
                        .fg(theme::bg())
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::styled(" Username: ", label),
                Span::styled(u_disp, Style::default().fg(theme::fg())),
            ]));
            lines.push(Line::from(vec![
                Span::styled(" Password: ", label),
                Span::styled(p_disp, Style::default().fg(theme::fg())),
            ]));
        }
        AuthConfig::ApiKey {
            key,
            value,
            placement,
        } => {
            let (k_disp, v_disp, p_disp) = match &module.input_mode {
                InputMode::EditingAuth { field_idx, buffer } => match field_idx {
                    0 => (format!("{buffer}▏"), value.clone(), placement.clone()),
                    1 => (key.clone(), format!("{buffer}▏"), placement.clone()),
                    _ => (key.clone(), value.clone(), format!("{buffer}▏")),
                },
                _ => (key.clone(), value.clone(), placement.clone()),
            };
            lines.push(Line::from(vec![
                Span::styled(" Type     : ", label),
                Span::styled(
                    " API Key ",
                    Style::default()
                        .bg(theme::cyan())
                        .fg(theme::bg())
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::styled(" Key      : ", label),
                Span::styled(k_disp, Style::default().fg(theme::fg())),
            ]));
            lines.push(Line::from(vec![
                Span::styled(" Value    : ", label),
                Span::styled(v_disp, Style::default().fg(theme::fg())),
            ]));
            lines.push(Line::from(vec![
                Span::styled(" Placement: ", label),
                Span::styled(p_disp, Style::default().fg(theme::fg())),
            ]));
        }
    }

    frame.render_widget(Paragraph::new(lines), area);
}
