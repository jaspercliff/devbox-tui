use super::super::click_kind;
use crate::click::{self, Click};
use crate::theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

pub(super) fn render_commit_modal(frame: &mut Frame, area: Rect, buffer: &str) {
    let modal_area = theme::centered_rect(area, 66, 8);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::green()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⎇ Commit Message ",
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ));

    let input = if buffer.is_empty() {
        Span::styled(
            "describe your change...",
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
                    .bg(theme::green())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Commit     ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Cancel", Style::default().fg(theme::fg_muted())),
        ]),
    ];
    // Buttons sit on the 4th content line ("Enter Commit" / "Esc Cancel").
    add_buttons_row(modal_area, 3, &[(0, 9), (16, 8)], |idx| {
        Click::Module(click_kind::INPUT, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

/// Registers hit rects for buttons placed on a modal line. `y_line` is 0-based
/// within the modal's inner content; each `(x, width)` is relative to the
/// inner area.
fn add_buttons_row(modal_area: Rect, y_line: u16, buttons: &[(u16, u16)], click: impl Fn(usize) -> Click) {
    let inner = theme::rounded_block().inner(modal_area);
    for (i, (x, w)) in buttons.iter().enumerate() {
        click::add(
            Rect {
                x: inner.x.saturating_add(*x),
                y: inner.y.saturating_add(y_line),
                width: *w,
                height: 1,
            },
            click(i),
        );
    }
}

pub(super) fn render_discard_modal(frame: &mut Frame, area: Rect, path: &str) {
    let msg = format!("Discard changes in '{path}'?");
    let msg_w = msg.chars().count() as u16;
    let modal_w = (msg_w + 8).max(46);
    let modal_area = theme::centered_rect(area, modal_w, 9);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⚠ Confirm Discard ",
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
    add_buttons_row(modal_area, 3, &[(1, 3), (16, 9)], |idx| {
        Click::Module(click_kind::CONFIRM, if idx == 0 { 1 } else { 0 }, 0)
    });
    let p = Paragraph::new(lines).block(block);
    frame.render_widget(p, modal_area);
}

pub(super) fn render_new_branch_modal(frame: &mut Frame, area: Rect, buffer: &str) {
    let modal_area = theme::centered_rect(area, 62, 8);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⎇ New Git Branch ",
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let p = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  › ",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{buffer}▏"), Style::default().fg(theme::fg())),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  Enter:Create & Checkout  Esc:Cancel",
            Style::default().fg(theme::fg_muted()),
        )),
    ])
    .block(block);
    add_buttons_row(modal_area, 3, &[(1, 30)], |idx| {
        Click::Module(click_kind::INPUT, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(p, modal_area);
}

pub(super) fn render_stash_modal(frame: &mut Frame, area: Rect, buffer: &str) {
    let modal_area = theme::centered_rect(area, 62, 8);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::orange()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ▣ Stash Message ",
            Style::default()
                .fg(theme::orange())
                .add_modifier(Modifier::BOLD),
        ));

    let input = if buffer.is_empty() {
        Span::styled(
            "optional message...",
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
                    .bg(theme::orange())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Stash      ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                " Esc ",
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Cancel", Style::default().fg(theme::fg_muted())),
        ]),
    ];
    add_buttons_row(modal_area, 3, &[(1, 9), (18, 8)], |idx| {
        Click::Module(click_kind::INPUT, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_drop_stash_modal(frame: &mut Frame, area: Rect, index: usize) {
    let msg = format!("Drop stash@{{{index}}} permanently?");
    let modal_w = (msg.chars().count() as u16 + 8).max(46);
    let modal_area = theme::centered_rect(area, modal_w, 9);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⚠ Drop Stash ",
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
            Span::styled(" Drop        ", Style::default().fg(theme::fg_muted())),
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
    add_buttons_row(modal_area, 3, &[(1, 3), (16, 9)], |idx| {
        Click::Module(click_kind::CONFIRM, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_conflict_modal(
    frame: &mut Frame,
    area: Rect,
    path: &str,
    merging: bool,
    rebasing: bool,
) {
    let modal_w = 58u16;
    let modal_area = theme::centered_rect(area, modal_w, 14);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⚠ Resolve Conflict ",
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));

    let state_line = if merging {
        "Merge in progress"
    } else if rebasing {
        "Rebase in progress"
    } else {
        "Unmerged changes"
    };

    let opt = |key: &str, label: &str, color: Color, desc: &str| -> Line<'static> {
        Line::from(vec![
            Span::styled("   ", Style::default()),
            Span::styled(
                format!(" {key} "),
                Style::default()
                    .bg(color)
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {label:<14}"),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(desc.to_string(), Style::default().fg(theme::fg_muted())),
        ])
    };

    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  File: ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                path.to_string(),
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  State: ", Style::default().fg(theme::fg_muted())),
            Span::styled(state_line.to_string(), Style::default().fg(theme::orange())),
        ]),
        Line::from(""),
        opt(
            "o / 1",
            "Accept Ours",
            theme::green(),
            "keep current branch version",
        ),
        opt(
            "t / 2",
            "Accept Theirs",
            theme::blue(),
            "take incoming version",
        ),
        opt(
            "m / 3",
            "Mark Resolved",
            theme::green(),
            "git add (keep edits)",
        ),
        opt("a", "Abort", theme::red(), "abort merge / rebase"),
        Line::from(""),
        Line::from(Span::styled(
            "   Esc / q cancel",
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    // Lines 0..3 are blank/file/state/blank; options are 4..7, cancel hint 9.
    add_buttons_row(modal_area, 4, &[(0, 40)], |i| Click::Module(click_kind::CONFLICT, i as u16, 0));
    add_buttons_row(modal_area, 5, &[(0, 40)], |i| Click::Module(click_kind::CONFLICT, i as u16 + 1, 0));
    add_buttons_row(modal_area, 6, &[(0, 40)], |i| Click::Module(click_kind::CONFLICT, i as u16 + 2, 0));
    add_buttons_row(modal_area, 7, &[(0, 40)], |i| Click::Module(click_kind::CONFLICT, i as u16 + 3, 0));
    add_buttons_row(modal_area, 9, &[(0, 40)], |_| Click::Module(click_kind::CONFLICT, 4, 0));
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}
