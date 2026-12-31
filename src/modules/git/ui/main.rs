use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::super::client::{BranchKind, LogRefSide};
use super::super::compare::{FileRow, basename, build_status_file_rows};
use super::super::{GitFocus, GitInputMode, GitModule, GitSubTab, click_kind, constants::*};
use super::blame::blame_lines;
use super::compare::{render_compare, render_conflict};
use super::graph::graph_list_item;
use super::hunk::hunk_stage_lines;
use super::log::render_log_detail;
use super::modals::{
    render_auth_error_modal, render_branch_error_modal, render_commit_modal,
    render_confirm_simple_modal, render_conflict_edit_modal, render_conflict_modal,
    render_discard_modal, render_drop_stash_modal, render_filter_modal,
    render_interactive_rebase_modal, render_new_branch_modal, render_new_choice_modal,
    render_new_worktree_modal, render_prompt_modal, render_remove_worktree_and_delete_branch_modal,
    render_remove_worktree_modal, render_reset_menu_modal, render_reword_modal, render_stash_modal,
    render_viewer_modal, render_worktree_error_modal,
};
use super::text::sanitize_line;
use crate::click::{self, Click};
use crate::theme;

const TAB_DEFS: [(GitSubTab, &str); 4] = [
    (GitSubTab::Files, TAB_TITLE_FILES),
    (GitSubTab::Branches, TAB_TITLE_BRANCHES),
    (GitSubTab::Stashes, TAB_TITLE_STASHES),
    (GitSubTab::Worktrees, LABEL_WORKTREES),
];

