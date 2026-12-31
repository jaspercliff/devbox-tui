use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color as RatatuiColor, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Gauge, Paragraph, Row, Table, TableState},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use vt100::Cell as VtCell;

use crate::{click, click::Click, theme};

use super::constants::*;
use super::state::{
    CollectionNameMode, SshDialog, SshFocus, SshHostSource, SshModule, TransferDirection,
    TransferSide, click_kind,
};
use super::transfer::format_bytes;

/// A clickable labeled button rendered as part of an action row.
struct Button<'a> {
    label: &'a str,
    kind: u16,
}

impl<'a> Button<'a> {
    const fn new(label: &'a str, kind: u16) -> Self {
        Self { label, kind }
    }
}

/// Render right-aligned clickable buttons with an optional left-side hint.
fn render_buttons(frame: &mut Frame, area: Rect, buttons: &[Button], hint: &str) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let mut widths = Vec::with_capacity(buttons.len());
    let mut total: u16 = 0;
    for button in buttons {
        let width = UnicodeWidthStr::width(button.label) as u16;
        let next = total
            .saturating_add(width)
            .saturating_add(if widths.is_empty() { 0 } else { BUTTON_GAP });
        if next > area.width {
            break;
        }
        widths.push(width);
        total = next;
    }
    let left_width = area.width.saturating_sub(total);
    if !hint.is_empty() && left_width > 0 {
        frame.render_widget(
            Paragraph::new(hint).style(Style::default().fg(theme::fg_muted())),
            Rect {
                x: area.x,
                y: area.y,
                width: left_width,
                height: area.height,
            },
        );
    }
    let mut x = area.x.saturating_add(left_width);
    for (idx, width) in widths.iter().enumerate() {
        let button = &buttons[idx];
        let rect = Rect {
            x,
            y: area.y,
            width: *width,
            height: area.height,
        };
        frame.render_widget(
            Paragraph::new(button.label).style(
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
            rect,
        );
        click::add(rect, Click::Module(button.kind, 0, 0));
        x = x.saturating_add(width.saturating_add(BUTTON_GAP));
    }
}

pub fn render_ssh(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(SIDEBAR_WIDTH_PERCENT),
            Constraint::Min(0),
        ])
        .split(area);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Percentage(SIDEBAR_FORWARDS_HEIGHT_PERCENT),
        ])
        .split(columns[0]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(TERMINAL_HINT_HEIGHT)])
        .split(columns[1]);

    render_main_panel(module, frame, left[0]);
    render_forwards(module, frame, left[1]);
    if module.session.is_some() {
        render_terminal(module, frame, right[0]);
    } else {
        render_output(module, frame, right[0]);
    }
    render_action_bar(module, frame, right[1]);

    match &module.dialog {
        SshDialog::None => {}
        SshDialog::Command { .. } => render_command_dialog(module, frame, area),
        SshDialog::Forward { .. } => render_forward_dialog(module, frame, area),
        SshDialog::Transfer(_) => render_transfer_dialog(module, frame, area),
        SshDialog::CollectionName { .. } => render_collection_name_dialog(module, frame, area),
        SshDialog::CollectionPick { .. } => render_collection_pick_dialog(module, frame, area),
        SshDialog::HostNote { .. } => render_host_note_dialog(module, frame, area),
        SshDialog::HostAdd { .. } => render_host_add_dialog(module, frame, area),
    }
}

fn panel_title_style(active: bool) -> Style {
    Style::default()
        .fg(if active {
            theme::cyan()
        } else {
            theme::fg_muted()
        })
        .add_modifier(Modifier::BOLD)
}

enum HostDisplayRow {
    Section(SshHostSource),
    Host {
        index: usize,
        alias: String,
        target: String,
        note: String,
    },
}

fn render_main_panel(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(click_kind::COLLECTIONS, 0, 0));
    let active = matches!(module.focus, SshFocus::Collections | SshFocus::Hosts);
    let title = match &module.active_collection {
        Some(name) => format!("{PANEL_COLLECTIONS_TITLE}{LABEL_MID_DOT}{name} "),
        None => PANEL_COLLECTIONS_TITLE.to_string(),
    };
    let title = if module.filter.is_empty() {
        title
    } else {
        format!("{title}{PANEL_FILTER_TITLE}{} ", module.filter)
    };
    let block = theme::panel_block(active).title(Span::styled(title, panel_title_style(active)));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let collection_count = module.collection_rows().len();
    let desired_collections = (collection_count as u16).saturating_add(TABLE_HEADER_ROWS);
    let half = (inner.height / 2).max(TABLE_HEADER_ROWS + TABLE_SECTION_SEPARATOR_HEIGHT);
    let max_collections = half
        .min(
            inner
                .height
                .saturating_sub(TABLE_SECTION_SEPARATOR_HEIGHT)
                .max(TABLE_HEADER_ROWS),
        )
        .min(inner.height);
    let collections_height = desired_collections.min(max_collections);
    let separator_height = if inner.height > collections_height {
        TABLE_SECTION_SEPARATOR_HEIGHT.min(inner.height - collections_height)
    } else {
        0
    };
    let hosts_height = inner
        .height
        .saturating_sub(collections_height)
        .saturating_sub(separator_height);
    let collections_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: collections_height,
    };
    let separator_area = Rect {
        x: inner.x,
        y: inner.y + collections_height,
        width: inner.width,
        height: separator_height,
    };
    let hosts_area = Rect {
        x: inner.x,
        y: inner.y + collections_height + separator_height,
        width: inner.width,
        height: hosts_height,
    };

    render_collections_table(module, frame, collections_area);
    if separator_area.height > 0 {
        let line = SECTION_LINE_CHAR.repeat(separator_area.width as usize);
        frame.render_widget(
            Paragraph::new(line).style(Style::default().fg(theme::fg_muted())),
            separator_area,
        );
    }
    if hosts_area.height > 0 {
        render_hosts_table(module, frame, hosts_area);
    }
}

