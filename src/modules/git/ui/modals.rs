use super::super::{click_kind, constants::TITLE_REBASE_TODO};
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
fn add_buttons_row(
    modal_area: Rect,
    y_line: u16,
    buttons: &[(u16, u16)],
    click: impl Fn(usize) -> Click,
) {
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
    cherry_picking: bool,
    reverting: bool,
) {
    let modal_w = 58u16;
    let modal_area = theme::centered_rect(area, modal_w, 16);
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
    } else if cherry_picking {
        "Cherry-pick in progress"
    } else if reverting {
        "Revert in progress"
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
        opt("a", "Abort", theme::red(), "abort current operation"),
        opt("c", "Continue", theme::cyan(), "continue after resolving"),
        Line::from(""),
        Line::from(Span::styled(
            "   Esc / q cancel",
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    // Lines 0..3 are blank/file/state/blank; options are 4..8, cancel hint 10.
    for (row, action) in (4..=8).enumerate() {
        add_buttons_row(modal_area, row as u16, &[(0, 40)], |_| {
            Click::Module(click_kind::CONFLICT, action as u16, 0)
        });
    }
    add_buttons_row(modal_area, 10, &[(0, 40)], |_| {
        Click::Module(click_kind::CONFLICT, 4, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_interactive_rebase_modal(
    frame: &mut Frame,
    area: Rect,
    base: Option<&str>,
    items: &[crate::modules::git::rebase::RebaseTodoItem],
    selected: usize,
) {
    let modal_area = theme::centered_rect(area, 84, 22);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::magenta()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            TITLE_REBASE_TODO,
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ));

    let inner = theme::rounded_block().inner(modal_area);
    let footer_lines = 6u16;
    let visible = inner.height.saturating_sub(2 + footer_lines) as usize;
    let offset = selected.saturating_sub(visible.saturating_sub(1));
    let list_y = 2u16;

    let mut lines = vec![
        Line::from(vec![
            Span::styled("  Onto: ", Style::default().fg(theme::fg_muted())),
            Span::styled(
                base.unwrap_or(super::super::constants::CMD_REBASE_ROOT)
                    .to_string(),
                Style::default().fg(theme::cyan()),
            ),
        ]),
        Line::from(""),
    ];
    for (i, item) in items.iter().enumerate().skip(offset).take(visible) {
        let active = i == selected;
        let action_style = if active {
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::cyan())
        };
        lines.push(Line::from(vec![
            Span::styled(
                if active { " ▶ " } else { "   " },
                Style::default().fg(theme::yellow()),
            ),
            Span::styled(format!(" {:<7} ", item.action), action_style),
            Span::styled(
                format!("{} ", item.hash),
                Style::default().fg(theme::yellow()),
            ),
            Span::styled(
                item.message.as_deref().unwrap_or(&item.subject).to_string(),
                Style::default().fg(theme::fg()),
            ),
        ]));
        if active {
            add_buttons_row(
                modal_area,
                list_y + (i - offset) as u16,
                &[(0, inner.width)],
                |_| {
                    Click::Module(
                        click_kind::REBASE_SELECT,
                        i.min(u16::MAX as usize) as u16,
                        0,
                    )
                },
            );
        }
    }
    let footer_y = list_y + visible as u16;
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "  j/k:select  J/K:reorder  p/r/s/f/e/d:action  w:reword msg",
        Style::default().fg(theme::fg_muted()),
    )));
    lines.push(Line::from(vec![
        Span::styled(
            "  p ",
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("pick  ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            "r ",
            Style::default()
                .bg(theme::yellow())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("reword  ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            "s ",
            Style::default()
                .bg(theme::cyan())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("squash  ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            "f ",
            Style::default()
                .bg(theme::blue())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("fixup  ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            "e ",
            Style::default()
                .bg(theme::orange())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("edit  ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            "d ",
            Style::default()
                .bg(theme::red())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("drop", Style::default().fg(theme::fg_muted())),
    ]));
    lines.push(Line::from(vec![
        Span::styled(
            "  ↑/↓ ",
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("reorder   ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            " Enter ",
            Style::default()
                .bg(theme::magenta())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Run Rebase     ", Style::default().fg(theme::fg_muted())),
        Span::styled(
            " Esc ",
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Cancel", Style::default().fg(theme::fg_muted())),
    ]));
    lines.push(Line::from(""));
    let action_y = footer_y + 2;
    add_buttons_row(
        modal_area,
        action_y,
        &[(2, 12), (14, 14), (28, 14), (42, 12), (54, 12), (66, 10)],
        |idx| Click::Module(click_kind::REBASE_ACTION, idx as u16, 0),
    );
    add_buttons_row(modal_area, action_y + 1, &[(2, 8), (12, 8)], |idx| {
        Click::Module(click_kind::REBASE_MOVE, idx as u16, 0)
    });
    add_buttons_row(modal_area, action_y + 1, &[(34, 10), (48, 10)], |idx| {
        Click::Module(click_kind::REBASE_SUBMIT, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_reword_modal(frame: &mut Frame, area: Rect, buffer: &str) {
    let modal_area = theme::centered_rect(area, 68, 8);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::yellow()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ✎ Reword Commit ",
            Style::default()
                .fg(theme::yellow())
                .add_modifier(Modifier::BOLD),
        ));
    let lines = vec![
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
            "  Enter:Save  Esc:Cancel",
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    add_buttons_row(modal_area, 3, &[(1, 14)], |_| {
        Click::Module(click_kind::INPUT, 1, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_new_worktree_modal(frame: &mut Frame, area: Rect, buffer: &str) {
    let modal_area = theme::centered_rect(area, 70, 8);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::green()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⎇ Add Worktree ",
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ));
    let lines = vec![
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
            "  Enter:Add worktree at path  Esc:Cancel",
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    add_buttons_row(modal_area, 3, &[(1, 20)], |_| {
        Click::Module(click_kind::INPUT, 1, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_remove_worktree_modal(frame: &mut Frame, area: Rect, path: &str) {
    let msg = format!("Remove worktree '{path}'?");
    let modal_w = (msg.chars().count() as u16 + 8).max(46);
    let modal_area = theme::centered_rect(area, modal_w, 9);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            " ⚠ Remove Worktree ",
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
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}