pub fn render_git(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    if !module.is_repo {
        let msg = module.repo_error.as_deref().unwrap_or(LABEL_NOT_REPO);
        let p = Paragraph::new(msg)
            .style(Style::default().fg(theme::red()))
            .block(theme::rounded_block().title(Line::from(vec![
            Span::styled(
                format!(" {ICON_GIT} "),
                Style::default()
                    .fg(theme::magenta())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                TITLE_GIT,
                Style::default()
                    .fg(theme::magenta())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(TITLE_GIT_NOT_REPO, Style::default().fg(theme::fg_muted())),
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
        .constraints([
            Constraint::Percentage(CMP_LAYOUT_SIDEBAR_PERCENT),
            Constraint::Percentage(CMP_LAYOUT_DETAIL_PERCENT),
        ])
        .split(chunks[1]);

    // Stacked sidebar (Files / Branches / secondary) + full-height diff pane.
    let sidebar = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(CMP_SIDEBAR_FILES_PERCENT),
            Constraint::Percentage(CMP_SIDEBAR_BRANCHES_PERCENT),
            Constraint::Min(0),
        ])
        .split(body[0]);

    click::add(
        body[1],
        Click::Module(click_kind::PANE, click_kind::PANE_DETAIL, 0),
    );
    render_detail_pane(module, frame, body[1]);

    click::add(
        sidebar[0],
        Click::Module(click_kind::PANE, click_kind::PANE_FILES, 0),
    );
    render_sidebar_pane(module, frame, sidebar[0], GitSubTab::Files);

    click::add(
        sidebar[1],
        Click::Module(click_kind::PANE, click_kind::PANE_BRANCHES, 0),
    );
    render_sidebar_pane(module, frame, sidebar[1], GitSubTab::Branches);

    click::add(
        sidebar[2],
        Click::Module(click_kind::PANE, click_kind::PANE_EXTRA, 0),
    );
    render_sidebar_pane(module, frame, sidebar[2], module.sidebar_extra_tab());

    match &module.input_mode {
        GitInputMode::CommitPrompt { buffer } => {
            render_commit_modal(frame, area, buffer, module.ai_pending)
        }
        GitInputMode::StashPrompt { buffer } => render_stash_modal(frame, area, buffer),
        GitInputMode::NewBranchPrompt { buffer } => {
            render_new_branch_modal(frame, area, buffer, module.ai_pending)
        }
        GitInputMode::NewChoiceMenu => render_new_choice_modal(frame, area),
        GitInputMode::ConfirmDiscard { path, .. } => render_discard_modal(frame, area, path),
        GitInputMode::ConfirmDropStash { index } => render_drop_stash_modal(frame, area, *index),
        GitInputMode::ConflictMenu { path } => render_conflict_modal(
            frame,
            area,
            path,
            module.merge_in_progress,
            module.rebase_in_progress,
            module.cherry_pick_in_progress,
            module.revert_in_progress,
        ),
        GitInputMode::InteractiveRebase {
            base,
            items,
            selected,
        } => render_interactive_rebase_modal(frame, area, base.as_deref(), items, *selected),
        GitInputMode::RewordPrompt { buffer, .. } => render_reword_modal(frame, area, buffer),
        GitInputMode::NewWorktreePrompt { buffer } => {
            render_new_worktree_modal(frame, area, buffer)
        }
        GitInputMode::ConfirmRemoveWorktree {
            path,
            branch,
            unmerged,
        } => render_remove_worktree_modal(frame, area, path, branch.as_deref(), *unmerged),
        GitInputMode::ConfirmRemoveWorktreeAndDeleteBranch {
            path,
            branch,
            unmerged,
        } => render_remove_worktree_and_delete_branch_modal(frame, area, branch, path, *unmerged),
        GitInputMode::WorktreeError { path, reason } => {
            render_worktree_error_modal(frame, area, path, reason)
        }
        GitInputMode::BranchError { branch, reason } => {
            render_branch_error_modal(frame, area, branch, reason)
        }
        GitInputMode::AuthError { subject, reason } => {
            render_auth_error_modal(frame, area, subject, reason)
        }
        GitInputMode::FilterPrompt { target, buffer } => {
            render_filter_modal(frame, area, *target, buffer)
        }
        GitInputMode::RenameBranchPrompt { old: _, buffer } => render_prompt_modal(
            frame,
            area,
            TITLE_RENAME_BRANCH,
            PROMPT_RENAME_BRANCH_LABEL,
            buffer,
            PROMPT_RENAME_BRANCH_HINT,
        ),
        GitInputMode::NewTagPrompt { base, buffer } => {
            let prefix = base
                .as_ref()
                .map(|b| format!("{PROMPT_NEW_TAG_BASE_LABEL}{b}"))
                .unwrap_or_default();
            render_prompt_modal(frame, area, TITLE_NEW_TAG, &prefix, buffer, PROMPT_TAG_HINT)
        }
        GitInputMode::NewBranchFromPrompt { base, buffer } => {
            let prefix = format!("{PROMPT_NEW_BRANCH_FROM_LABEL}{base}");
            render_prompt_modal(
                frame,
                area,
                TITLE_NEW_BRANCH_FROM,
                &prefix,
                buffer,
                PROMPT_NEW_BRANCH_FROM_HINT,
            )
        }
        GitInputMode::ResetMenu { hash } => render_reset_menu_modal(frame, area, hash),
        GitInputMode::ConfirmUndoCommit => render_confirm_simple_modal(
            frame,
            area,
            TITLE_UNDO_COMMIT,
            MSG_UNDO_PROMPT,
            LABEL_FORCE_PUSH_YES,
            LABEL_FORCE_PUSH_NO,
        ),
        GitInputMode::ConfirmForcePush => render_confirm_simple_modal(
            frame,
            area,
            TITLE_FORCE_PUSH,
            MSG_FORCE_PUSH_PROMPT,
            LABEL_FORCE_PUSH_YES,
            LABEL_FORCE_PUSH_NO,
        ),
        GitInputMode::ConfirmSetUpstream { branch } => {
            let prompt = format!("{MSG_SET_UPSTREAM_PROMPT}{branch}");
            render_confirm_simple_modal(
                frame,
                area,
                TITLE_SET_UPSTREAM,
                &prompt,
                LABEL_FORCE_PUSH_YES,
                LABEL_FORCE_PUSH_NO,
            )
        }
        GitInputMode::Viewer {
            title,
            text,
            scroll,
        } => render_viewer_modal(frame, area, title, text, *scroll),
        GitInputMode::ConflictEdit { path, pane, buffer } => {
            render_conflict_edit_modal(frame, area, path, pane.edit_title(), buffer)
        }
        GitInputMode::Normal => {}
    }
}

fn display_width(s: &str) -> u16 {
    s.chars()
        .map(|c| if c.is_ascii() { 1 } else { 2 })
        .sum::<usize>() as u16
}

fn char_width(c: char) -> u16 {
    if c.is_ascii() { 1 } else { 2 }
}

/// Shorten `text` to at most `max_width` terminal cells, eliding its middle
/// with `…`. Path-like values keep the leading namespace and the trailing
/// segments (which is what distinguishes long branch names sharing a prefix).
pub(super) fn truncate_middle(text: &str, max_width: u16) -> String {
    if display_width(text) <= max_width {
        return text.to_string();
    }
    let ellipsis_width = display_width(TRUNCATION_ELLIPSIS);
    if max_width < ellipsis_width {
        return String::new();
    }
    let budget = (max_width - ellipsis_width) as usize;
    let chars: Vec<char> = text.chars().collect();

    // Head: about a third of the budget, ending at a path separator when
    // possible so the first namespace stays intact.
    let head_target = budget / 3;
    let mut head_end = 0usize;
    let mut head_used = 0usize;
    for (idx, &c) in chars.iter().enumerate() {
        let w = char_width(c) as usize;
        if head_used + w > head_target {
            break;
        }
        head_used += w;
        head_end = idx + 1;
    }
    if let Some(pos) = chars[..head_end]
        .iter()
        .rposition(|&c| c == TREE_PATH_SEPARATOR)
    {
        head_end = pos + 1;
        head_used = chars[..head_end]
            .iter()
            .map(|&c| char_width(c) as usize)
            .sum();
    }

    // Tail: use the remaining budget, then drop a partially cut leading
    // segment so the visible part starts at a separator.
    let tail_target = budget.saturating_sub(head_used);
    let mut tail_start = chars.len();
    let mut tail_used = 0usize;
    for idx in (0..chars.len()).rev() {
        if idx < head_end {
            break;
        }
        let w = char_width(chars[idx]) as usize;
        if tail_used + w > tail_target {
            break;
        }
        tail_used += w;
        tail_start = idx;
    }
    let rel = chars[tail_start..]
        .iter()
        .position(|&c| c == TREE_PATH_SEPARATOR)
        .unwrap_or(0);
    if rel > 0 {
        tail_start += rel;
    }

    let mut out = String::new();
    out.extend(&chars[..head_end]);
    out.push_str(TRUNCATION_ELLIPSIS);
    out.extend(&chars[tail_start..]);
    out
}

fn pill(label: &str, active: bool) -> Span<'static> {
    Span::styled(format!(" {label} "), theme::pill_style(active))
}

fn push_styled(spans: &mut Vec<Span<'static>>, cursor: &mut u16, span: Span<'static>) {
    *cursor = cursor.saturating_add(display_width(&span.content));
    spans.push(span);
}

fn render_header(module: &GitModule, frame: &mut Frame, area: Rect) {
    let sep = Span::styled(" │ ", Style::default().fg(theme::border_inactive()));
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut cursor = 1u16;
    push_styled(&mut spans, &mut cursor, Span::raw(" "));
    push_styled(
        &mut spans,
        &mut cursor,
        Span::styled(
            format!(" ⎇ {} ", module.repo_name),
            Style::default()
                .bg(theme::bg_highlight())
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        ),
    );
    push_styled(&mut spans, &mut cursor, Span::raw(" "));
    let branch_label = if module.ahead > 0 || module.behind > 0 {
        format!(
            " {} {}{} {}{} ",
            module.branch, BRANCH_AHEAD_MARK, module.ahead, BRANCH_BEHIND_MARK, module.behind
        )
    } else {
        format!(" {} ", module.branch)
    };
    push_styled(
        &mut spans,
        &mut cursor,
        Span::styled(
            branch_label,
            Style::default()
                .bg(theme::green())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ),
    );
    if module.remote_busy.is_some() {
        push_styled(&mut spans, &mut cursor, Span::raw(" "));
        let frame = GIT_SPINNER_FRAMES[module.spinner_frame % GIT_SPINNER_FRAMES.len()];
        let label = format!(" {frame} ");
        cursor = cursor.saturating_add(UnicodeWidthStr::width(label.as_str()) as u16);
        spans.push(Span::styled(
            label,
            Style::default()
                .bg(theme::yellow())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }
    if let Some(fetched) = &module.last_fetch {
        push_styled(&mut spans, &mut cursor, Span::raw(" "));
        push_styled(
            &mut spans,
            &mut cursor,
            Span::styled(
                format!(" {LAST_FETCH_PREFIX}{fetched} "),
                Style::default()
                    .bg(theme::bg_highlight())
                    .fg(theme::fg_muted()),
            ),
        );
    }

    let conflicts = module.conflicted_count();
    if conflicts > 0 {
        push_styled(&mut spans, &mut cursor, Span::raw(" "));
        push_styled(
            &mut spans,
            &mut cursor,
            Span::styled(
                format!(
                    " ⚠ {conflicts} conflict{} ",
                    if conflicts == 1 { "" } else { "s" }
                ),
                Style::default()
                    .bg(theme::red())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
        );
    }
    let badges = [
        (module.merge_in_progress, LABEL_MERGING),
        (module.rebase_in_progress, LABEL_REBASING),
        (module.cherry_pick_in_progress, LABEL_CHERRY_PICKING),
        (module.revert_in_progress, LABEL_REVERTING),
    ];
    for (active, label) in badges {
        if active {
            push_styled(&mut spans, &mut cursor, Span::raw(" "));
            push_styled(
                &mut spans,
                &mut cursor,
                Span::styled(
                    label.to_string(),
                    Style::default()
                        .bg(theme::orange())
                        .fg(theme::bg())
                        .add_modifier(Modifier::BOLD),
                ),
            );
        }
    }

    push_styled(&mut spans, &mut cursor, sep.clone());
    let counts = [
        module.files.len(),
        module.branches.len(),
        module.stashes.len(),
        module.worktrees.len(),
    ];
    let inner = theme::rounded_block().inner(area);
    for (idx, (tab, label)) in TAB_DEFS.iter().enumerate() {
        let text = format!(" {label} {} ", counts[idx]);
        let start = cursor;
        push_styled(&mut spans, &mut cursor, pill(&text, module.sub_tab == *tab));
        click::add(
            Rect {
                x: inner.x.saturating_add(start),
                y: inner.y,
                width: display_width(&text).saturating_add(2),
                height: 1,
            },
            Click::Module(click_kind::SUB_TAB, tab.index(), 0),
        );
        push_styled(&mut spans, &mut cursor, Span::raw(" "));
    }
    push_styled(&mut spans, &mut cursor, sep);

    let block = theme::rounded_block().border_style(Style::default().fg(theme::border_inactive()));
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

pub(super) fn list_title(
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

/// Right-aligned Log panel title: current ref side plus the `v` toggle hint.
fn log_ref_hint(side: LogRefSide) -> Line<'static> {
    let text = if side.is_remote() {
        LOG_REF_HINT_REMOTE
    } else {
        LOG_REF_HINT_LOCAL
    };
    Line::from(Span::styled(
        text.to_string(),
        Style::default()
            .bg(theme::bg_highlight())
            .fg(theme::fg_muted())
            .add_modifier(Modifier::BOLD),
    ))
    .right_aligned()
}

/// Empty-state hint for the Log list, taking scope / ref side into account.
fn log_empty_hint(module: &GitModule, graph: bool) -> &'static str {
    if !module.log_filter.is_empty() {
        return MSG_FILTER_EMPTY;
    }
    match &module.log_scope {
        super::super::client::LogScope::Reflog => MSG_REFLOG_EMPTY,
        super::super::client::LogScope::FileHistory(_) => MSG_FILE_HISTORY_EMPTY,
        _ if module.log_ref_side.is_remote() => LOG_EMPTY_REMOTE_HINT,
        _ if graph => LOG_EMPTY_GRAPH_HINT,
        _ => LOG_EMPTY_LIST_HINT,
    }
}

pub(super) fn empty_hint(text: &str) -> ListItem<'static> {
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
fn add_list_row_hits(area: Rect, selected: Option<usize>, len: usize, row_h: u16, tab_index: u16) {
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
            Click::Module(
                click_kind::ROW,
                idx.min(u16::MAX as usize) as u16,
                tab_index,
            ),
        );
    }
}

fn render_sidebar_pane(module: &mut GitModule, frame: &mut Frame, area: Rect, tab: GitSubTab) {
    let active = module.focus == GitFocus::List && module.sub_tab == tab;
    render_list_for_tab(module, frame, area, tab, active);
}

fn render_list_for_tab(
    module: &mut GitModule,
    frame: &mut Frame,
    area: Rect,
    tab: GitSubTab,
    active: bool,
) {
    match tab {
        GitSubTab::Files => {
            let row_h = 1u16;
            let rows = if module.file_rows.is_empty() {
                build_status_file_rows(
                    &module.files,
                    module.file_group_dirs,
                    &module.collapsed_dirs,
                )
            } else {
                module.file_rows.clone()
            };
            add_list_row_hits(
                area,
                module.file_state.selected(),
                rows.len(),
                row_h,
                tab.index(),
            );
            let grouped = module.file_group_dirs;
            let items: Vec<ListItem> = if rows.is_empty() {
                vec![empty_hint(HINT_CLEAN_TREE)]
            } else {
                rows.iter()
                    .map(|row| match row {
                        FileRow::Section { label } => ListItem::new(Line::from(Span::styled(
                            format!("{FILE_SECTION_PREFIX}{label}{FILE_SECTION_SUFFIX}"),
                            Style::default()
                                .fg(theme::magenta())
                                .add_modifier(Modifier::BOLD),
                        ))),
                        FileRow::Dir {
                            path,
                            depth,
                            collapsed,
                        } => {
                            let marker = if *collapsed {
                                TREE_DIR_COLLAPSED
                            } else {
                                TREE_DIR_EXPANDED
                            };
                            let name = path
                                .trim_end_matches(TREE_DIR_SUFFIX)
                                .rsplit(TREE_PATH_SEPARATOR)
                                .next()
                                .unwrap_or(TREE_ROOT_DIR_LABEL);
                            ListItem::new(Line::from(vec![
                                Span::styled(
                                    format!("{}{marker} ", TREE_INDENT.repeat(*depth)),
                                    Style::default()
                                        .fg(theme::cyan())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!("{name}{TREE_DIR_SUFFIX}"),
                                    Style::default()
                                        .fg(theme::cyan())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!(" {LABEL_DIR_ROW} "),
                                    Style::default().fg(theme::fg_muted()),
                                ),
                            ]))
                        }
                        FileRow::File { index, depth } => {
                            let Some(f) = module.files.get(*index) else {
                                return ListItem::new(Line::from(""));
                            };
                            let color = if f.is_conflicted() {
                                theme::red()
                            } else if f.is_staged() {
                                theme::green()
                            } else if f.is_untracked() {
                                theme::cyan()
                            } else {
                                theme::yellow()
                            };
                            let mut spans = vec![
                                Span::styled(TREE_INDENT.repeat(*depth), Style::default()),
                                Span::styled(
                                    format!(" {} ", f.badge()),
                                    Style::default()
                                        .bg(color)
                                        .fg(theme::bg())
                                        .add_modifier(Modifier::BOLD),
                                ),
                            ];
                            if f.is_conflicted() {
                                spans.push(Span::raw(" "));
                                spans.push(Span::styled(
                                    BADGE_CONFLICT,
                                    Style::default()
                                        .bg(theme::bg_highlight())
                                        .fg(theme::red())
                                        .add_modifier(Modifier::BOLD),
                                ));
                            }
                            let label = if grouped {
                                basename(&f.path)
                            } else {
                                f.path.as_str()
                            };
                            spans.push(Span::styled(
                                format!(" {label}"),
                                Style::default().fg(theme::fg()),
                            ));
                            ListItem::new(Line::from(spans))
                        }
                    })
                    .collect()
            };
            let mode = if grouped {
                TREE_MODE_GROUPED
            } else {
                TREE_MODE_FLAT
            };
            let mut flags: Vec<&str> = Vec::new();
            if module.ignore_ws {
                flags.push(LABEL_IGNORE_WS);
            }
            if module.expanded_context {
                flags.push(LABEL_CONTEXT_EXPANDED);
            }
            if module.inline_blame {
                flags.push(LABEL_INLINE_BLAME);
            }
            if module.amend {
                flags.push(LABEL_AMEND.trim());
            }
            let extra = if flags.is_empty() {
                mode.to_string()
            } else {
                format!("{mode} {CMP_TITLE_SEP} {}", flags.join(COMMIT_BOX_SEP))
            };
            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    ICON_FILES,
                    LABEL_CHANGED_FILES,
                    module.files.len(),
                    theme::yellow(),
                    Some(&extra),
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.file_state);
        }
        GitSubTab::Branches => {
            let inner_width = area.width.saturating_sub(2);
            let rows = if module.branch_rows.is_empty() {
                super::super::compare::build_branch_rows(&module.branches, &module.branch_filter)
            } else {
                module.branch_rows.clone()
            };
            add_list_row_hits(
                area,
                module.branch_state.selected(),
                rows.len(),
                1,
                tab.index(),
            );
            let items: Vec<ListItem> = if rows.is_empty() {
                vec![empty_hint(NO_BRANCHES_HINT)]
            } else {
                rows.iter()
                    .map(|row| match row {
                        super::super::compare::BranchRow::Section(label, count) => {
                            ListItem::new(Line::from(vec![Span::styled(
                                format!("{TREE_SECTION_PREFIX}{label} ({count})"),
                                Style::default()
                                    .fg(theme::cyan())
                                    .add_modifier(Modifier::BOLD),
                            )]))
                        }
                        super::super::compare::BranchRow::Item(idx) => {
                            let Some(b) = module.branches.get(*idx) else {
                                return ListItem::new(Line::from(""));
                            };
                            let track = if b.ahead > 0 || b.behind > 0 {
                                format!(
                                    " {}{} {}{}",
                                    BRANCH_AHEAD_MARK, b.ahead, BRANCH_BEHIND_MARK, b.behind
                                )
                            } else {
                                String::new()
                            };
                            let gone = if b.gone {
                                format!(" ({BRANCH_GONE_LABEL})")
                            } else {
                                String::new()
                            };
                            let in_worktree = b.kind == BranchKind::Local
                                && !b.is_current
                                && module
                                    .worktrees
                                    .iter()
                                    .any(|w| !w.is_bare && !w.is_current && w.branch == b.name);
                            let worktree_mark = if in_worktree {
                                BRANCH_WORKTREE_SUFFIX
                            } else {
                                ""
                            };
                            let (prefix, trailing_width) = if b.is_current {
                                (
                                    BRANCH_ROW_CURRENT_PREFIX,
                                    display_width(BRANCH_CURRENT_GAP)
                                        .saturating_add(display_width(BRANCH_CURRENT_TAG))
                                        .saturating_add(display_width(&track)),
                                )
                            } else {
                                (
                                    BRANCH_ROW_IDLE_PREFIX,
                                    display_width(worktree_mark)
                                        .saturating_add(display_width(&track))
                                        .saturating_add(display_width(&gone)),
                                )
                            };
                            let name_width = inner_width
                                .saturating_sub(display_width(prefix))
                                .saturating_sub(trailing_width);
                            let name = truncate_middle(&b.name, name_width);
                            if b.is_current {
                                let mut spans = vec![
                                    Span::styled(
                                        prefix,
                                        Style::default()
                                            .fg(theme::green())
                                            .add_modifier(Modifier::BOLD),
                                    ),
                                    Span::styled(
                                        name,
                                        Style::default()
                                            .fg(theme::green())
                                            .add_modifier(Modifier::BOLD),
                                    ),
                                    Span::raw(BRANCH_CURRENT_GAP),
                                    Span::styled(
                                        BRANCH_CURRENT_TAG,
                                        Style::default()
                                            .bg(theme::green())
                                            .fg(theme::bg())
                                            .add_modifier(Modifier::BOLD),
                                    ),
                                ];
                                if !track.is_empty() {
                                    spans.push(Span::styled(
                                        track,
                                        Style::default().fg(theme::yellow()),
                                    ));
                                }
                                ListItem::new(Line::from(spans))
                            } else {
                                let mut spans = vec![
                                    Span::styled(prefix, Style::default()),
                                    Span::styled(name, Style::default().fg(theme::fg())),
                                ];
                                if !worktree_mark.is_empty() {
                                    spans.push(Span::styled(
                                        worktree_mark,
                                        Style::default().fg(theme::cyan()),
                                    ));
                                }
                                if !track.is_empty() {
                                    spans.push(Span::styled(
                                        track,
                                        Style::default().fg(theme::yellow()),
                                    ));
                                }
                                if !gone.is_empty() {
                                    spans.push(Span::styled(
                                        gone,
                                        Style::default().fg(theme::red()),
                                    ));
                                }
                                ListItem::new(Line::from(spans))
                            }
                        }
                    })
                    .collect()
            };
            let extra = if module.branch_filter.is_empty() {
                None
            } else {
                Some(format!("{BRANCH_FILTER_PREFIX}{}", module.branch_filter))
            };
            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    "⎇",
                    "Branches",
                    module.branches.len(),
                    theme::cyan(),
                    extra.as_deref(),
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.branch_state);
        }
        GitSubTab::Log => {
            let scope_label = match &module.log_scope {
                super::super::client::LogScope::All => None,
                super::super::client::LogScope::CurrentBranch => {
                    Some(LOG_SCOPE_LABEL_BRANCH.to_string())
                }
                super::super::client::LogScope::CurrentUser => {
                    Some(LOG_SCOPE_LABEL_USER.to_string())
                }
                super::super::client::LogScope::Reflog => Some(LOG_SCOPE_LABEL_REFLOG.to_string()),
                super::super::client::LogScope::FileHistory(path) => {
                    Some(format!("{LOG_SCOPE_LABEL_FILE}{path}"))
                }
            };
            let mut meta = String::new();
            if let Some(scope) = &scope_label {
                meta.push_str(&format!(" {LOG_SCOPE_PREFIX}{scope}"));
            }
            if !module.log_filter.is_empty() {
                meta.push_str(&format!(" {LOG_FILTER_PREFIX}{}", module.log_filter));
            }
            if module.log_loading {
                meta.push_str(LOG_LOADING_SUFFIX);
            }
            let extra = if meta.is_empty() {
                None
            } else {
                Some(meta.trim_start())
            };
            if module.log_mode.is_graph() {
                add_list_row_hits(
                    area,
                    module.graph_state.selected(),
                    module.graph.len(),
                    2,
                    tab.index(),
                );
                let items: Vec<ListItem> = if module.graph.is_empty() {
                    vec![empty_hint(log_empty_hint(module, true))]
                } else {
                    let graph_width = module
                        .graph
                        .iter()
                        .map(|r| r.graph.chars().count())
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    module
                        .graph
                        .iter()
                        .map(|row| graph_list_item(row, graph_width))
                        .collect()
                };
                let list = List::new(items)
                    .block(
                        theme::panel_block(active)
                            .title(list_title(
                                ICON_GRAPH,
                                TITLE_LOG_GRAPH,
                                module.graph.len(),
                                theme::magenta(),
                                extra,
                            ))
                            .title_top(log_ref_hint(module.log_ref_side)),
                    )
                    .highlight_style(theme::highlight_row_style());
                frame.render_stateful_widget(list, area, &mut module.graph_state);
            } else {
                // Each commit entry is one line tall; overflow is clipped.
                add_list_row_hits(
                    area,
                    module.commit_state.selected(),
                    module.commits.len(),
                    1,
                    tab.index(),
                );
                let items: Vec<ListItem> = if module.commits.is_empty() {
                    vec![empty_hint(log_empty_hint(module, false))]
                } else {
                    module
                        .commits
                        .iter()
                        .map(|c| {
                            ListItem::new(Line::from(vec![
                                Span::styled(
                                    format!(" {} ", c.hash),
                                    Style::default()
                                        .bg(theme::bg_highlight())
                                        .fg(theme::yellow())
                                        .add_modifier(Modifier::BOLD),
                                ),
                                Span::styled(
                                    format!(" {}", sanitize_line(&c.subject)),
                                    Style::default().fg(theme::fg()),
                                ),
                                Span::styled(
                                    format!(
                                        "{LOG_LIST_META_GAP}{}{COMMIT_HEADER_META_SEP}{} ",
                                        sanitize_line(&c.author),
                                        c.date
                                    ),
                                    Style::default().fg(theme::fg_muted()),
                                ),
                            ]))
                        })
                        .collect()
                };

                let list = List::new(items)
                    .block(
                        theme::panel_block(active)
                            .title(list_title(
                                ICON_LOG_LIST,
                                TITLE_LOG_LIST,
                                module.commits.len(),
                                theme::magenta(),
                                extra,
                            ))
                            .title_top(log_ref_hint(module.log_ref_side)),
                    )
                    .highlight_style(theme::highlight_row_style());

                frame.render_stateful_widget(list, area, &mut module.commit_state);
            }
        }
        GitSubTab::Stashes => {
            add_list_row_hits(
                area,
                module.stash_state.selected(),
                module.stashes.len(),
                1,
                tab.index(),
            );
            let items: Vec<ListItem> = if module.stashes.is_empty() {
                vec![empty_hint(NO_STASHES_HINT)]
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
                                format!(" {}", sanitize_line(&s.message)),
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
                    None,
                )))
                .highlight_style(theme::highlight_row_style());

            frame.render_stateful_widget(list, area, &mut module.stash_state);
        }
        GitSubTab::Worktrees => {
            add_list_row_hits(
                area,
                module.worktree_state.selected(),
                module.worktrees.len(),
                1,
                tab.index(),
            );
            let mut items: Vec<ListItem> = module
                .worktrees
                .iter()
                .map(|w| {
                    let mut spans = vec![Span::styled(
                        if w.is_current {
                            WORKTREE_CURRENT_MARK
                        } else {
                            WORKTREE_NORMAL_MARK
                        },
                        Style::default()
                            .fg(theme::green())
                            .add_modifier(Modifier::BOLD),
                    )];
                    spans.push(Span::styled(
                        format!(" {:<18} ", w.branch),
                        Style::default()
                            .fg(if w.is_current {
                                theme::green()
                            } else {
                                theme::cyan()
                            })
                            .add_modifier(Modifier::BOLD),
                    ));
                    if w.unmerged {
                        spans.push(Span::styled(
                            LABEL_WORKTREE_UNMERGED,
                            Style::default()
                                .fg(theme::orange())
                                .add_modifier(Modifier::BOLD),
                        ));
                    }
                    spans.push(Span::styled(
                        w.path.clone(),
                        Style::default().fg(theme::fg()),
                    ));
                    ListItem::new(Line::from(spans))
                })
                .collect();
            for repo in &module.registered_repos {
                if module.worktrees.iter().any(|w| w.path == *repo) {
                    continue;
                }
                let status = module.repo_statuses.iter().find(|s| s.path == *repo);
                let mut spans = vec![
                    Span::styled(" ◇ ", Style::default().fg(theme::orange())),
                    Span::styled(
                        REPO_KIND_LABEL.to_string(),
                        Style::default().fg(theme::orange()),
                    ),
                ];
                if let Some(status) = status {
                    if let Some(err) = &status.error {
                        spans.push(Span::styled(
                            format!(" {err} "),
                            Style::default().fg(theme::red()),
                        ));
                    } else {
                        spans.push(Span::styled(
                            format!(" {} ", status.branch),
                            Style::default()
                                .fg(theme::cyan())
                                .add_modifier(Modifier::BOLD),
                        ));
                        if status.ahead > 0 || status.behind > 0 {
                            spans.push(Span::styled(
                                format!(
                                    "{}{} {}{} ",
                                    BRANCH_AHEAD_MARK,
                                    status.ahead,
                                    BRANCH_BEHIND_MARK,
                                    status.behind
                                ),
                                Style::default().fg(theme::yellow()),
                            ));
                        }
                        if status.dirty {
                            spans.push(Span::styled(
                                LABEL_REPO_DIRTY.to_string(),
                                Style::default().fg(theme::orange()),
                            ));
                        }
                    }
                }
                spans.push(Span::styled(
                    repo.clone(),
                    Style::default().fg(theme::fg_muted()),
                ));
                items.push(ListItem::new(Line::from(spans)));
            }
            if items.is_empty() {
                items.push(empty_hint(NO_WORKTREES_HINT));
            }
            let total = module.worktrees.len()
                + module
                    .registered_repos
                    .iter()
                    .filter(|r| !module.worktrees.iter().any(|w| w.path == **r))
                    .count();
            let list = List::new(items)
                .block(theme::panel_block(active).title(list_title(
                    "⑂",
                    LABEL_WORKTREES,
                    total,
                    theme::green(),
                    None,
                )))
                .highlight_style(theme::highlight_row_style());
            frame.render_stateful_widget(list, area, &mut module.worktree_state);
        }
    }
}