fn render_collections_table(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(click_kind::COLLECTIONS, 0, 0));
    let rows_data = module.collection_rows();
    let rows: Vec<Row> = rows_data
        .iter()
        .map(|row| {
            let mark = if module.active_collection.as_deref() == Some(row.name.as_str()) {
                LABEL_COLLECTION_MARK
            } else {
                LABEL_EMPTY
            };
            Row::new(vec![format!("{mark}{}", row.label), row.count.to_string()])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Min(1),
            Constraint::Length(COLLECTION_COUNT_WIDTH),
        ],
    )
    .header(
        Row::new(HEADER_COLLECTIONS).style(
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::BOLD),
        ),
    )
    .row_highlight_style(theme::highlight_row_style());
    frame.render_stateful_widget(table, area, &mut module.collections_state);

    let offset = module.collections_state.offset();
    for (index, row_area) in visible_row_areas(area, rows_data.len(), offset, TABLE_HEADER_ROWS) {
        click::add(
            row_area,
            Click::Module(click_kind::COLLECTION_ROW, index as u16, 0),
        );
    }
}

fn source_section_label(source: SshHostSource) -> &'static str {
    match source {
        SshHostSource::SshConfig => LABEL_SOURCE_SSH_CONFIG,
        SshHostSource::UserConfig => LABEL_SOURCE_MANUAL,
    }
}

fn host_display_rows(module: &SshModule) -> (Vec<HostDisplayRow>, usize) {
    let hosts = module.filtered_hosts();
    let host_count = hosts.len();
    let mut rows = Vec::with_capacity(host_count + 2);
    let mut last_source = None;
    for (index, host) in hosts.iter().enumerate() {
        if last_source != Some(host.source) {
            rows.push(HostDisplayRow::Section(host.source));
            last_source = Some(host.source);
        }
        rows.push(HostDisplayRow::Host {
            index,
            alias: host.alias.clone(),
            target: host.display_target(),
            note: module
                .host_notes
                .get(&host.alias)
                .cloned()
                .unwrap_or_default(),
        });
    }
    (rows, host_count)
}

fn pad_to_width(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + char_width > width {
            break;
        }
        out.push(ch);
        used += char_width;
    }
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out
}

fn format_host_columns(host: &str, target: &str, note: &str, width: u16) -> String {
    let total = width as usize;
    let host_width = total * HOST_COLUMN_PERCENT as usize / PERCENT_MAX as usize;
    let target_width = total * TARGET_COLUMN_PERCENT as usize / PERCENT_MAX as usize;
    let note_width = total.saturating_sub(host_width + target_width);
    format!(
        "{}{}{}",
        pad_to_width(host, host_width),
        pad_to_width(target, target_width),
        pad_to_width(note, note_width)
    )
}

fn format_section_line(source: SshHostSource, width: u16) -> String {
    let total = width as usize;
    let label = format!(" {} ", source_section_label(source));
    let label_width = UnicodeWidthStr::width(label.as_str());
    if label_width + 1 >= total {
        return pad_to_width(&label, total);
    }
    let remaining = total - 1 - label_width;
    format!(
        "{SECTION_LINE_CHAR}{label}{}",
        SECTION_LINE_CHAR.repeat(remaining)
    )
}

