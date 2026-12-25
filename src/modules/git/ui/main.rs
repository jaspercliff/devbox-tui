use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph, Wrap},
};

use super::super::{click_kind, GitFocus, GitInputMode, GitModule, GitSubTab};
use super::modals::{
    render_commit_modal, render_conflict_modal, render_discard_modal, render_drop_stash_modal,
    render_new_branch_modal, render_stash_modal,
};
use crate::click::{self, Click};
use crate::theme;

pub fn render_git(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    if !module.is_repo {
        let msg = module
            .repo_error
            .as_deref()
            .unwrap_or("Not inside a Git repository. Press 'r' to retry.");
        let p = Paragraph::new(msg)
            .style(Style::default().fg(theme::red()))
            .block(theme::rounded_block().title(Line::from(vec![
                Span::styled(
                    " ⎇ ",
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "Git ",
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("· not a repository ", Style::default().fg(theme::fg_muted())),
            ])));
        frame.render_widget(p, area);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    render_header(module, frame, chunks[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(chunks[1]);

    // Pane backgrounds; rows and modal regions are added later and win.
    click::add(body[0], Click::Module(click_kind::PANE, 0, 0));
    click::add(body[1], Click::Module(click_kind::PANE, 1, 0));

    render_list_pane(module, frame, body[0]);
    render_detail_pane(module, frame, body[1]);

    match &module.input_mode {
        GitInputMode::CommitPrompt { buffer } => render_commit_modal(frame, area, buffer),
        GitInputMode::StashPrompt { buffer } => render_stash_modal(frame, area, buffer),
        GitInputMode::NewBranchPrompt { buffer } => render_new_branch_modal(frame, area, buffer),
        GitInputMode::ConfirmDiscard { path, .. } => render_discard_modal(frame, area, path),
        GitInputMode::ConfirmDropStash { index } => render_drop_stash_modal(frame, area, *index),
        GitInputMode::ConflictMenu { path } => render_conflict_modal(
            frame,
            area,
            path,
            module.merge_in_progress,
            module.rebase_in_progress,
        ),
        GitInputMode::Normal => {}
    }
}

fn pill(label: String, active: bool) -> Span<'static> {
    Span::styled(format!(" {label} "), theme::pill_style(active))
}

fn render_header(module: &GitModule, frame: &mut Frame, area: Rect) {
    let sep = Span::styled(" │ ", Style::default().fg(theme::border_inactive()));

    let mut spans = vec![
        Span::raw(" "),
        Span::styled(
            format!(" ⎇ {} ", module.repo_name),
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            format!(" {} ", module.branch),
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
    ];

    let conflicts = module.conflicted_count();
    if conflicts > 0 {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            format!(
                " ⚠ {conflicts} conflict{} ",
                if conflicts == 1 { "" } else { "s" }
            ),
            Style::default()
                .bg(theme::red())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if module.merge_in_progress {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            " merging ",
            Style::default()
                .bg(theme::orange())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if module.rebase_in_progress {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            " rebasing ",
            Style::default()
                .bg(theme::orange())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }

    spans.extend([
        sep.clone(),
        pill(
            format!("F Files {}", module.files.len()),
            module.sub_tab == GitSubTab::Files,
        ),
        Span::raw(" "),
        pill(
            format!("B Branches {}", module.branches.len()),
            module.sub_tab == GitSubTab::Branches,
        ),
        Span::raw(" "),
        pill(
            format!("L Log {}", module.commits.len()),
            module.sub_tab == GitSubTab::Log,
        ),
        Span::raw(" "),
        pill(
            format!("S Stashes {}", module.stashes.len()),
            module.sub_tab == GitSubTab::Stashes,
        ),
        sep,
        Span::styled(
            "s:Stash · c:Commit · n/p:Page · C:Conflict",
            Style::default().fg(theme::fg_muted()),
        ),
    ]);

    // Register hit rects for the sub-tab pills on the header's inner line.
    let labels = [
        format!(" F Files {} ", module.files.len()),
        format!(" B Branches {} ", module.branches.len()),
        format!(" L Log {} ", module.commits.len()),
        format!(" S Stashes {} ", module.stashes.len()),
    ];
    let inner = theme::rounded_block().inner(area);
    let prefix = 1
        + format!(" ⎇ {} ", module.repo_name).chars().count()
        + 1
        + format!(" {} ", module.branch).chars().count()
        + 1
        + 3; // " │ "
    let mut tx = inner.x.saturating_add(prefix as u16);
    for (idx, label) in labels.iter().enumerate() {
        let w = label.chars().count() as u16;
        click::add(
            Rect {
                x: tx,
                y: inner.y,
                width: w,
                height: 1,
            },
            Click::Module(click_kind::SUB_TAB, idx as u16, 0),
        );
        tx = tx.saturating_add(w + 1);
    }

    let block = theme::rounded_block().border_style(Style::default().fg(theme::border_inactive()));
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

fn list_title(
    icon: &str,
    label: &str,
    count: usize,
    color: Color,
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
                .fg(theme::fg_muted())
                .add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(spans)
}

fn empty_hint(text: &str) -> ListItem<'static> {
    ListItem::new(vec![
        Line::from(""),
        Line::from(Span::styled(
            format!(" ✦ {text}"),
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )),
    ])
}

/// Registers one hit rect per visible list row. Mirrors ratatui's `List`
/// scrolling: the offset is the minimum index that keeps the selected row
/// inside the `inner` viewport.
fn add_list_row_hits(area: Rect, selected: Option<usize>, len: usize, row_h: u16) {
    let inner = theme::panel_block(false).inner(area);
    let visible = (inner.height / row_h.max(1)) as usize;
    if visible == 0 || len == 0 {
        return;
    }
    let offset = match selected {
        Some(s) if s >= visible => s + 1 - visible,
        _ => 0,
    }
    .min(len.saturating_sub(1));
    for (i, idx) in (offset..len).take(visible).enumerate() {
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add((i as u16).saturating_mul(row_h)),
                width: inner.width,
                height: row_h,
            },
            Click::Module(click_kind::ROW, idx.min(u16::MAX as usize) as u16, 0),
        );
    }
}

fn render_list_pane(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitFocus::List;

    match module.sub_tab {
        GitSubTab::Files => {
            let row_h = 1u16;
            add_list_row_hits(area, module.file_state.selected(), module.files.len(), row_h);
            let items: Vec<ListItem> = if module.files.is_empty() {
                vec![empty_hint("工作区干净，没有改动")]
            } else {
                module
                    .files
                    .iter()
                    .map(|f| {
                        let color = if f.is_conflicted() {
                            theme::red()
                        } else if f.is_staged() {
                            theme::green()
                        } else if f.is_untracked() {
                            theme::cyan()
                        } else {
                            theme::yellow()
                        };
                        let mut spans = vec![Span::styled(
                            format!(" {} ", f.badge()),
                            Style::default()
                                .bg(color)
                                .fg(theme::bg())
                                .add_modifier(Modifier::BOLD),
                        )];
                        if f.is_conflicted() {
                            spans.push(Span::raw(" "));
                            spans.push(Span::styled(
                                " conflict ",
                                Style::default()
                                    .bg(theme::bg_highlight())
                                    .fg(theme::red())
                                    .add_modifier(Modifier::BOLD),
                            ));
                        }
                        if f.is_staged() {
                            spans.push(Span::raw(" "));
                            spans.push(Span::styled(
                                " staged ",
                                Style::default()
                                    .bg(theme::bg_highlight())
                                    .fg(theme::green())
                                    .add_modifier(Modifier::BOLD),
                            ));
                        }
                        spans.push(Span::styled(
                            format!(" {}", f.path),
                            Style::default().fg(theme::fg()),
                        ));
                        ListItem::new(Line::from(spans))
                    })
                    .collect()
            };

            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    "±",
                    "Changed Files",
                    module.files.len(),
                    theme::yellow(),
                    Some("Space:Stage c:Commit d:Discard"),
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.file_state);
        }
        GitSubTab::Branches => {
            add_list_row_hits(area, module.branch_state.selected(), module.branches.len(), 1);
            let items: Vec<ListItem> = if module.branches.is_empty() {
                vec![empty_hint("没有分支")]
            } else {
                module
                    .branches
                    .iter()
                    .map(|b| {
                        if b.is_current {
                            ListItem::new(Line::from(vec![
                                Span::styled(
                                    " ● ",
                                    Style::default()
                                        .fg(theme::green())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    b.name.clone(),
                                    Style::default()
                                        .fg(theme::green())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::raw(" "),
                                Span::styled(
                                    " current ",
                                    Style::default()
                                        .bg(theme::green())
                                        .fg(theme::bg())
                                        .add_modifier(Modifier::BOLD),
                                ),
                            ]))
                        } else {
                            ListItem::new(Line::from(vec![
                                Span::styled("   ", Style::default()),
                                Span::styled(b.name.clone(), Style::default().fg(theme::fg())),
                            ]))
                        }
                    })
                    .collect()
            };

            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    "⎇",
                    "Branches",
                    module.branches.len(),
                    theme::cyan(),
                    Some("Enter:Checkout"),
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.branch_state);
        }
        GitSubTab::Log => {
            // Each commit entry is two lines tall.
            add_list_row_hits(area, module.commit_state.selected(), module.commits.len(), 2);
            let items: Vec<ListItem> = if module.commits.is_empty() {
                vec![empty_hint("没有提交记录")]
            } else {
                module
                    .commits
                    .iter()
                    .map(|c| {
                        ListItem::new(vec![
                            Line::from(vec![
                                Span::styled(
                                    format!(" {} ", c.hash),
                                    Style::default()
                                        .bg(theme::bg_highlight())
                                        .fg(theme::yellow())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!(" {}", c.subject),
                                    Style::default().fg(theme::fg()),
                                ),
                            ]),
                            Line::from(Span::styled(
                                format!("   {}", c.date),
                                Style::default().fg(theme::fg_muted()),
                            )),
                        ])
                    })
                    .collect()
            };

            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    "◈",
                    "Commit Log",
                    module.commits.len(),
                    theme::magenta(),
                    None,
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.commit_state);
        }
        GitSubTab::Stashes => {
            add_list_row_hits(area, module.stash_state.selected(), module.stashes.len(), 1);
            let items: Vec<ListItem> = if module.stashes.is_empty() {
                vec![empty_hint("没有 stash，按 s 暂存当前改动")]
            } else {
                module
                    .stashes
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        ListItem::new(Line::from(vec![
                            Span::styled(
                                format!(" stash@{{{}}} ", s.index),
                                Style::default()
                                    .bg(theme::bg_highlight())
                                    .fg(theme::orange())
                                    .add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(
                                format!(" {}", s.message),
                                Style::default().fg(if i == 0 {
                                    theme::fg()
                                } else {
                                    theme::fg_muted()
                                }),
                            ),
                        ]))
                    })
                    .collect()
            };

            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    "▣",
                    "Stashes",
                    module.stashes.len(),
                    theme::orange(),
                    Some("Enter:Apply u:Pop d:Drop"),
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.stash_state);
        }
    }
}