fn render_detail_pane(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    if module.sub_tab == GitSubTab::Log {
        render_log_detail(module, frame, area);
        return;
    }
    if module.sub_tab == GitSubTab::Stashes && !module.stash_files.is_empty() {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(CMP_LOG_FILES_PERCENT),
                Constraint::Percentage(CMP_LOG_DIFF_PERCENT),
            ])
            .split(area);
        render_stash_files(module, frame, chunks[0]);
        render_detail_body(module, frame, chunks[1]);
        return;
    }
    // IDEA Commit tool window: diff on top, inline commit message box below.
    if module.sub_tab == GitSubTab::Files
        && matches!(module.file_view, GitFileView::Diff)
        && module.conflict_sides.is_none()
    {
        let show_blame = module.inline_blame;
        let constraints = if show_blame {
            vec![
                Constraint::Min(0),
                Constraint::Length(1),
                Constraint::Length(COMMIT_BOX_ROWS),
            ]
        } else {
            vec![Constraint::Min(0), Constraint::Length(COMMIT_BOX_ROWS)]
        };
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .split(area);
        render_detail_body(module, frame, chunks[0]);
        if show_blame {
            render_inline_blame(module, frame, chunks[1]);
            render_commit_box(module, frame, chunks[2]);
        } else {
            render_commit_box(module, frame, chunks[1]);
        }
        return;
    }
    render_detail_body(module, frame, area);
}