fn render_hosts_table(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(click_kind::HOSTS, 0, 0));
    if area.height == 0 || area.width == 0 {
        return;
    }
    let header_text = format_host_columns(
        HEADER_HOSTS_COMPACT[0],
        HEADER_HOSTS_COMPACT[1],
        HEADER_HOSTS_COMPACT[2],
        area.width,
    );
    frame.render_widget(
        Paragraph::new(Span::styled(
            header_text,
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::BOLD),
        )),
        Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: TABLE_HEADER_ROWS.min(area.height),
        },
    );
    let body_height = area.height.saturating_sub(TABLE_HEADER_ROWS);
    if body_height == 0 {
        return;
    }
    let body_top = area.y + TABLE_HEADER_ROWS;
    let (display_rows, host_count) = host_display_rows(module);
    if host_count == 0 {
        let empty = if module.active_collection.is_some() {
            LABEL_HOSTS_EMPTY_FILTERED
        } else {
            MSG_NO_SSH_CONFIG
        };
        frame.render_widget(
            Paragraph::new(empty).style(Style::default().fg(theme::fg_muted())),
            Rect {
                x: area.x,
                y: body_top,
                width: area.width,
                height: body_height,
            },
        );
        return;
    }

    let selected = module.hosts_state.selected();
    let selected_display = selected.and_then(|host_index| {
        display_rows.iter().position(
            |row| matches!(row, HostDisplayRow::Host { index, .. } if *index == host_index),
        )
    });
    let visible = body_height as usize;
    let mut offset = module.hosts_state.offset();
    if let Some(display_index) = selected_display {
        if display_index < offset {
            offset = display_index;
        } else if display_index >= offset + visible {
            offset = display_index + 1 - visible;
        }
    }
    offset = offset.min(display_rows.len().saturating_sub(visible));
    *module.hosts_state.offset_mut() = offset;

    let end = (offset + visible).min(display_rows.len());
    for (row_in_view, display_index) in (offset..end).enumerate() {
        let row_area = Rect {
            x: area.x,
            y: body_top + row_in_view as u16,
            width: area.width,
            height: 1,
        };
        match &display_rows[display_index] {
            HostDisplayRow::Section(source) => {
                let line = format_section_line(*source, area.width);
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        line,
                        Style::default()
                            .fg(theme::fg_muted())
                            .add_modifier(Modifier::BOLD),
                    )),
                    row_area,
                );
            }
            HostDisplayRow::Host {
                index,
                alias,
                target,
                note,
            } => {
                let text = format_host_columns(alias, target, note, area.width);
                let style = if selected == Some(*index) {
                    theme::highlight_row_style()
                } else {
                    Style::default().fg(theme::fg())
                };
                frame.render_widget(Paragraph::new(Span::styled(text, style)), row_area);
                click::add(
                    row_area,
                    Click::Module(click_kind::HOST_ROW, *index as u16, 0),
                );
            }
        }
    }
}

fn render_forwards(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(click_kind::FORWARDS, 0, 0));
    let active = module.focus == SshFocus::Forwards;
    let block = theme::panel_block(active).title(Span::styled(
        PANEL_FORWARDS_TITLE,
        panel_title_style(active),
    ));
    let inner = block.inner(area);

    let rows: Vec<Row> = module
        .forwards
        .iter()
        .map(|f| {
            Row::new(vec![
                format!("{LOCAL_FORWARD_BIND}:{}", f.local_port),
                format!(
                    "{}{}",
                    f.alias,
                    format!("{LABEL_FORWARD_ARROW}{}", f.display_remote())
                ),
            ])
        })
        .collect();
    let table = Table::new(rows, [Constraint::Percentage(40), Constraint::Min(0)])
        .header(
            Row::new(HEADER_FORWARDS_COMPACT).style(
                Style::default()
                    .fg(theme::fg_muted())
                    .add_modifier(Modifier::BOLD),
            ),
        )
        .row_highlight_style(theme::highlight_row_style())
        .block(block);

    frame.render_stateful_widget(table, area, &mut module.forwards_state);

    if module.forwards.is_empty() {
        let empty = Paragraph::new(LABEL_EMPTY_FORWARDS_COMPACT)
            .style(Style::default().fg(theme::fg_muted()))
            .block(Block::default());
        frame.render_widget(empty, inner);
    } else {
        let offset = module.forwards_state.offset();
        for (index, row_area) in
            visible_row_areas(inner, module.forwards.len(), offset, TABLE_HEADER_ROWS)
        {
            click::add(
                row_area,
                Click::Module(click_kind::FORWARD_ROW, index as u16, 0),
            );
        }
    }
}

fn render_output(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(click_kind::OUTPUT, 0, 0));
    let active = module.focus == SshFocus::Terminal;
    let status = match &module.output {
        Some(out) => match out.exit_code {
            Some(code) => format!("{LABEL_EXIT} {code}"),
            None => MSG_COMMAND_RUNNING.to_string(),
        },
        None => LABEL_IDLE.to_string(),
    };
    let title = format!("{PANEL_OUTPUT_TITLE}{status} ");
    let block = theme::panel_block(active).title(Span::styled(
        title,
        Style::default()
            .fg(if active {
                theme::cyan()
            } else {
                theme::fg_muted()
            })
            .add_modifier(Modifier::BOLD),
    ));
    let mut lines = Vec::new();
    if let Some(out) = &module.output {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{} $ ", out.alias),
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(out.command.clone(), Style::default().fg(theme::fg())),
        ]));
        lines.push(Line::from(""));
        for line in out.text.lines() {
            let color = if out.is_error {
                theme::red()
            } else {
                theme::fg()
            };
            lines.push(Line::from(Span::styled(
                line.to_string(),
                Style::default().fg(color),
            )));
        }
    } else {
        lines.push(Line::from(Span::styled(
            LABEL_EMPTY_OUTPUT,
            Style::default().fg(theme::fg_muted()),
        )));
    }

    let paragraph = Paragraph::new(lines)
        .block(block)
        .scroll((module.output_scroll, 0))
        .wrap(ratatui::widgets::Wrap { trim: false });
    frame.render_widget(paragraph, area);
}

