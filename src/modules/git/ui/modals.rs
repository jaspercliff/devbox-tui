use super::super::constants::*;
use super::super::{
    click_kind,
    constants::{
        AI_HINT_BRANCH_IDLE, AI_HINT_BRANCH_PENDING, AI_HINT_COMMIT_IDLE, AI_HINT_COMMIT_PENDING,
        COMMIT_MODAL_PLACEHOLDER, INPUT_CURSOR, INPUT_OVERFLOW_MARKER, INPUT_PREFIX,
        STASH_MODAL_PLACEHOLDER, TITLE_REBASE_TODO,
    },
};
use crate::click::{self, Click};
use crate::theme;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

/// Rendered cell width of a string in the TUI (ASCII = 1, CJK / emoji = 2).
fn text_width(text: &str) -> usize {
    text.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
}

/// Visible part of a single-line input. The cursor always sits at the end, so
/// long text keeps its tail on screen and hides the head behind `…`; newlines
/// are flattened so a multi-line draft cannot break the one-line modal row.
pub(super) fn fit_input_tail(buffer: &str, inner_width: u16) -> String {
    let max_width =
        (inner_width as usize).saturating_sub(text_width(INPUT_PREFIX) + text_width(INPUT_CURSOR));
    let flat: String = buffer
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    if text_width(&flat) <= max_width {
        return flat;
    }
    let marker_width = text_width(INPUT_OVERFLOW_MARKER);
    if max_width <= marker_width {
        return String::new();
    }
    let mut kept: Vec<char> = Vec::new();
    let mut width = marker_width;
    for c in flat.chars().rev() {
        let cells = if c.is_ascii() { 1 } else { 2 };
        if width + cells > max_width {
            break;
        }
        kept.push(c);
        width += cells;
    }
    let mut out = String::from(INPUT_OVERFLOW_MARKER);
    out.extend(kept.into_iter().rev());
    out
}

