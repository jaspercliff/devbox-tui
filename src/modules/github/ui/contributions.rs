use chrono::{Datelike, NaiveDate};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use super::super::client::{GhContributionCalendar, GhContributionDay, GhRepoOverview};
use super::super::constants::*;
use super::super::state::{GitHubModule, click_kind};
use super::text::{sanitize_inline, truncate_inline};
use crate::click::{self, Click};
use crate::theme;

const LEVEL_COLORS: [Color; 4] = [
    Color::Rgb(155, 233, 168),
    Color::Rgb(64, 196, 99),
    Color::Rgb(46, 160, 67),
    Color::Rgb(33, 110, 57),
];
const WEEKDAY_ROWS: u16 = 7;
const TITLE_ROW: u16 = 0;
const MONTH_ROW: u16 = 1;
const GRID_ROW: u16 = 2;
const LEGEND_ROW: u16 = GRID_ROW + WEEKDAY_ROWS;
const INFO_ROW: u16 = LEGEND_ROW + 1;
const HINT_ROW: u16 = INFO_ROW + 1;
const LEGEND_LEVELS: std::ops::RangeInclusive<u8> = 0..=4;
/// Highlight colour for the selected contribution cell (stands out from the green levels).
const SELECTED_CELL_COLOR: fn() -> Color = theme::yellow;

pub(super) fn render_contributions(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(CONTRIB_YEAR_PANE_WIDTH),
        ])
        .split(area);
    render_calendar_pane(module, frame, chunks[0]);
    render_year_pane(module, frame, chunks[1]);
}

fn level_color(level: u8) -> Color {
    if level == 0 {
        return theme::border_inactive();
    }
    let index = (level as usize - 1).min(LEVEL_COLORS.len() - 1);
    LEVEL_COLORS[index]
}

fn row_rect(inner: Rect, row: u16) -> Option<Rect> {
    (row < inner.height).then(|| Rect {
        x: inner.x,
        y: inner.y + row,
        width: inner.width,
        height: 1,
    })
}