fn render_detail_pane(module: &GitModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitFocus::Detail;
    let (icon, label, color) = match module.sub_tab {
        GitSubTab::Files => ("±", "Diff", theme::green()),
        GitSubTab::Branches => ("⎇", "Branch Info", theme::cyan()),
        GitSubTab::Log => ("◈", "Commit Show", theme::magenta()),
        GitSubTab::Stashes => ("▣", "Stash Diff", theme::orange()),
    };

    let mut title_spans = vec![
        Span::styled(
            format!(" {icon} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{label} "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ];
    if module.detail_pages > 1 {
        title_spans.push(Span::styled(
            format!(
                " · page {}/{} · n/p ",
                module.detail_page + 1,
                module.detail_pages
            ),
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::BOLD),
        ));
    } else if module.detail_line_count() > 0 {
        title_spans.push(Span::styled(
            format!(" · {} lines ", module.detail_line_count()),
            Style::default().fg(theme::fg_muted()),
        ));
    }

    let block = theme::panel_block(active).title(Line::from(title_spans));

    if module.detail_text.is_empty() {
        let p = Paragraph::new("Select an item to view details.")
            .style(Style::default().fg(theme::fg_muted()))
            .block(block);
        frame.render_widget(p, area);
        return;
    }

    let all_lines: Vec<&str> = module.detail_text.lines().collect();
    let start = if module.detail_pages > 1 {
        (module.detail_page * module.detail_page_size as usize).min(all_lines.len())
    } else {
        0
    };
    let visible: Vec<&str> = if module.detail_pages > 1 {
        all_lines[start..]
            .iter()
            .take(module.detail_page_size as usize)
            .copied()
            .collect()
    } else {
        all_lines
    };

    let mut lines: Vec<Line> = Vec::with_capacity(visible.len());
    let mut old_file = false;
    let mut new_file = false;
    for l in visible {
        lines.push(highlight_diff_line(l, &mut old_file, &mut new_file));
    }

    let p = Paragraph::new(lines)
        .block(block)
        .scroll((module.detail_scroll, 0))
        .wrap(Wrap { trim: false });
    frame.render_widget(p, area);
}

use super::highlight::highlight_diff_line;