fn render_terminal(module: &mut SshModule, frame: &mut Frame, area: Rect) {
    click::add(area, Click::Module(click_kind::TERMINAL, 0, 0));
    let Some(session) = &mut module.session else {
        return;
    };
    let title = format!("{PANEL_TERMINAL_TITLE}{LABEL_MID_DOT}{} ", session.alias);
    let block = theme::panel_block(true).title(Span::styled(
        title,
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    ));
    let hint = if session.disconnect_armed {
        LABEL_TERMINAL_ESC_HINT
    } else {
        LABEL_EMPTY
    };
    let block = block.title(
        Line::from(Span::styled(
            hint,
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ))
        .right_aligned(),
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }
    session.resize(inner.height, inner.width);
    let screen = session.parser.screen();
    let (screen_rows, screen_cols) = screen.size();
    let rows = inner.height.min(screen_rows);
    let cols = inner.width.min(screen_cols);
    let (cursor_row, cursor_col) = screen.cursor_position();
    let show_cursor = !screen.hide_cursor();

    let mut lines = Vec::with_capacity(rows as usize);
    for row in 0..rows {
        let mut spans: Vec<Span> = Vec::new();
        let mut current_style = Style::default();
        let mut text = String::new();
        let mut col = 0;
        while col < cols {
            let Some(cell) = screen.cell(row, col) else {
                col += 1;
                continue;
            };
            if cell.is_wide_continuation() {
                col += 1;
                continue;
            }
            let is_cursor = show_cursor && row == cursor_row && col == cursor_col;
            let style = cell_style(cell, is_cursor);
            let contents = if cell.has_contents() {
                cell.contents()
            } else if is_cursor {
                LABEL_TERMINAL_CURSOR.to_string()
            } else {
                LABEL_TERMINAL_SPACE.to_string()
            };
            if !text.is_empty() && current_style != style {
                spans.push(Span::styled(std::mem::take(&mut text), current_style));
            }
            current_style = style;
            text.push_str(&contents);
            col += if cell.is_wide() { WIDE_CELL_WIDTH } else { 1 };
        }
        if !text.is_empty() {
            spans.push(Span::styled(text, current_style));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_action_bar(module: &SshModule, frame: &mut Frame, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(ACTION_ROW_HEIGHT),
            Constraint::Length(ACTION_ROW_HEIGHT),
        ])
        .split(area);
    if module.session.is_some() {
        render_buttons(
            frame,
            rows[0],
            &[
                Button::new(BTN_DISCONNECT, click_kind::BTN_DISCONNECT),
                Button::new(BTN_TRANSFER, click_kind::BTN_TRANSFER),
            ],
            LABEL_TERMINAL_ACTIVE_HINT,
        );
        let hint = if module
            .session
            .as_ref()
            .is_some_and(|session| session.disconnect_armed)
        {
            LABEL_TERMINAL_ESC_HINT
        } else {
            LABEL_TERMINAL_HINT
        };
        frame.render_widget(
            Paragraph::new(hint).style(Style::default().fg(theme::fg_muted())),
            rows[1],
        );
        return;
    }
    render_buttons(
        frame,
        rows[0],
        &[
            Button::new(BTN_CONNECT, click_kind::BTN_CONNECT),
            Button::new(BTN_COMMAND, click_kind::BTN_COMMAND),
            Button::new(BTN_TRANSFER, click_kind::BTN_TRANSFER),
            Button::new(BTN_FORWARD, click_kind::BTN_ADD_FORWARD),
            Button::new(BTN_RELOAD, click_kind::BTN_RELOAD),
            Button::new(BTN_FILTER, click_kind::BTN_FILTER),
            Button::new(BTN_COPY, click_kind::BTN_COPY),
        ],
        LABEL_EMPTY,
    );
    render_buttons(
        frame,
        rows[1],
        &[
            Button::new(BTN_NEW_COLLECTION, click_kind::BTN_NEW_COLLECTION),
            Button::new(BTN_ADD_HOST, click_kind::BTN_ADD_HOST),
            Button::new(BTN_RENAME_COLLECTION, click_kind::BTN_RENAME_COLLECTION),
            Button::new(BTN_DELETE_COLLECTION, click_kind::BTN_DELETE_COLLECTION),
            Button::new(BTN_ADD_TO_COLLECTION, click_kind::BTN_ADD_TO_COLLECTION),
            Button::new(
                BTN_REMOVE_FROM_COLLECTION,
                click_kind::BTN_REMOVE_FROM_COLLECTION,
            ),
            Button::new(BTN_NOTE, click_kind::BTN_NOTE),
            Button::new(BTN_STOP_FORWARD, click_kind::BTN_STOP_FORWARD),
        ],
        LABEL_EMPTY,
    );
}

fn cell_style(cell: &VtCell, is_cursor: bool) -> Style {
    let fg = vt_color(cell.fgcolor(), theme::fg());
    let bg = vt_color(cell.bgcolor(), RatatuiColor::Reset);
    let (fg, bg) = if cell.inverse() || is_cursor {
        (bg, fg)
    } else {
        (fg, bg)
    };
    let mut modifier = Modifier::empty();
    if cell.bold() {
        modifier |= Modifier::BOLD;
    }
    if cell.italic() {
        modifier |= Modifier::ITALIC;
    }
    if cell.underline() {
        modifier |= Modifier::UNDERLINED;
    }
    Style::default().fg(fg).bg(bg).add_modifier(modifier)
}

pub(crate) fn vt_color(color: vt100::Color, default: RatatuiColor) -> RatatuiColor {
    match color {
        vt100::Color::Default => default,
        vt100::Color::Idx(idx) => RatatuiColor::Indexed(idx),
        vt100::Color::Rgb(r, g, b) => RatatuiColor::Rgb(r, g, b),
    }
}

fn render_command_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::Command { buffer } = &module.dialog else {
        return;
    };
    let dialog_area = theme::centered_rect(area, DIALOG_WIDTH_PERCENT, DIALOG_HEIGHT);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let alias = module
        .selected_host()
        .map(|h| h.alias.as_str())
        .unwrap_or(MSG_NO_HOST_SELECTED);
    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(
            PANEL_COMMAND_TITLE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(DIALOG_BUTTON_ROW_HEIGHT),
        ])
        .split(inner);
    let prompt = Paragraph::new(Line::from(vec![
        Span::styled(
            format!("{SSH_BIN} {alias} $ "),
            Style::default().fg(theme::green()),
        ),
        Span::styled(
            format!("{buffer}{DIALOG_CURSOR}"),
            Style::default().fg(theme::fg()),
        ),
    ]));
    frame.render_widget(prompt, chunks[0]);
    render_buttons(
        frame,
        chunks[1],
        &[
            Button::new(BTN_RUN, click_kind::DIALOG_CONFIRM),
            Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL),
        ],
        LABEL_DIALOG_COMMAND_HINT,
    );
}