fn panel_title(title: &'static str) -> Line<'static> {
    Line::from(Span::styled(
        title,
        Style::default()
            .fg(theme::cyan())
            .add_modifier(Modifier::BOLD),
    ))
}

fn render_calendar_pane(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let block = theme::panel_block(true).title(panel_title(PANE_TITLE_CONTRIBUTIONS));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if let Some(err) = &module.contrib_error {
        let text = format!("{LIST_ERROR_PREFIX}{err}");
        frame.render_widget(
            Paragraph::new(Span::styled(text, Style::default().fg(theme::red())))
                .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    }

    let Some(calendar) = module.contributions.as_ref() else {
        let text = if module.contrib_loading {
            let spinner = SPINNER_FRAMES[module.spinner_frame % SPINNER_FRAMES.len()];
            format!("{spinner}{CONTRIB_LOADING}")
        } else {
            CONTRIB_EMPTY.trim().to_string()
        };
        frame.render_widget(
            Paragraph::new(Span::styled(text, Style::default().fg(theme::fg_muted()))),
            inner,
        );
        return;
    };

    if let Some(rect) = row_rect(inner, TITLE_ROW) {
        let title = CONTRIB_TITLE_FORMAT
            .replace(PH_TOTAL, &calendar.total.to_string())
            .replace(PH_YEAR, &calendar.year.to_string());
        frame.render_widget(
            Paragraph::new(Span::styled(
                title,
                Style::default()
                    .fg(theme::fg())
                    .add_modifier(Modifier::BOLD),
            )),
            rect,
        );
    }

    let grid_capacity = inner.width.saturating_sub(CONTRIB_DAY_LABEL_WIDTH);
    let wide_width = calendar.weeks.len() as u16 * CONTRIB_CELL_WIDTH_WIDE;
    let cell_width = if wide_width <= grid_capacity {
        CONTRIB_CELL_WIDTH_WIDE
    } else {
        CONTRIB_CELL_WIDTH_NARROW
    };

    if let Some(rect) = row_rect(inner, MONTH_ROW) {
        let label = month_label_line(calendar, cell_width);
        frame.render_widget(
            Paragraph::new(Span::styled(label, Style::default().fg(theme::fg_muted()))),
            rect,
        );
    }

    for row in 0..WEEKDAY_ROWS {
        let Some(rect) = row_rect(inner, GRID_ROW + row) else {
            break;
        };
        let weekday_label = CONTRIB_WEEKDAY_LABELS[row as usize];
        let label = format!(
            "{weekday_label:<width$}",
            width = CONTRIB_DAY_LABEL_WIDTH as usize
        );
        let mut spans = vec![Span::styled(label, Style::default().fg(theme::fg_muted()))];
        let cell_x = rect.x + CONTRIB_DAY_LABEL_WIDTH;
        for (week_index, week) in calendar.weeks.iter().enumerate() {
            let x = cell_x + week_index as u16 * cell_width;
            let day = week.days.iter().find(|day| day.weekday as u16 == row);
            match day {
                Some(day) => {
                    let selected = module.contrib_selected.as_deref() == Some(day.date.as_str());
                    let style = if selected {
                        Style::default()
                            .fg(SELECTED_CELL_COLOR())
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(level_color(day.level))
                    };
                    spans.push(Span::styled(CONTRIB_CELL, style));
                    if cell_width == CONTRIB_CELL_WIDTH_WIDE {
                        spans.push(Span::raw(SPACE));
                    }
                    if x + cell_width <= rect.x + rect.width {
                        click::add(
                            Rect {
                                x,
                                y: rect.y,
                                width: cell_width,
                                height: 1,
                            },
                            Click::Module(click_kind::CONTRIB_CELL, week_index as u16, row),
                        );
                    }
                }
                None => {
                    if cell_width == CONTRIB_CELL_WIDTH_WIDE {
                        spans.push(Span::raw(CONTRIB_LEGEND_SEPARATOR));
                    } else {
                        spans.push(Span::raw(SPACE));
                    }
                }
            }
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), rect);
    }

    if let Some(rect) = row_rect(inner, LEGEND_ROW) {
        let muted = Style::default().fg(theme::fg_muted());
        let mut legend = vec![Span::styled(CONTRIB_LEGEND_LESS, muted)];
        legend.push(Span::raw(SPACE));
        for level in LEGEND_LEVELS {
            legend.push(Span::styled(
                CONTRIB_CELL,
                Style::default().fg(level_color(level)),
            ));
            legend.push(Span::raw(SPACE));
        }
        legend.push(Span::styled(CONTRIB_LEGEND_MORE, muted));
        frame.render_widget(
            Paragraph::new(Line::from(legend)).alignment(Alignment::Right),
            rect,
        );
    }

    if let Some(rect) = row_rect(inner, INFO_ROW) {
        let info = selected_day_text(module, calendar);
        if !info.is_empty() {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    info,
                    Style::default()
                        .fg(theme::yellow())
                        .add_modifier(Modifier::BOLD),
                )),
                rect,
            );
        }
    }

    if let Some(rect) = row_rect(inner, HINT_ROW) {
        frame.render_widget(
            Paragraph::new(Span::styled(
                CONTRIB_SELECT_HINT,
                Style::default().fg(theme::fg_muted()),
            )),
            rect,
        );
    }
}

fn month_label_line(calendar: &GhContributionCalendar, cell_width: u16) -> String {
    let grid_cols = calendar.weeks.len() * cell_width as usize;
    let mut buf = vec![' '; grid_cols];
    let mut next_free = 0usize;
    let mut last_month = 0u32;
    for (week_index, week) in calendar.weeks.iter().enumerate() {
        for day in &week.days {
            let Ok(date) = NaiveDate::parse_from_str(&day.date, CONTRIB_DATE_FMT) else {
                continue;
            };
            let month = date.month();
            if month == last_month {
                continue;
            }
            last_month = month;
            let label = CONTRIB_MONTH_LABELS
                .get((month as usize).saturating_sub(1))
                .copied()
                .unwrap_or("");
            let start = week_index * cell_width as usize;
            let chars: Vec<char> = label.chars().collect();
            if !chars.is_empty() && start >= next_free && start + chars.len() <= grid_cols {
                for (offset, ch) in chars.iter().enumerate() {
                    buf[start + offset] = *ch;
                }
                next_free = start + chars.len() + 1;
            }
            break;
        }
    }
    let padding = SPACE.repeat(CONTRIB_DAY_LABEL_WIDTH as usize);
    format!("{padding}{}", buf.into_iter().collect::<String>())
}

fn selected_day_text(module: &GitHubModule, calendar: &GhContributionCalendar) -> String {
    let Some(selected) = module.contrib_selected.as_deref() else {
        return String::new();
    };
    let Some(day) = calendar.day(selected) else {
        return String::new();
    };
    format_selected_day(day)
}

