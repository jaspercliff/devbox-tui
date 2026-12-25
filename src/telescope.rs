use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use crate::{click, click::Click, theme};

#[derive(Debug, Clone)]
pub enum TelescopeTarget {
    Tab(usize),
    HttpCollection(usize),
    DockerContainer(String),
    GitBranch(String),
    UtilsTool(&'static str),
}

#[derive(Debug, Clone)]
pub struct TelescopeEntry {
    pub category: &'static str,
    pub label: String,
    pub target: TelescopeTarget,
}

pub struct TelescopeState {
    pub active: bool,
    pub query: String,
    pub entries: Vec<TelescopeEntry>,
    pub list_state: ListState,
}

impl TelescopeState {
    pub fn new() -> Self {
        Self {
            active: false,
            query: String::new(),
            entries: Vec::new(),
            list_state: ListState::default(),
        }
    }

    pub fn open(&mut self, entries: Vec<TelescopeEntry>) {
        self.active = true;
        self.query.clear();
        self.entries = entries;
        self.list_state.select(if self.entries.is_empty() {
            None
        } else {
            Some(0)
        });
    }

    pub fn close(&mut self) {
        self.active = false;
        self.query.clear();
    }

    pub fn filtered(&self) -> Vec<&TelescopeEntry> {
        let tokens: Vec<String> = self
            .query
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .collect();
        if tokens.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|e| {
                let hay = format!("{} {}", e.category, e.label).to_lowercase();
                tokens.iter().all(|t| hay.contains(t))
            })
            .collect()
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.filtered().len();
        if len == 0 {
            self.list_state.select(None);
            return;
        }
        let cur = self.list_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        self.list_state.select(Some(next));
    }

    pub fn selected_target(&self) -> Option<TelescopeTarget> {
        let idx = self.list_state.selected()?;
        self.filtered().get(idx).map(|e| e.target.clone())
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        let modal_area = theme::centered_rect(area, 72, 22);
        frame.render_widget(Clear, modal_area);
        click::add(modal_area, Click::ModalOverlay);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::magenta()))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                " 🔭 Telescope (Ctrl+P) ",
                Style::default()
                    .fg(theme::magenta())
                    .add_modifier(Modifier::BOLD),
            ));

        let inner = block.inner(modal_area);
        frame.render_widget(block, modal_area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Min(4),
                Constraint::Length(1),
            ])
            .split(inner);

        let prompt = Paragraph::new(Line::from(vec![
            Span::styled(
                " › ",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{}▏", self.query), Style::default().fg(theme::fg())),
        ]));
        frame.render_widget(prompt, chunks[0]);

        let filtered = self.filtered();
        let items: Vec<ListItem> = filtered
            .iter()
            .map(|e| {
                let cat_color = match e.category {
                    "Tab" => theme::blue(),
                    "HTTP" => theme::yellow(),
                    "Docker" => theme::cyan(),
                    "Git" => theme::green(),
                    "Utils" => theme::magenta(),
                    _ => theme::fg_muted(),
                };
                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!(" [{:<6}] ", e.category),
                        Style::default().fg(cat_color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(e.label.clone(), Style::default().fg(theme::fg())),
                ]))
            })
            .collect();

        let list = List::new(items)
            .style(Style::default().bg(theme::bg_float()))
            .highlight_style(theme::highlight_row_style());
        frame.render_stateful_widget(list, chunks[1], &mut self.list_state);

        let footer = Line::from(vec![
            Span::styled(" ↑/↓ / C-j/k", Style::default().fg(theme::cyan())),
            Span::styled(":Move  ", Style::default().fg(theme::fg_muted())),
            Span::styled("Enter", Style::default().fg(theme::green())),
            Span::styled(":Jump  ", Style::default().fg(theme::fg_muted())),
            Span::styled("Esc", Style::default().fg(theme::red())),
            Span::styled(":Close", Style::default().fg(theme::fg_muted())),
        ]);
        frame.render_widget(Paragraph::new(footer), chunks[2]);
    }
}
