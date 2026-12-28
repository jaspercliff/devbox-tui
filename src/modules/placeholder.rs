use crossterm::event::KeyEvent;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use tokio::sync::mpsc;

use crate::{action::Action, modules::Module, theme};

pub struct PlaceholderModule {
    title: &'static str,
    description: &'static str,
    planned_features: &'static [&'static str],
}

impl PlaceholderModule {
    pub fn new(
        title: &'static str,
        description: &'static str,
        planned_features: &'static [&'static str],
    ) -> Self {
        Self {
            title,
            description,
            planned_features,
        }
    }
}

impl Module for PlaceholderModule {
    fn title(&self) -> &'static str {
        self.title
    }

    fn handle_key(&mut self, _key: KeyEvent, _tx: &mpsc::UnboundedSender<Action>) {}

    fn update(&mut self, _action: &Action, _tx: &mpsc::UnboundedSender<Action>) {}

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(20),
                Constraint::Min(10),
                Constraint::Percentage(20),
            ])
            .split(area);

        let h_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(20),
                Constraint::Percentage(60),
                Constraint::Percentage(20),
            ])
            .split(chunks[1]);

        let mut lines = vec![
            Line::from(Span::styled(
                format!("{} Buffer (Coming Soon)", self.title),
                Style::default()
                    .fg(theme::blue())
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                self.description,
                Style::default().fg(theme::fg_muted()),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Planned Features:",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            )),
        ];

        for feat in self.planned_features {
            lines.push(Line::from(vec![
                Span::styled("  • ", Style::default().fg(theme::green())),
                Span::styled(*feat, Style::default().fg(theme::fg())),
            ]));
        }

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme::border_style(false))
            .style(Style::default().bg(theme::bg_surface()))
            .title(format!(" {} ", self.title));

        let paragraph = Paragraph::new(lines)
            .block(block)
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: false });

        frame.render_widget(paragraph, h_chunks[1]);
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }
}