/// One-line inline blame for the line under the diff scroll position.
fn render_inline_blame(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let text = module
        .inline_blame_line_no()
        .and_then(|line_no| {
            module
                .inline_blame_lines
                .iter()
                .find(|l| l.line_no == line_no)
        })
        .map(|l| {
            format!(
                "{INLINE_BLAME_PREFIX}{}{INLINE_BLAME_SEP}{}{INLINE_BLAME_SEP}{}{INLINE_BLAME_SEP}{}{INLINE_BLAME_SEP}{}",
                l.hash,
                sanitize_line(&l.author),
                l.date,
                l.line_no,
                sanitize_line(&l.summary)
            )
        })
        .unwrap_or_else(|| format!("{INLINE_BLAME_PREFIX}{INLINE_BLAME_EMPTY}"));
    let p = Paragraph::new(Line::from(Span::styled(
        text,
        Style::default()
            .fg(theme::fg_muted())
            .add_modifier(Modifier::ITALIC),
    )))
    .style(Style::default().bg(theme::bg_highlight()));
    frame.render_widget(p, area);
}

/// Left pane of the Stashes view: changed files of the selected stash.
fn render_stash_files(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitFocus::Detail;
    let title = list_title(
        ICON_LOG_FILES,
        LABEL_STASH_FILES,
        module.stash_files.len(),
        theme::orange(),
        None,
    );
    let items: Vec<ListItem> = module
        .stash_files
        .iter()
        .map(|file| {
            let color = match file.status {
                COMMIT_STATUS_ADDED | COMMIT_STATUS_COPIED => theme::green(),
                COMMIT_STATUS_DELETED => theme::red(),
                COMMIT_STATUS_RENAMED => theme::cyan(),
                _ => theme::yellow(),
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" {} ", file.status),
                    Style::default()
                        .bg(color)
                        .fg(theme::bg())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {}", file.path), Style::default().fg(theme::fg())),
            ]))
        })
        .collect();
    let block = theme::panel_block(active).title(title);
    let inner = block.inner(area);
    let list = List::new(items)
        .block(block)
        .highlight_style(theme::highlight_row_style());
    frame.render_stateful_widget(list, area, &mut module.stash_file_state);
    let offset = module.stash_file_state.offset();
    for visible in 0..(inner.height as usize) {
        let idx = offset + visible;
        if idx >= module.stash_files.len() {
            break;
        }
        let Ok(row) = u16::try_from(idx) else {
            break;
        };
        click::add(
            Rect {
                x: inner.x,
                y: inner.y.saturating_add(visible as u16),
                width: inner.width,
                height: 1,
            },
            Click::Module(click_kind::STASH_FILE, row, 0),
        );
    }
}

