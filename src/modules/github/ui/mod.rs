mod contributions;
mod detail;
mod modals;
#[cfg(test)]
mod tests;
mod text;

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph, Wrap},
};

use super::client::GhError;
use super::constants::*;
use super::state::{GitHubFocus, GitHubModule, GitHubTab, click_kind};
use crate::click::{self, Click};
use crate::theme;
use detail::{issue_state_visual, pull_state_visual, run_state_visual};
use text::sanitize_inline;

pub fn render_github(module: &mut GitHubModule, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    render_header(module, frame, chunks[0]);
    if let Some(fatal) = module.fatal.clone() {
        render_fatal_state(module, &fatal, frame, chunks[1]);
    } else if module.repo.is_none() {
        render_bootstrapping(module, frame, chunks[1]);
    } else if module.sub_tab == GitHubTab::Summary {
        let summary = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(OVERVIEW_PANEL_HEIGHT),
            ])
            .split(chunks[1]);
        contributions::render_contributions(module, frame, summary[0]);
        contributions::render_repo_overview(module, frame, summary[1]);
    } else {
        let body = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(LIST_PANE_PERCENT),
                Constraint::Percentage(DETAIL_PANE_PERCENT),
            ])
            .split(chunks[1]);
        render_list_pane(module, frame, body[0]);
        detail::render_detail_pane(module, frame, body[1]);
    }
    modals::render_modals(module, frame, area);
    if let Some(viewer) = &module.ai_viewer {
        viewer.render(frame, area);
    }
}

fn header_block(module: &GitHubModule) -> Block<'static> {
    let title = match &module.repo {
        Some(repo) => HEADER_TITLE_REPO.replace(PH_REPO, &repo.name_with_owner),
        None => HEADER_TITLE_PLAIN.to_string(),
    };
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::border_inactive()))
        .style(Style::default().bg(theme::bg_surface()))
        .title(Line::from(Span::styled(
            title,
            Style::default()
                .fg(theme::cyan())
                .add_modifier(Modifier::BOLD),
        )));
    if module.pending > 0 {
        let spinner = SPINNER_FRAMES[module.spinner_frame % SPINNER_FRAMES.len()];
        block = block.title_top(
            Line::from(Span::styled(
                format!("{spinner}{SPINNER_TITLE_SUFFIX}"),
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            ))
            .right_aligned(),
        );
    }
    block
}

fn tab_count(module: &GitHubModule, tab: GitHubTab) -> usize {
    match tab {
        GitHubTab::Pulls => module.pulls.len(),
        GitHubTab::Issues => module.issues.len(),
        GitHubTab::Actions => module.runs.len(),
        GitHubTab::Summary => module
            .contributions
            .as_ref()
            .map(|calendar| calendar.total as usize)
            .unwrap_or(0),
    }
}

fn render_header(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let block = header_block(module);
    let inner = block.inner(area);
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut x = inner.x;
    for tab in GitHubTab::ALL {
        spans.push(Span::raw(" "));
        x = x.saturating_add(1);
        let text = PILL_COUNT_FORMAT
            .replace(PH_LABEL, tab.label())
            .replace(PH_COUNT, &tab_count(module, tab).to_string());
        let width = text.chars().count() as u16 + 2;
        click::add(
            Rect {
                x,
                y: inner.y,
                width: width.min(inner.width),
                height: 1,
            },
            Click::Module(click_kind::SUB_TAB, tab.index(), 0),
        );
        spans.push(Span::styled(
            format!(" {text} "),
            theme::pill_style(module.sub_tab == tab),
        ));
        x = x.saturating_add(width);
    }
    spans.push(Span::styled(
        HEADER_SEPARATOR,
        Style::default().fg(theme::border_inactive()),
    ));
    let filter_text = if module.fatal.is_some() {
        MSG_RETRY_HINT.to_string()
    } else {
        match module.sub_tab {
            GitHubTab::Pulls => FILTER_LABEL_FORMAT.replace(PH_FILTER, module.pull_filter.label()),
            GitHubTab::Issues => {
                FILTER_LABEL_FORMAT.replace(PH_FILTER, module.issue_filter.label())
            }
            GitHubTab::Actions => RUNS_SCOPE_LABEL.to_string(),
            GitHubTab::Summary => CONTRIB_SCOPE_LABEL.to_string(),
        }
    };
    spans.push(Span::styled(
        filter_text,
        Style::default().fg(theme::fg_muted()),
    ));
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
}

fn centered_panel(frame: &mut Frame, area: Rect, title: String, lines: Vec<Line<'static>>) {
    let block = theme::panel_block(false).title(Line::from(Span::styled(
        title,
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    )));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 {
        return;
    }
    let content_height = (lines.len() as u16).clamp(1, inner.height);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(content_height),
            Constraint::Fill(1),
        ])
        .split(inner);
    let paragraph = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .alignment(Alignment::Center);
    frame.render_widget(paragraph, chunks[1]);
}

fn spinner_char(module: &GitHubModule) -> &'static str {
    SPINNER_FRAMES[module.spinner_frame % SPINNER_FRAMES.len()]
}

fn render_bootstrapping(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let lines = vec![Line::from(Span::styled(
        format!("{} {}", spinner_char(module), MSG_BOOTSTRAPPING.trim()),
        Style::default().fg(theme::yellow()),
    ))];
    centered_panel(frame, area, HEADER_TITLE_PLAIN.to_string(), lines);
}

