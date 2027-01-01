use super::*;

pub(crate) fn render_tag_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    selected: usize,
) {
    let mut tags = vec![SIDEBAR_ALL_KEY.to_string()];
    tags.extend(module.available_tags());
    let height = (tags.len() as u16 + 4).min(area.height.saturating_sub(4));
    let modal_area = centered(area, 40, height.max(6));

    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::blue()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            UI_TAG_FILTER_TITLE,
            Style::default()
                .fg(theme::blue())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);

    let line_height = 1u16;
    let visible = (inner.height.saturating_sub(1) / line_height).max(1) as usize;
    let start = selected
        .saturating_sub(visible - 1)
        .min(tags.len().saturating_sub(visible));
    let rows: Vec<ListItem> = tags
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, tag)| {
            let is_current = match tag.as_str() {
                SIDEBAR_ALL_KEY => module.tag_filter.is_none(),
                other => module.tag_filter.as_deref() == Some(other),
            };
            let label = if i == 0 {
                UI_TAG_ALL_OPTION.to_string()
            } else if is_current {
                format!("  #{tag} ✓")
            } else {
                format!("  #{tag}")
            };
            let style = if i == selected {
                selected_row_style(true)
            } else if is_current {
                Style::default().fg(theme::green())
            } else {
                Style::default().fg(theme::fg())
            };
            ListItem::new(Line::from(Span::styled(label, style)))
        })
        .collect();
    let row_count = rows.len();
    let list = List::new(rows);
    frame.render_widget(list, inner);

    let hint = Line::from(Span::styled(
        UI_HINT_SELECT_APPLY,
        Style::default().fg(theme::fg_muted()),
    ));
    if inner.height > 0 {
        let hint_area = Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };
        click::add(hint_area, Click::Module(CONFIRM, 0, 0));
        for n in 0..row_count {
            let y = inner.y.saturating_add(n as u16);
            if y >= hint_area.y {
                break;
            }
            click::add(
                Rect {
                    x: inner.x,
                    y,
                    width: inner.width,
                    height: 1,
                },
                Click::Module(MODAL_OPTION, (start + n).min(u16::MAX as usize) as u16, 0),
            );
        }
        frame.render_widget(Paragraph::new(hint), hint_area);
    }
}

pub(crate) fn render_reminder_picker(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    selected: usize,
) {
    let item = module.store.items.iter().find(|i| i.id == id);
    let title = item.map(|i| i.title.clone()).unwrap_or_default();
    let current = item.and_then(|i| i.remind_at.clone());
    let current_repeat = item.and_then(|i| i.remind_repeat);

    // Mirror the index layout used by the key handler:
    //   0..PRESETS  → presets
    //   PRESETS     → custom time
    //   +1          → repeat daily
    //   +2          → repeat weekly
    //   +3          → clear reminder (always shown, last)
    let mut options: Vec<String> = REMINDER_PRESETS.iter().map(|s| s.to_string()).collect();
    options.push(REMINDER_PICKER_CUSTOM.to_string());
    let repeat_option = |rule: ReminderRepeat, label: &str| {
        if current_repeat == Some(rule) {
            format!("{label}{REMINDER_PICKER_CHECKED}")
        } else {
            label.to_string()
        }
    };
    options.push(repeat_option(ReminderRepeat::Daily, REMINDER_PICKER_DAILY));
    options.push(repeat_option(
        ReminderRepeat::Weekly,
        REMINDER_PICKER_WEEKLY,
    ));
    options.push(repeat_option(
        ReminderRepeat::Weekdays,
        REMINDER_PICKER_WEEKDAYS,
    ));
    options.push(repeat_option(
        ReminderRepeat::Monthly,
        REMINDER_PICKER_MONTHLY,
    ));
    options.push(REMINDER_PICKER_CLEAR.to_string());
    let sel = selected.min(options.len().saturating_sub(1));

    let modal_area = centered(area, 64, (options.len() + 8) as u16);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::yellow()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            UI_REMINDER_TITLE,
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ));

    let cur_spans = {
        let mut spans = vec![Span::styled(
            UI_CURRENT_PREFIX,
            Style::default().fg(theme::fg_muted()),
        )];
        match &current {
            Some(at) => {
                spans.push(Span::styled(
                    at.clone(),
                    Style::default().fg(theme::yellow()),
                ));
                if let Some(r) = current_repeat {
                    spans.push(Span::styled(
                        format!("  {}", r.badge()),
                        Style::default()
                            .fg(theme::orange())
                            .add_modifier(Modifier::BOLD),
                    ));
                }
            }
            None => spans.push(Span::styled(
                UI_NOT_SET,
                Style::default().fg(theme::fg_muted()),
            )),
        }
        spans
    };
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  › ", Style::default().fg(theme::yellow())),
            Span::styled(
                truncate_chars(&title, 48),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(cur_spans),
        Line::from(""),
    ];

    for (idx, option) in options.iter().enumerate() {
        let is_sel = idx == sel;
        let marker = if is_sel {
            Span::styled(
                "  ▸ ",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("    ", Style::default())
        };
        let color = if idx == options.len() - 1 {
            theme::red()
        } else if idx > REMINDER_PRESETS.len() {
            theme::orange()
        } else {
            theme::fg()
        };
        let mut style = Style::default().fg(color);
        if is_sel {
            style = style.bg(theme::bg_highlight()).add_modifier(Modifier::BOLD);
        }
        lines.push(Line::from(vec![
            marker,
            Span::styled(option.clone(), style),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        UI_HINT_SELECT_CONFIRM,
        Style::default().fg(theme::fg_muted()),
    )));

    let inner = theme::rounded_block().inner(modal_area);
    click::add(
        Rect {
            x: inner.x,
            y: inner.y.saturating_add(lines.len() as u16 - 1),
            width: inner.width,
            height: 1,
        },
        Click::Module(CONFIRM, 0, 0),
    );
    for idx in 0..options.len() {
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(4 + idx as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(MODAL_OPTION, idx.min(u16::MAX as usize) as u16, 0),
        );
    }

    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        modal_area,
    );
}