fn render_forward_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::Forward {
        local_port,
        remote_host,
        remote_port,
        field,
    } = &module.dialog
    else {
        return;
    };
    let dialog_area = theme::centered_rect(area, DIALOG_WIDTH_PERCENT, FORWARD_DIALOG_HEIGHT);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(
            PANEL_FORWARD_DIALOG_TITLE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let values = [
        local_port.as_str(),
        remote_host.as_str(),
        remote_port.as_str(),
    ];
    let mut lines = Vec::new();
    for (idx, label) in FIELD_LABELS.iter().enumerate() {
        let style = if (*field as usize) == idx {
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::fg_muted())
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{label}: "), style),
            Span::styled(
                format!("{}▏", values[idx]),
                Style::default().fg(theme::fg()),
            ),
        ]));
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(DIALOG_FIELD_COUNT as u16),
            Constraint::Length(DIALOG_BUTTON_ROW_HEIGHT),
        ])
        .split(inner);
    frame.render_widget(Paragraph::new(lines), chunks[0]);
    for idx in 0..chunks[0].height.min(DIALOG_FIELD_COUNT as u16) {
        click::add(
            Rect {
                x: chunks[0].x,
                y: chunks[0].y + idx,
                width: chunks[0].width,
                height: 1,
            },
            Click::Module(click_kind::DIALOG_FIELD, idx, 0),
        );
    }
    render_buttons(
        frame,
        chunks[1],
        &[
            Button::new(BTN_START, click_kind::DIALOG_CONFIRM),
            Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL),
        ],
        LABEL_DIALOG_FORWARD_HINT,
    );
}

fn render_host_add_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::HostAdd {
        alias,
        hostname,
        user,
        port,
        identity_file,
        field,
    } = &module.dialog
    else {
        return;
    };
    let dialog_area = theme::centered_rect(area, DIALOG_WIDTH_PERCENT, DIALOG_HOST_ADD_HEIGHT);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(PANEL_HOST_ADD_TITLE, panel_title_style(true)));
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let values = [
        alias.as_str(),
        hostname.as_str(),
        user.as_str(),
        port.as_str(),
        identity_file.as_str(),
    ];
    let mut lines = Vec::new();
    for (idx, label) in HOST_FORM_LABELS.iter().enumerate() {
        let style = if (*field as usize) == idx {
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::fg_muted())
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{label}: "), style),
            Span::styled(
                format!("{}{DIALOG_CURSOR}", values[idx]),
                Style::default().fg(theme::fg()),
            ),
        ]));
    }
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(DIALOG_HOST_FIELD_COUNT as u16),
            Constraint::Length(DIALOG_BUTTON_ROW_HEIGHT),
        ])
        .split(inner);
    frame.render_widget(Paragraph::new(lines), chunks[0]);
    for idx in 0..chunks[0].height.min(DIALOG_HOST_FIELD_COUNT as u16) {
        click::add(
            Rect {
                x: chunks[0].x,
                y: chunks[0].y + idx,
                width: chunks[0].width,
                height: 1,
            },
            Click::Module(click_kind::DIALOG_FIELD, idx, 0),
        );
    }
    render_buttons(
        frame,
        chunks[1],
        &[
            Button::new(BTN_SAVE, click_kind::DIALOG_CONFIRM),
            Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL),
        ],
        LABEL_DIALOG_HOST_ADD_HINT,
    );
}