pub(super) fn render_commit_modal(frame: &mut Frame, area: Rect, buffer: &str, ai_pending: bool) {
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

    let inner_width = block.inner(modal_area).width;
    let input = if buffer.is_empty() {
        Span::styled(
            COMMIT_MODAL_PLACEHOLDER,
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(
            fit_input_tail(buffer, inner_width),
            Style::default().fg(theme::fg()),
        )
    };
    let ai_hint = if ai_pending {
        AI_HINT_COMMIT_PENDING
    } else {
        AI_HINT_COMMIT_IDLE
    };
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                INPUT_PREFIX,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            input,
            Span::styled(
                INPUT_CURSOR,
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            ai_hint,
            Style::default().fg(theme::fg_muted()),
        )),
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
    // Buttons sit on the 5th content line ("Enter Commit" / "Esc Cancel").
    add_buttons_row(modal_area, 4, &[(0, 9), (16, 8)], |idx| {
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

pub(super) fn render_new_branch_modal(
    frame: &mut Frame,
    area: Rect,
    buffer: &str,
    ai_pending: bool,
) {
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
    let ai_hint = if ai_pending {
        AI_HINT_BRANCH_PENDING
    } else {
        AI_HINT_BRANCH_IDLE
    };
    let shown = fit_input_tail(buffer, block.inner(modal_area).width);
    let p = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                INPUT_PREFIX,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{shown}{INPUT_CURSOR}"),
                Style::default().fg(theme::fg()),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            ai_hint,
            Style::default().fg(theme::fg_muted()),
        )),
        Line::from(Span::styled(
            "  Enter:Create & Checkout  Esc:Cancel",
            Style::default().fg(theme::fg_muted()),
        )),
    ])
    .block(block);
    add_buttons_row(modal_area, 4, &[(1, 30)], |idx| {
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

    let inner_width = block.inner(modal_area).width;
    let input = if buffer.is_empty() {
        Span::styled(
            STASH_MODAL_PLACEHOLDER,
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(
            fit_input_tail(buffer, inner_width),
            Style::default().fg(theme::fg()),
        )
    };
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                INPUT_PREFIX,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            input,
            Span::styled(
                INPUT_CURSOR,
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
            "b",
            "Accept Both",
            theme::cyan(),
            "keep left and right sides",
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
    // Lines 0..3 are blank/file/state/blank; options are 4..9, cancel hint 11.
    let actions = [0u16, 1, 6, 2, 3, 5];
    for (i, action) in actions.into_iter().enumerate() {
        add_buttons_row(modal_area, 4 + i as u16, &[(0, 40)], |_| {
            Click::Module(click_kind::CONFLICT, action, 0)
        });
    }
    add_buttons_row(modal_area, 11, &[(0, 40)], |_| {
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
    let shown = fit_input_tail(buffer, block.inner(modal_area).width);
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                INPUT_PREFIX,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{shown}{INPUT_CURSOR}"),
                Style::default().fg(theme::fg()),
            ),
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
    let shown = fit_input_tail(buffer, block.inner(modal_area).width);
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled(
                INPUT_PREFIX,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{shown}{INPUT_CURSOR}"),
                Style::default().fg(theme::fg()),
            ),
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

pub(super) fn render_remove_worktree_modal(
    frame: &mut Frame,
    area: Rect,
    path: &str,
    branch: Option<&str>,
    unmerged: bool,
) {
    let clean_path = super::text::sanitize_line(path);
    let clean_branch = branch.map(super::text::sanitize_line);
    let msg = MSG_REMOVE_WORKTREE_QUESTION.replace(PH_PATH, &clean_path);
    let branch_line = clean_branch
        .as_deref()
        .map(|b| MSG_REMOVE_WORKTREE_BRANCH_LINE.replace(PH_BRANCH, b));
    let unmerged_line = if unmerged {
        clean_branch
            .as_deref()
            .map(|b| MSG_WORKTREE_BRANCH_UNMERGED.replace(PH_BRANCH, b))
    } else {
        None
    };
    let mut max_w = text_width(&msg).max(text_width(MSG_WORKTREE_REMOVE_WARNING));
    if let Some(line) = &branch_line {
        max_w = max_w.max(text_width(line));
    }
    if let Some(line) = &unmerged_line {
        max_w = max_w.max(text_width(line));
    }
    let modal_w = (max_w as u16 + 8).max(46);
    let modal_h = 11
        + if branch_line.is_some() { 2 } else { 0 }
        + if unmerged_line.is_some() { 2 } else { 0 };
    let modal_area = theme::centered_rect(area, modal_w, modal_h);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            TITLE_REMOVE_WORKTREE,
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let mut lines = vec![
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
                MSG_WORKTREE_REMOVE_WARNING,
                Style::default().fg(theme::yellow()),
            ),
        ]),
        Line::from(""),
    ];
    if let Some(branch_line) = branch_line {
        lines.push(Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(branch_line, Style::default().fg(theme::cyan())),
        ]));
        lines.push(Line::from(""));
    }
    if let Some(unmerged_line) = unmerged_line {
        lines.push(Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                unmerged_line,
                Style::default()
                    .fg(theme::red())
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(Line::from(""));
    }
    let buttons_line = lines.len() as u16;
    lines.push(Line::from(vec![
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
    ]));
    add_buttons_row(modal_area, buttons_line, &[(1, 3), (16, 9)], |idx| {
        Click::Module(click_kind::CONFIRM, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_remove_worktree_and_delete_branch_modal(
    frame: &mut Frame,
    area: Rect,
    branch: &str,
    path: &str,
    unmerged: bool,
) {
    let clean_branch = super::text::sanitize_line(branch);
    let clean_path = super::text::sanitize_line(path);
    let worktree_line = MSG_BRANCH_IN_WORKTREE_LINE.replace(PH_PATH, &clean_path);
    let warning = MSG_REMOVE_WORKTREE_AND_BRANCH_WARNING.replace(PH_BRANCH, &clean_branch);
    let unmerged_line =
        unmerged.then(|| MSG_WORKTREE_BRANCH_UNMERGED.replace(PH_BRANCH, &clean_branch));
    let mut max_w = text_width(&clean_branch)
        .max(text_width(&worktree_line))
        .max(text_width(&warning));
    if let Some(line) = &unmerged_line {
        max_w = max_w.max(text_width(line));
    }
    let modal_w = (max_w as u16 + MODAL_HORIZONTAL_PADDING).max(WORKTREE_ERROR_MODAL_MIN_WIDTH);
    let extra = if unmerged_line.is_some() { 2 } else { 0 };
    let modal_area = theme::centered_rect(area, modal_w, 14 + extra);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            TITLE_REMOVE_WORKTREE_AND_BRANCH,
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let mut lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                clean_branch,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(worktree_line, Style::default().fg(theme::yellow())),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(warning, Style::default().fg(theme::yellow())),
        ]),
        Line::from(""),
    ];
    if let Some(unmerged_line) = unmerged_line {
        lines.push(Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                unmerged_line,
                Style::default()
                    .fg(theme::red())
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(Line::from(""));
    }
    let buttons_line = lines.len() as u16;
    lines.push(Line::from(vec![
        Span::styled("  ", Style::default()),
        Span::styled(
            " y ",
            Style::default()
                .bg(theme::red())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            LABEL_REMOVE_AND_DELETE_CONFIRM,
            Style::default().fg(theme::fg_muted()),
        ),
        Span::styled(
            " n / Esc ",
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Cancel", Style::default().fg(theme::fg_muted())),
    ]));
    add_buttons_row(modal_area, buttons_line, &[(1, 3), (24, 9)], |idx| {
        Click::Module(click_kind::CONFIRM, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_worktree_error_modal(frame: &mut Frame, area: Rect, path: &str, reason: &str) {
    render_reason_modal(frame, area, TITLE_WORKTREE_REMOVE_BLOCKED, path, reason);
}

pub(super) fn render_branch_error_modal(frame: &mut Frame, area: Rect, branch: &str, reason: &str) {
    render_reason_modal(frame, area, TITLE_BRANCH_DELETE_BLOCKED, branch, reason);
}

pub(super) fn render_auth_error_modal(frame: &mut Frame, area: Rect, subject: &str, reason: &str) {
    render_reason_modal(frame, area, TITLE_GIT_AUTH_FAILED, subject, reason);
}

fn render_reason_modal(frame: &mut Frame, area: Rect, title: &str, subject: &str, reason: &str) {
    let clean_subject = super::text::sanitize_line(subject);
    let clean_reason = super::text::sanitize_line(reason);
    let reason_width = clean_reason
        .lines()
        .map(text_width)
        .max()
        .unwrap_or_default();
    let modal_w = (text_width(&clean_subject).max(reason_width) as u16 + MODAL_HORIZONTAL_PADDING)
        .max(WORKTREE_ERROR_MODAL_MIN_WIDTH);
    let modal_area = theme::centered_rect(area, modal_w, WORKTREE_ERROR_MODAL_HEIGHT);
    frame.render_widget(Clear, modal_area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title,
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(modal_area);
    frame.render_widget(block, modal_area);

    let content_height = inner.height.saturating_sub(WORKTREE_ERROR_FOOTER_HEIGHT);
    let content_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: content_height,
    };
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                clean_subject,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(clean_reason, Style::default().fg(theme::yellow())),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }),
        content_area,
    );

    let hint_area = Rect {
        x: inner.x,
        y: inner.y + content_height,
        width: inner.width,
        height: 1,
    };
    let hint = Line::from(vec![
        Span::styled(
            HINT_WORKTREE_REMOVE_CLOSE,
            Style::default()
                .bg(theme::border_inactive())
                .fg(theme::fg())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            LABEL_WORKTREE_REMOVE_CLOSE,
            Style::default().fg(theme::fg_muted()),
        ),
        Span::styled(
            HINT_WORKTREE_REMOVE_COPY,
            Style::default().fg(theme::fg_muted()),
        ),
    ]);
    click::add(hint_area, Click::Module(click_kind::CONFIRM, 0, 0));
    frame.render_widget(Paragraph::new(hint), hint_area);
}

pub(super) fn render_prompt_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    prefix: &str,
    buffer: &str,
    hint: &str,
) {
    let modal_area = theme::centered_rect(area, 64, 8);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title.to_string(),
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let shown = fit_input_tail(buffer, block.inner(modal_area).width);
    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            format!("  {prefix}"),
            Style::default().fg(theme::fg_muted()),
        )),
        Line::from(vec![
            Span::styled(
                INPUT_PREFIX,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{shown}{INPUT_CURSOR}"),
                Style::default().fg(theme::fg()),
            ),
        ]),
        Line::from(Span::styled(
            hint.to_string(),
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    lines.push(Line::from(""));
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_filter_modal(
    frame: &mut Frame,
    area: Rect,
    target: super::super::state::FilterTarget,
    buffer: &str,
) {
    let prefix = match target {
        super::super::state::FilterTarget::Branch => MSG_BRANCH_FILTER,
        super::super::state::FilterTarget::Log => MSG_LOG_FILTER,
    };
    render_prompt_modal(frame, area, TITLE_FILTER, prefix, buffer, FILTER_HINT);
}

pub(super) fn render_reset_menu_modal(frame: &mut Frame, area: Rect, hash: &str) {
    let modal_area = theme::centered_rect(area, 64, 12);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            TITLE_RESET_MENU,
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let option = |key: &str, label: &str, desc: &str| -> Line<'static> {
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                key.to_string(),
                Style::default()
                    .bg(theme::red())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {label:<8}"),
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
            Span::styled(
                format!("  {RESET_MENU_HEADER}"),
                Style::default().fg(theme::fg_muted()),
            ),
            Span::styled(
                hash.to_string(),
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        option(RESET_MENU_SOFT_KEY, LABEL_RESET_SOFT, LABEL_RESET_SOFT_DESC),
        option(
            RESET_MENU_MIXED_KEY,
            LABEL_RESET_MIXED,
            LABEL_RESET_MIXED_DESC,
        ),
        option(RESET_MENU_HARD_KEY, LABEL_RESET_HARD, LABEL_RESET_HARD_DESC),
        Line::from(""),
        Line::from(Span::styled(
            RESET_MENU_HINT,
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_new_choice_modal(frame: &mut Frame, area: Rect) {
    let modal_area = theme::centered_rect(area, 66, 10);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::cyan()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            TITLE_NEW_CHOICE,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    let option = |key: &str, label: &str, desc: &str| -> Line<'static> {
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                format!(" {key} "),
                Style::default()
                    .bg(theme::cyan())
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
        option(
            NEW_CHOICE_BRANCH_KEY,
            LABEL_NEW_CHOICE_BRANCH,
            DESC_NEW_CHOICE_BRANCH,
        ),
        option(
            NEW_CHOICE_WORKTREE_KEY,
            LABEL_NEW_CHOICE_WORKTREE,
            DESC_NEW_CHOICE_WORKTREE,
        ),
        Line::from(""),
        Line::from(Span::styled(
            NEW_CHOICE_HINT,
            Style::default().fg(theme::fg_muted()),
        )),
    ];
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_confirm_simple_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    prompt: &str,
    yes_label: &str,
    no_label: &str,
) {
    let modal_w = (prompt.chars().count() as u16 + 8).max(48);
    let modal_area = theme::centered_rect(area, modal_w, 9);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::red()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Span::styled(
            title.to_string(),
            Style::default()
                .fg(theme::red())
                .add_modifier(Modifier::BOLD),
        ));
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                prompt.to_string(),
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                yes_label.to_string(),
                Style::default()
                    .bg(theme::red())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(MODAL_CONFIRM_LABEL, Style::default().fg(theme::fg_muted())),
            Span::styled(
                no_label.to_string(),
                Style::default()
                    .bg(theme::border_inactive())
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(MODAL_CANCEL_LABEL, Style::default().fg(theme::fg_muted())),
        ]),
    ];
    add_buttons_row(modal_area, 3, &[(1, 3), (16, 9)], |idx| {
        Click::Module(click_kind::CONFIRM, if idx == 0 { 1 } else { 0 }, 0)
    });
    frame.render_widget(Paragraph::new(lines).block(block), modal_area);
}

pub(super) fn render_viewer_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    text: &str,
    scroll: usize,
) {
    let modal_area = theme::centered_rect(
        area,
        area.width.saturating_sub(6),
        area.height.saturating_sub(4),
    );
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::magenta()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Line::from(vec![
            Span::styled(
                title.to_string(),
                Style::default()
                    .fg(theme::magenta())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(VIEWER_HINT, Style::default().fg(theme::fg_muted())),
        ]));
    let inner = block.inner(modal_area);
    let shown = if text.is_empty() {
        VIEWER_EMPTY_LOADING
    } else {
        text
    };
    let max_scroll = shown.lines().count().saturating_sub(inner.height as usize);
    let scroll = scroll.min(max_scroll) as u16;
    frame.render_widget(
        Paragraph::new(shown)
            .style(Style::default().fg(theme::fg()))
            .block(block)
            .scroll((scroll, 0)),
        modal_area,
    );
}

pub(super) fn render_conflict_edit_modal(
    frame: &mut Frame,
    area: Rect,
    path: &str,
    title: &str,
    buffer: &str,
) {
    let modal_area = theme::centered_rect(area, 78, 20);
    frame.render_widget(Clear, modal_area);
    click::add(modal_area, Click::ModalOverlay);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::yellow()))
        .style(Style::default().bg(theme::bg_float()))
        .title(Line::from(vec![
            Span::styled(
                title.to_string(),
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" {path}"), Style::default().fg(theme::fg_muted())),
        ]));
    let inner = block.inner(modal_area);
    let mut lines: Vec<Line> = buffer
        .split('\n')
        .map(|l| {
            Line::from(Span::styled(
                l.to_string(),
                Style::default().fg(theme::fg()),
            ))
        })
        .collect();
    if let Some(last) = lines.last_mut() {
        last.spans.push(Span::styled(
            INPUT_CURSOR,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ));
    }
    let visible = inner.height as usize;
    if visible > 0 && lines.len() > visible {
        lines = lines.split_off(lines.len() - visible);
    }
    let mut all = vec![Line::from(Span::styled(
        CONFLICT_EDIT_HINT,
        Style::default().fg(theme::fg_muted()),
    ))];
    all.extend(lines);
    frame.render_widget(Paragraph::new(all).block(block), modal_area);
}