fn render_fatal_state(module: &GitHubModule, err: &GhError, frame: &mut Frame, area: Rect) {
    let message = err.message();
    let mut lines: Vec<Line<'static>> = message
        .lines()
        .map(|line| {
            Line::from(Span::styled(
                line.to_string(),
                Style::default().fg(theme::fg()),
            ))
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        MSG_RETRY_HINT.to_string(),
        Style::default()
            .fg(theme::yellow())
            .add_modifier(Modifier::BOLD),
    )));
    let title = match &module.repo {
        Some(repo) => HEADER_TITLE_REPO.replace(PH_REPO, &repo.name_with_owner),
        None => HEADER_TITLE_PLAIN.to_string(),
    };
    centered_panel(frame, area, title, lines);
}

fn list_title(module: &GitHubModule) -> &'static str {
    match module.sub_tab {
        GitHubTab::Pulls => PANE_TITLE_LIST_PULLS,
        GitHubTab::Issues => PANE_TITLE_LIST_ISSUES,
        GitHubTab::Actions => PANE_TITLE_LIST_RUNS,
        GitHubTab::Summary => PANE_TITLE_CONTRIBUTIONS,
    }
}

fn list_empty_text(module: &GitHubModule) -> &'static str {
    match module.sub_tab {
        GitHubTab::Pulls => LIST_EMPTY_PULLS,
        GitHubTab::Issues => LIST_EMPTY_ISSUES,
        GitHubTab::Actions => LIST_EMPTY_RUNS,
        GitHubTab::Summary => CONTRIB_EMPTY,
    }
}

fn pull_rows(module: &GitHubModule) -> Vec<Line<'static>> {
    module
        .pulls
        .iter()
        .map(|pr| {
            let (icon, _, color) = pull_state_visual(&pr.state, pr.is_draft);
            Line::from(vec![
                Span::styled(
                    format!("{icon} "),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{HASH_PREFIX}{} ", pr.number),
                    Style::default().fg(theme::fg_muted()),
                ),
                Span::styled(sanitize_inline(&pr.title), Style::default().fg(theme::fg())),
            ])
        })
        .collect()
}

fn issue_rows(module: &GitHubModule) -> Vec<Line<'static>> {
    module
        .issues
        .iter()
        .map(|issue| {
            let (icon, _, color) = issue_state_visual(&issue.state);
            Line::from(vec![
                Span::styled(
                    format!("{icon} "),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{HASH_PREFIX}{} ", issue.number),
                    Style::default().fg(theme::fg_muted()),
                ),
                Span::styled(
                    sanitize_inline(&issue.title),
                    Style::default().fg(theme::fg()),
                ),
            ])
        })
        .collect()
}

fn run_rows(module: &GitHubModule) -> Vec<Line<'static>> {
    module
        .runs
        .iter()
        .map(|run| {
            let (icon, _, color) = run_state_visual(&run.status, &run.conclusion);
            let title = if run.display_title.trim().is_empty() {
                sanitize_inline(&run.name)
            } else {
                sanitize_inline(&run.display_title)
            };
            Line::from(vec![
                Span::styled(
                    format!("{icon} "),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{HASH_PREFIX}{} ", run.id),
                    Style::default().fg(theme::fg_muted()),
                ),
                Span::styled(title, Style::default().fg(theme::fg())),
            ])
        })
        .collect()
}

fn current_rows(module: &GitHubModule) -> Vec<Line<'static>> {
    match module.sub_tab {
        GitHubTab::Pulls => pull_rows(module),
        GitHubTab::Issues => issue_rows(module),
        GitHubTab::Actions => run_rows(module),
        GitHubTab::Summary => Vec::new(),
    }
}

fn render_list_pane(module: &mut GitHubModule, frame: &mut Frame, area: Rect) {
    let active = module.focus == GitHubFocus::List;
    let block = theme::panel_block(active).title(Line::from(Span::styled(
        list_title(module),
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    )));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    click::add(
        area,
        Click::Module(click_kind::PANE, click_kind::PANE_LIST, 0),
    );

    if let Some(err) = &module.list_error {
        let text = format!("{LIST_ERROR_PREFIX}{err}");
        let paragraph = Paragraph::new(Span::styled(text, Style::default().fg(theme::red())))
            .wrap(Wrap { trim: false });
        frame.render_widget(paragraph, inner);
        return;
    }

    let rows = current_rows(module);
    if rows.is_empty() {
        let text = if module.list_loading {
            LIST_LOADING
        } else {
            list_empty_text(module)
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                text.to_string(),
                Style::default().fg(theme::fg_muted()),
            )),
            inner,
        );
        return;
    }

    let items: Vec<ListItem> = rows.into_iter().map(ListItem::new).collect();
    let list = List::new(items)
        .highlight_style(theme::highlight_row_style())
        .highlight_symbol(LIST_ITEM_SELECTED_SYMBOL);
    let len = module.list_len();
    let state = module.list_state_mut();
    frame.render_stateful_widget(list, inner, state);
    let offset = state.offset();
    for visible in 0..inner.height as usize {
        let index = offset + visible;
        if index >= len {
            break;
        }
        click::add(
            Rect {
                x: inner.x,
                y: inner.y + visible as u16,
                width: inner.width,
                height: 1,
            },
            Click::Module(click_kind::ROW, index as u16, 0),
        );
    }
}