pub(crate) fn render_delete_confirm(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    from_archive: bool,
) {
    let modal_area = centered(area, 60, 9);

    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            UI_DELETE_TODO_TITLE,
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));

    // Truncate long titles so the dialog stays one line wide.
    let shown = truncate_chars(title, 46);
    let question = if from_archive {
        UI_CONFIRM_DELETE_ARCHIVED
    } else {
        UI_CONFIRM_DELETE_TODO
    };

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                question,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  › ", Style::default().fg(theme::red())),
            Span::styled(
                shown,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            UI_DELETE_UNDO_HINT,
            Style::default().fg(theme::fg_muted()),
        )),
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
            Span::styled(
                UI_CONFIRM_DELETE_BUTTON,
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                " n / Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(5);
    register_confirm(modal_area, &lines[5], button_y, " y ");
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        modal_area,
    );
}

pub(crate) fn render_input_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    buffer: &str,
    placeholder: &str,
) {
    let modal_area = centered(area, 66, 7);

    frame.render_widget(Clear, modal_area);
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
                    .bg(theme::blue())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_SAVE_BUTTON, Style::default().fg(theme::fg_muted())),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(UI_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
        ]),
    ];
    let button_y = theme::rounded_block().inner(modal_area).y.saturating_add(3);
    register_confirm(modal_area, &lines[3], button_y, " Enter ");
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