fn render_collection_name_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::CollectionName {
        mode,
        buffer,
        parent,
    } = &module.dialog
    else {
        return;
    };
    let title = match mode {
        CollectionNameMode::Create => PANEL_COLLECTION_CREATE_TITLE,
        CollectionNameMode::Rename => PANEL_COLLECTION_RENAME_TITLE,
    };
    let dialog_area = theme::centered_rect(area, DIALOG_WIDTH_PERCENT, DIALOG_COLLECTION_HEIGHT);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(title, panel_title_style(true)));
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let mut constraints = vec![Constraint::Min(1)];
    if *mode == CollectionNameMode::Create {
        constraints.push(Constraint::Length(DIALOG_PARENT_ROW_HEIGHT));
    }
    constraints.push(Constraint::Length(DIALOG_BUTTON_ROW_HEIGHT));
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{LABEL_COLLECTION_DIALOG_FIELD}: "),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                format!("{buffer}{DIALOG_CURSOR}"),
                Style::default().fg(theme::fg()),
            ),
        ])),
        chunks[0],
    );
    if *mode == CollectionNameMode::Create {
        let parent_line = Line::from(vec![
            Span::styled(
                format!("{LABEL_PARENT_FIELD}: "),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                format!(
                    "{}{}",
                    LABEL_PARENT_SEPARATOR,
                    parent.as_deref().unwrap_or(LABEL_PARENT_NONE)
                ),
                Style::default().fg(theme::cyan()),
            ),
        ]);
        frame.render_widget(Paragraph::new(parent_line), chunks[1]);
        click::add(chunks[1], Click::Module(click_kind::DIALOG_PARENT, 0, 0));
    }
    render_buttons(
        frame,
        chunks[chunks.len() - 1],
        &[
            Button::new(BTN_SAVE, click_kind::DIALOG_CONFIRM),
            Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL),
        ],
        LABEL_DIALOG_COLLECTION_HINT,
    );
}

fn render_host_note_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::HostNote { alias, buffer } = &module.dialog else {
        return;
    };
    let dialog_area = theme::centered_rect(area, DIALOG_WIDTH_PERCENT, DIALOG_HOST_NOTE_HEIGHT);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(PANEL_HOST_NOTE_TITLE, panel_title_style(true)));
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(DIALOG_BUTTON_ROW_HEIGHT),
        ])
        .split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(
            format!("{alias}{LABEL_DIRECTION_SEPARATOR}"),
            Style::default().fg(theme::cyan()),
        )])),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{LABEL_HOST_NOTE_FIELD}: "),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                format!("{buffer}{DIALOG_CURSOR}"),
                Style::default().fg(theme::fg()),
            ),
        ])),
        chunks[1],
    );
    render_buttons(
        frame,
        chunks[2],
        &[
            Button::new(BTN_SAVE, click_kind::DIALOG_CONFIRM),
            Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL),
        ],
        LABEL_DIALOG_HOST_NOTE_HINT,
    );
}

fn render_collection_pick_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::CollectionPick { alias, cursor } = &module.dialog else {
        return;
    };
    let dialog_area =
        theme::centered_rect(area, DIALOG_WIDTH_PERCENT, DIALOG_COLLECTION_PICK_HEIGHT);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(
            PANEL_COLLECTION_PICK_TITLE,
            panel_title_style(true),
        ));
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(DIALOG_BUTTON_ROW_HEIGHT),
        ])
        .split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(
            format!("{alias}{LABEL_DIRECTION_SEPARATOR}"),
            Style::default().fg(theme::cyan()),
        )])),
        chunks[0],
    );

    let pick_rows = module.collection_pick_rows();
    let rows: Vec<Row> = pick_rows
        .iter()
        .map(|collection| Row::new(vec![collection.label.clone()]))
        .collect();
    let row_count = rows.len();
    let mut state = TableState::default();
    state.select(Some((*cursor).min(row_count.saturating_sub(1))));
    let table =
        Table::new(rows, [Constraint::Min(1)]).row_highlight_style(theme::highlight_row_style());
    frame.render_stateful_widget(table, chunks[1], &mut state);
    for (index, row_area) in visible_row_areas(chunks[1], row_count, state.offset(), 0) {
        click::add(
            row_area,
            Click::Module(click_kind::COLLECTION_PICK_ROW, index as u16, 0),
        );
    }
    render_buttons(
        frame,
        chunks[2],
        &[Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL)],
        LABEL_DIALOG_COLLECTION_PICK_HINT,
    );
}