/// IDEA-style inline commit message editor shown at the bottom of the Files
/// view; Ctrl+Enter commits, Ctrl+G asks the AI for a draft.
fn render_commit_box(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitFocus::Message;
    let mut title = vec![
        Span::styled(
            format!(" {ICON_COMMIT} "),
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{LABEL_COMMIT_MESSAGE} "),
            Style::default()
                .fg(theme::green())
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if module.amend {
        title.push(Span::styled(
            LABEL_AMEND.to_string(),
            Style::default()
                .bg(theme::orange())
                .fg(theme::bg())
                .add_modifier(Modifier::BOLD),
        ));
    }
    let title = Line::from(title);
    let block = theme::panel_block(active).title(title);
    let inner = block.inner(area);
    module.commit_box_area = inner;

    let cursor = Span::styled(
        COMMIT_BOX_CURSOR,
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    );
    let mut lines: Vec<Line> = if module.commit_message.is_empty() {
        vec![Line::from(vec![Span::styled(
            COMMIT_BOX_PLACEHOLDER,
            Style::default()
                .fg(theme::fg_muted())
                .add_modifier(Modifier::ITALIC),
        )])]
    } else {
        module
            .commit_message
            .split('\n')
            .map(|line| {
                Line::from(Span::styled(
                    sanitize_line(line),
                    Style::default().fg(theme::fg()),
                ))
            })
            .collect()
    };
    if active && let Some(last) = lines.last_mut() {
        last.spans.push(cursor);
    }
    // Keep the tail (where the cursor sits) visible inside the box.
    let visible_rows = inner.height as usize;
    if visible_rows > 0 && lines.len() > visible_rows {
        lines = lines.split_off(lines.len() - visible_rows);
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
    click::add(area, Click::Module(click_kind::COMMIT_BOX, 0, 0));
}

fn render_detail_body(module: &mut GitModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitFocus::Detail;
    let (icon, label, color) = match module.sub_tab {
        GitSubTab::Files => (ICON_FILES, module.file_view.label(), theme::green()),
        GitSubTab::Branches => (ICON_BRANCHES, TITLE_BRANCH_INFO, theme::cyan()),
        GitSubTab::Log => (ICON_COMMIT, TITLE_COMMIT_SHOW, theme::magenta()),
        GitSubTab::Stashes => (ICON_STASHES, TITLE_STASH_DIFF, theme::orange()),
        GitSubTab::Worktrees => (ICON_WORKTREES, TITLE_WORKTREE_INFO, theme::green()),
    };

    if module.sub_tab == GitSubTab::Files
        && matches!(
            module.file_view,
            GitFileView::HunkStage { .. } | GitFileView::Blame { .. }
        )
    {
        let block = theme::panel_block(active).title(Line::from(vec![
            Span::styled(
                format!(" {icon} "),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{label} "),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
        ]));
        let lines = match &module.file_view {
            GitFileView::HunkStage { .. } => hunk_stage_lines(&module.file_view),
            GitFileView::Blame {
                lines: blame,
                scroll,
                selected,
                ..
            } => blame_lines(blame, *scroll, *selected),
            GitFileView::Diff => Vec::new(),
        };
        let max_width = lines.iter().map(Line::width).max().unwrap_or(0) as u16;
        module.set_detail_viewport(
            area,
            area.height.saturating_sub(CMP_PLAIN_BORDER_ROWS),
            area.width.saturating_sub(CMP_PLAIN_BORDER_ROWS),
        );
        module.set_detail_max_line_width(max_width);
        frame.render_widget(
            Paragraph::new(lines)
                .block(block)
                .scroll((0, module.detail_horizontal_scroll)),
            area,
        );
        return;
    }

    // Conflicted files get IDEA's three-column merge view; regular diffs get
    // the two-column before/after comparison. Everything else stays plain text.
    if module.sub_tab == GitSubTab::Files && module.conflict_sides.is_some() {
        render_conflict(module, frame, area);
        return;
    }
    if !module.compare_rows.is_empty() {
        render_compare(module, frame, area);
        return;
    }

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
        let p = Paragraph::new(LABEL_DETAIL_HINT)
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
        lines.push(highlight_diff_line(
            &sanitize_line(l),
            &mut old_file,
            &mut new_file,
        ));
    }
    let max_width = lines.iter().map(Line::width).max().unwrap_or(0) as u16;
    module.set_detail_viewport(
        area,
        area.height.saturating_sub(CMP_PLAIN_BORDER_ROWS),
        area.width.saturating_sub(CMP_PLAIN_BORDER_ROWS),
    );
    module.set_detail_max_line_width(max_width);

    let p = Paragraph::new(lines)
        .block(block)
        .scroll((module.detail_scroll, module.detail_horizontal_scroll));
    frame.render_widget(p, area);
}

use super::super::state::GitFileView;
use super::highlight::highlight_diff_line;