/// Dialog shown for Chinese titles (or when `B` forces it): pick a prefix,
/// choose a suggested English name or type one, then confirm.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_branch_modal(
    module: &TodoModule,
    frame: &mut Frame,
    area: Rect,
    id: u64,
    prefixes: &[String],
    prefix_index: usize,
    buffer: &str,
    candidates: &[String],
    selected: Option<usize>,
    create_repo: bool,
) {
    let modal_area = centered(area, BRANCH_MODAL_WIDTH, BRANCH_MODAL_HEIGHT);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            BRANCH_MODAL_TITLE.to_string(),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    let muted = || Style::default().fg(theme::fg_muted());
    let label = |text: &str| Span::styled(text.to_string(), muted());

    let title = module.item_title(id).unwrap_or_default();
    let repo = module
        .repo_collection
        .as_deref()
        .unwrap_or(BRANCH_MODAL_NO_REPO)
        .to_string();
    let mut lines: Vec<Line> = vec![
        Line::from(""),
        Line::from(vec![
            label(BRANCH_MODAL_REPO_LABEL),
            Span::styled(repo, Style::default().fg(theme::magenta())),
        ]),
        Line::from(vec![
            label(BRANCH_MODAL_TODO_LABEL),
            Span::styled(
                truncate_chars(&title, BRANCH_MODAL_TITLE_TRUNCATE),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
    ];

    // Prefixes are rendered as a small moving window around the active one.
    let prefix_y_offset = lines.len() as u16;
    let start = prefix_index
        .saturating_sub(BRANCH_MODAL_PREFIX_WINDOW / 2)
        .min(prefixes.len().saturating_sub(BRANCH_MODAL_PREFIX_WINDOW));
    let mut prefix_spans = vec![label(BRANCH_MODAL_PREFIX_LABEL)];
    let mut prefix_clicks: Vec<(u16, u16, usize)> = Vec::new();
    let mut offset = display_width(BRANCH_MODAL_PREFIX_LABEL) as u16;
    for (idx, prefix) in prefixes
        .iter()
        .enumerate()
        .skip(start)
        .take(BRANCH_MODAL_PREFIX_WINDOW)
    {
        let active = idx == prefix_index;
        let text = if active {
            format!("{BRANCH_MODAL_ACTIVE_MARK}{prefix}{BRANCH_MODAL_ACTIVE_MARK_END}")
        } else {
            prefix.clone()
        };
        let width = display_width(&text) as u16;
        prefix_clicks.push((offset, width, idx));
        let style = if active {
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD)
        } else {
            muted()
        };
        prefix_spans.push(Span::styled(text, style));
        offset = offset.saturating_add(width);
        offset = offset.saturating_add(display_width(BRANCH_MODAL_PREFIX_SEPARATOR) as u16);
        prefix_spans.push(Span::styled(
            BRANCH_MODAL_PREFIX_SEPARATOR,
            Style::default(),
        ));
    }
    if start + BRANCH_MODAL_PREFIX_WINDOW < prefixes.len() {
        prefix_spans.push(Span::styled(BRANCH_MODAL_MORE_MARK, muted()));
    }
    lines.push(Line::from(prefix_spans));

    let input_width = (inner.width as usize).saturating_sub(
        display_width(BRANCH_MODAL_NAME_LABEL)
            + display_width(BRANCH_MODAL_PROMPT)
            + display_width(BRANCH_MODAL_CURSOR),
    );
    let name_input = if buffer.is_empty() {
        Span::styled(
            BRANCH_MODAL_PLACEHOLDER.to_string(),
            muted().add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(
            fit_tail(buffer, input_width),
            Style::default().fg(theme::fg()),
        )
    };
    lines.push(Line::from(vec![
        label(BRANCH_MODAL_NAME_LABEL),
        Span::styled(
            BRANCH_MODAL_PROMPT,
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ),
        name_input,
        Span::styled(
            BRANCH_MODAL_CURSOR,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
    ]));

    let prefix = prefixes
        .get(prefix_index)
        .map(String::as_str)
        .unwrap_or(DEFAULT_BRANCH_PREFIX);
    let preview = git_bridge::branch_name(prefix, buffer);
    let preview_color = if git_bridge::validate_branch_name(&preview).is_ok() {
        theme::green()
    } else {
        theme::red()
    };
    lines.push(Line::from(vec![
        label(BRANCH_MODAL_PREVIEW_LABEL),
        Span::styled(preview, Style::default().fg(preview_color)),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(label(BRANCH_MODAL_CANDIDATES_LABEL)));

    let candidate_y_offset = lines.len() as u16;
    if candidates.is_empty() {
        lines.push(Line::from(Span::styled(
            BRANCH_MODAL_NO_CANDIDATES,
            muted(),
        )));
    }
    for (idx, candidate) in candidates.iter().enumerate() {
        let is_selected = selected == Some(idx);
        let marker = if is_selected {
            BRANCH_MODAL_SELECTED_MARK
        } else {
            BRANCH_MODAL_UNSELECTED_MARK
        };
        let style = if is_selected {
            selected_row_style(true)
        } else {
            Style::default().fg(theme::fg())
        };
        lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(theme::cyan())),
            Span::styled(candidate.clone(), style),
        ]));
    }

    lines.push(Line::from(""));
    let hint = if module.ai_pending {
        BRANCH_MODAL_HINT_AI_PENDING
    } else if create_repo {
        BRANCH_MODAL_HINT_REPO
    } else {
        BRANCH_MODAL_HINT_NO_REPO
    };
    lines.push(Line::from(Span::styled(hint, muted())));
    lines.push(Line::from(vec![
        Span::styled(
            BRANCH_MODAL_CONFIRM,
            Style::default()
                .bg(theme::cyan())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(BRANCH_MODAL_CONFIRM_SUFFIX, muted()),
        Span::styled(
            BRANCH_MODAL_CANCEL,
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(BRANCH_MODAL_CANCEL_SUFFIX, muted()),
    ]));

    // Clickable regions: register the dialog-wide cancel first, then the more
    // specific chips/rows so later hits win (see `click::hit`).
    let button_y = inner.y.saturating_add(lines.len() as u16 - 1);
    register_confirm(
        modal_area,
        lines.last().unwrap(),
        button_y,
        BRANCH_MODAL_CONFIRM,
    );
    for (x, width, idx) in prefix_clicks {
        click::add(
            Rect {
                x: inner.x.saturating_add(x),
                y: inner.y.saturating_add(prefix_y_offset),
                width,
                height: 1,
            },
            Click::Module(BRANCH_PREFIX, idx.min(u16::MAX as usize) as u16, 0),
        );
    }
    for idx in 0..candidates.len() {
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(candidate_y_offset + idx as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(MODAL_OPTION, idx.min(u16::MAX as usize) as u16, 0),
        );
    }
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}