fn format_selected_day(day: &GhContributionDay) -> String {
    let date = format_contribution_date(&day.date);
    match day.count {
        0 => CONTRIB_SELECTED_NONE.replace(PH_DATE, &date),
        1 => CONTRIB_SELECTED_ONE.replace(PH_DATE, &date),
        count => CONTRIB_SELECTED_MANY
            .replace(PH_COUNT, &count.to_string())
            .replace(PH_DATE, &date),
    }
}

fn format_contribution_date(raw: &str) -> String {
    let Ok(date) = NaiveDate::parse_from_str(raw, CONTRIB_DATE_FMT) else {
        return raw.to_string();
    };
    let month = CONTRIB_MONTH_LABELS
        .get((date.month() as usize).saturating_sub(1))
        .copied()
        .unwrap_or("");
    CONTRIB_DATE_FORMAT
        .replace(PH_MONTH, month)
        .replace(PH_DAY, &date.day().to_string())
        .replace(PH_YEAR, &date.year().to_string())
}

pub(super) fn render_repo_overview(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    let block = theme::panel_block(false).title(panel_title(PANE_TITLE_REPO_OVERVIEW));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }
    if let Some(err) = &module.overview_error {
        let text = format!("{OVERVIEW_ERROR_PREFIX}{err}");
        frame.render_widget(
            Paragraph::new(Span::styled(text, Style::default().fg(theme::red())))
                .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    }
    let (text, style) = match &module.overview {
        Some(overview) => (overview_line(overview), Style::default().fg(theme::fg())),
        None if module.overview_loading => {
            let spinner = SPINNER_FRAMES[module.spinner_frame % SPINNER_FRAMES.len()];
            (
                format!("{spinner}{OVERVIEW_LOADING}"),
                Style::default().fg(theme::fg_muted()),
            )
        }
        None => (
            OVERVIEW_EMPTY.to_string(),
            Style::default().fg(theme::fg_muted()),
        ),
    };
    frame.render_widget(Paragraph::new(Span::styled(text, style)), inner);
}

fn overview_line(overview: &GhRepoOverview) -> String {
    let actions = match overview.actions_success_rate() {
        Some(rate) => OVERVIEW_ACTIONS_FORMAT
            .replace(PH_RATE, &rate.to_string())
            .replace(PH_SUCCESS, &overview.actions_success.to_string())
            .replace(PH_TOTAL, &overview.actions_total.to_string()),
        None => OVERVIEW_ACTIONS_NONE.to_string(),
    };
    let last_merged = match &overview.last_merge {
        Some(merged) => {
            let title = truncate_inline(&sanitize_inline(&merged.title), OVERVIEW_TITLE_MAX_CHARS);
            OVERVIEW_LAST_MERGED_FORMAT
                .replace(PH_NUMBER, &merged.number.to_string())
                .replace(PH_TITLE, &title)
                .replace(PH_DATE, &merge_date(&merged.merged_at))
        }
        None => OVERVIEW_LAST_MERGED_NONE.to_string(),
    };
    [
        OVERVIEW_PRS_FORMAT.replace(PH_OPEN_PULLS, &overview.open_pulls.to_string()),
        OVERVIEW_ISSUES_FORMAT.replace(PH_OPEN_ISSUES, &overview.open_issues.to_string()),
        actions,
        last_merged,
    ]
    .join(OVERVIEW_SEPARATOR)
}

fn merge_date(raw: &str) -> String {
    match raw.get(..OVERVIEW_DATE_CHARS) {
        Some(date) => date.to_string(),
        None => raw.to_string(),
    }
}

fn render_year_pane(module: &GitHubModule, frame: &mut Frame, area: Rect) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let height = (module.contrib_years.len() as u16 + 2).min(area.height);
    let pane = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height,
    };
    let block = theme::panel_block(false).title(panel_title(PANE_TITLE_YEARS));
    let inner = block.inner(pane);
    frame.render_widget(block, pane);
    for (index, year) in module.contrib_years.iter().enumerate() {
        let row = index as u16;
        if row >= inner.height {
            break;
        }
        let selected = *year == module.contrib_year;
        let rect = Rect {
            x: inner.x,
            y: inner.y + row,
            width: inner.width,
            height: 1,
        };
        let text = format!(
            "{SPACE}{year:<width$}",
            width = inner.width.saturating_sub(1) as usize
        );
        let style = if selected {
            theme::pill_style(true)
        } else {
            Style::default().fg(theme::fg())
        };
        frame.render_widget(Paragraph::new(Span::styled(text, style)), rect);
        click::add(
            rect,
            Click::Module(click_kind::CONTRIB_YEAR, index as u16, 0),
        );
    }
}