fn render_transfer_dialog(module: &SshModule, frame: &mut Frame, area: Rect) {
    let SshDialog::Transfer(ts) = &module.dialog else {
        return;
    };
    let height = (area.height * TRANSFER_DIALOG_HEIGHT_PERCENT / PERCENT_MAX as u16)
        .max(TRANSFER_DIALOG_MIN_HEIGHT);
    let dialog_area = theme::centered_rect(area, TRANSFER_DIALOG_WIDTH_PERCENT, height);
    frame.render_widget(Clear, dialog_area);
    click::add(dialog_area, Click::ModalOverlay);

    let block = theme::panel_block(true)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(Span::styled(
            PANEL_TRANSFER_TITLE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ))
        .title(
            Line::from(Span::styled(
                BADGE_SSH,
                Style::default()
                    .fg(theme::green())
                    .add_modifier(Modifier::BOLD),
            ))
            .right_aligned(),
        );
    let inner = block.inner(dialog_area);
    frame.render_widget(block, dialog_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(TRANSFER_DIRECTION_HEIGHT),
            Constraint::Length(TRANSFER_PROGRESS_HEIGHT),
            Constraint::Length(TRANSFER_HINT_HEIGHT),
        ])
        .split(inner);

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(HOSTS_PANE_PERCENT),
            Constraint::Length(TRANSFER_PANEL_GAP),
            Constraint::Percentage(HOSTS_PANE_PERCENT),
        ])
        .split(chunks[0]);
    render_transfer_pane(ts, TransferSide::Local, frame, panes[0]);
    render_transfer_pane(ts, TransferSide::Remote, frame, panes[2]);
    render_transfer_direction(ts, frame, chunks[1]);
    render_transfer_progress(ts, frame, chunks[2]);
    render_transfer_hint(ts, frame, chunks[3]);
}

fn render_transfer_pane(
    ts: &super::state::TransferState,
    side: TransferSide,
    frame: &mut Frame,
    area: Rect,
) {
    let active = ts.side == side;
    let side_id = match side {
        TransferSide::Local => TRANSFER_SIDE_LOCAL,
        TransferSide::Remote => TRANSFER_SIDE_REMOTE,
    };
    click::add(area, Click::Module(click_kind::TRANSFER_PANE, side_id, 0));
    let (title, entries, cursor, selected) = match side {
        TransferSide::Local => (
            PANEL_TRANSFER_LOCAL,
            &ts.local_entries,
            ts.local_cursor,
            &ts.local_selected,
        ),
        TransferSide::Remote => (
            PANEL_TRANSFER_REMOTE,
            &ts.remote_entries,
            ts.remote_cursor,
            &ts.remote_selected,
        ),
    };
    let title = if selected.is_empty() {
        title.to_string()
    } else {
        format!("{title}{}{}", selected.len(), LABEL_SELECTED_COUNT)
    };
    let block = theme::panel_block(active).title(Span::styled(
        title,
        Style::default()
            .fg(if active {
                theme::cyan()
            } else {
                theme::fg_muted()
            })
            .add_modifier(Modifier::BOLD),
    ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let header = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(TRANSFER_PATH_HEIGHT), Constraint::Min(1)])
        .split(inner);

    let path_line = if ts.busy && ts.remote_path.is_empty() && side == TransferSide::Remote {
        LABEL_TRANSFER_LOADING.to_string()
    } else {
        ts.display_path(side)
    };
    let path_block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(if active {
            theme::border_active()
        } else {
            theme::border_inactive()
        }));
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            path_line,
            Style::default().fg(if active {
                theme::fg()
            } else {
                theme::fg_muted()
            }),
        )))
        .block(path_block),
        header[0],
    );
    click::add(
        header[0],
        Click::Module(click_kind::TRANSFER_PATH, side_id, 0),
    );

    if entries.is_empty() {
        let label = if ts.busy && side == TransferSide::Remote {
            LABEL_TRANSFER_LOADING
        } else {
            LABEL_TRANSFER_EMPTY
        };
        frame.render_widget(
            Paragraph::new(label).style(Style::default().fg(theme::fg_muted())),
            header[1],
        );
        return;
    }

    let rows: Vec<Row> = entries
        .iter()
        .map(|entry| {
            let mark = if entry.is_dir {
                LABEL_MARK_DIR
            } else if selected.contains(&entry.name) {
                LABEL_MARK_SELECTED
            } else {
                LABEL_MARK_UNSELECTED
            };
            let size = if entry.is_dir {
                LABEL_EMPTY.to_string()
            } else {
                format_bytes(entry.size)
            };
            let name_style = if entry.is_dir {
                Style::default()
                    .fg(theme::blue())
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::fg())
            };
            Row::new(vec![
                Cell::from(mark.to_string()),
                Cell::from(Span::styled(entry.name.clone(), name_style)),
                Cell::from(Line::from(size).alignment(Alignment::Right))
                    .style(Style::default().fg(theme::fg_muted())),
            ])
        })
        .collect();
    let mut state = TableState::default();
    state.select(Some(cursor.min(entries.len().saturating_sub(1))));
    let table = Table::new(
        rows,
        [
            Constraint::Length(MARK_COLUMN_WIDTH),
            Constraint::Min(NAME_COLUMN_MIN),
            Constraint::Length(SIZE_COLUMN_WIDTH),
        ],
    )
    .row_highlight_style(if active {
        theme::highlight_row_style()
    } else {
        Style::default()
    });
    frame.render_stateful_widget(table, header[1], &mut state);
    for (index, row_area) in visible_row_areas(header[1], entries.len(), state.offset(), 0) {
        click::add(
            row_area,
            Click::Module(click_kind::TRANSFER_ROW, index as u16, side_id),
        );
        let mark_area = Rect {
            x: row_area.x,
            y: row_area.y,
            width: MARK_COLUMN_WIDTH.min(row_area.width),
            height: row_area.height,
        };
        click::add(
            mark_area,
            Click::Module(click_kind::TRANSFER_MARK, index as u16, side_id),
        );
    }
}

fn render_transfer_direction(ts: &super::state::TransferState, frame: &mut Frame, area: Rect) {
    let upload = ts.direction == TransferDirection::Upload;
    let upload_width = UnicodeWidthStr::width(BTN_UPLOAD) as u16;
    let download_width = UnicodeWidthStr::width(BTN_DOWNLOAD) as u16;
    let cells = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(upload_width),
            Constraint::Min(0),
            Constraint::Length(download_width),
        ])
        .split(area);
    let button_style = Style::default()
        .fg(theme::cyan())
        .add_modifier(Modifier::BOLD);
    frame.render_widget(Paragraph::new(BTN_UPLOAD).style(button_style), cells[0]);
    click::add(cells[0], Click::Module(click_kind::TRANSFER_UPLOAD, 0, 0));
    let direction = if upload {
        LABEL_DIRECTION_UPLOAD
    } else {
        LABEL_DIRECTION_DOWNLOAD
    };
    frame.render_widget(
        Paragraph::new(direction).alignment(Alignment::Center),
        cells[1],
    );
    frame.render_widget(Paragraph::new(BTN_DOWNLOAD).style(button_style), cells[2]);
    click::add(cells[2], Click::Module(click_kind::TRANSFER_DOWNLOAD, 0, 0));
}

fn render_transfer_progress(ts: &super::state::TransferState, frame: &mut Frame, area: Rect) {
    let percent = match &ts.progress {
        Some(progress) if progress.total > 0 => {
            progress.transferred.saturating_mul(PERCENT_MAX) / progress.total
        }
        Some(progress) if progress.done => PERCENT_MAX,
        _ => 0,
    }
    .min(PERCENT_MAX);
    let is_error = ts.progress.as_ref().is_some_and(|p| p.is_error);
    let block = theme::panel_block(true)
        .title(Span::styled(
            PANEL_TRANSFER_PROGRESS,
            Style::default()
                .fg(if is_error {
                    theme::red()
                } else {
                    theme::cyan()
                })
                .add_modifier(Modifier::BOLD),
        ))
        .title(
            Line::from(Span::styled(
                format!("{percent}{LABEL_PERCENT_SUFFIX} "),
                Style::default().fg(if is_error {
                    theme::red()
                } else {
                    theme::green()
                }),
            ))
            .right_aligned(),
        );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(inner);
    let gauge = Gauge::default()
        .ratio(percent as f64 / PERCENT_MAX as f64)
        .gauge_style(Style::default().fg(if is_error {
            theme::red()
        } else {
            theme::green()
        }))
        .label(LABEL_EMPTY);
    frame.render_widget(gauge, chunks[0]);
    let detail = ts
        .progress
        .as_ref()
        .map(|p| p.message.as_str())
        .unwrap_or(LABEL_TRANSFER_IDLE);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            detail.to_string(),
            Style::default().fg(if is_error {
                theme::red()
            } else {
                theme::fg_muted()
            }),
        ))),
        chunks[1],
    );
}

fn render_transfer_hint(ts: &super::state::TransferState, frame: &mut Frame, area: Rect) {
    match &ts.path_input {
        Some(input) => {
            let hint = format!("{LABEL_TRANSFER_PATH_PREFIX}{input}{DIALOG_CURSOR}");
            render_buttons(
                frame,
                area,
                &[
                    Button::new(BTN_APPLY, click_kind::TRANSFER_APPLY_PATH),
                    Button::new(BTN_CANCEL, click_kind::DIALOG_CANCEL),
                ],
                &hint,
            );
        }
        None => render_buttons(
            frame,
            area,
            &[
                Button::new(BTN_UP, click_kind::TRANSFER_UP),
                Button::new(BTN_REFRESH, click_kind::TRANSFER_REFRESH),
                Button::new(BTN_CLOSE, click_kind::TRANSFER_CLOSE),
            ],
            LABEL_TRANSFER_HINT,
        ),
    }
}

/// Split a table body into one `Rect` per visible row for mouse hit testing.
/// Hit areas for the visible body rows of a table.
///
/// `area` must be the table's inner area (already excluding its block borders).
/// `header_rows` accounts for header lines rendered above the body, and `offset`
/// is the first visible body row (as tracked by `TableState::offset`).
fn visible_row_areas(
    area: Rect,
    total: usize,
    offset: usize,
    header_rows: u16,
) -> Vec<(usize, Rect)> {
    let height = area.height.saturating_sub(header_rows) as usize;
    if height == 0 || total == 0 {
        return Vec::new();
    }
    let start = offset.min(total);
    let end = (start + height).min(total);
    (start..end)
        .enumerate()
        .map(|(visible_idx, row_idx)| {
            (
                row_idx,
                Rect {
                    x: area.x,
                    y: area.y + header_rows + visible_idx as u16,
                    width: area.width,
                    height: 1,
                },
            )
        })
        .collect()
}
