//! Shared streaming AI result viewer used by Todo / HTTP / Docker / GitHub.
//!
//! Each module owns an `Option<AiViewer>` and routes chunks / the final result
//! from its own `Action` enum into [`AiViewer::append_chunk`] / [`AiViewer::finish`].

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};
use tokio::sync::mpsc;

use super::constants::*;
use crate::action::Action;
use crate::click::{self, Click};
use crate::modules::utils::tools::copy_to_clipboard;
use crate::theme;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiViewer {
    pub title: String,
    pub text: String,
    pub scroll: u16,
    pub loading: bool,
    pub error: Option<String>,
    /// Request id used to ignore chunks from an older / cancelled request.
    pub seq: u64,
    /// Footer hint shown in the modal title border.
    pub hint: String,
}

impl AiViewer {
    pub fn new(title: impl Into<String>, seq: u64) -> Self {
        Self {
            title: title.into(),
            text: String::new(),
            scroll: 0,
            loading: true,
            error: None,
            seq,
            hint: AI_VIEWER_HINT.to_string(),
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    /// Append one streamed chunk, inserting a paragraph separator when needed
    /// so the live view matches the final joined result.
    pub fn append_chunk(&mut self, chunk: &str) {
        if chunk.is_empty() {
            return;
        }
        if !self.text.is_empty() && !self.text.ends_with('\n') && !chunk.starts_with('\n') {
            self.text.push('\n');
        }
        self.text.push_str(chunk);
    }

    pub fn finish(&mut self, result: Result<String, String>) {
        self.loading = false;
        match result {
            Ok(text) => {
                self.text = text;
                self.error = None;
            }
            Err(err) => self.error = Some(err),
        }
    }

    /// Handle a key while the viewer is focused. Returns `true` when the
    /// viewer should be closed by the caller.
    pub fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => return true,
            KeyCode::Char('j') | KeyCode::Down => {
                self.scroll = self.scroll.saturating_add(1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.scroll = self.scroll.saturating_sub(1);
            }
            KeyCode::Char('d') if ctrl => {
                self.scroll = self.scroll.saturating_add(AI_VIEWER_PAGE_STEP);
            }
            KeyCode::Char('u') if ctrl => {
                self.scroll = self.scroll.saturating_sub(AI_VIEWER_PAGE_STEP);
            }
            KeyCode::PageDown => {
                self.scroll = self.scroll.saturating_add(AI_VIEWER_PAGE_STEP);
            }
            KeyCode::PageUp => {
                self.scroll = self.scroll.saturating_sub(AI_VIEWER_PAGE_STEP);
            }
            KeyCode::Char('g') => self.scroll = 0,
            KeyCode::Char('G') => self.scroll = u16::MAX,
            KeyCode::Char('y') => {
                let text = self.error.clone().unwrap_or_else(|| self.text.clone());
                let message = match copy_to_clipboard(&text) {
                    Ok(()) => AI_VIEWER_COPY_OK.to_string(),
                    Err(err) => err,
                };
                let _ = tx.send(Action::Notify {
                    message,
                    is_error: false,
                });
            }
            _ => {}
        }
        false
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let modal_area = theme::centered_rect(
            area,
            area.width.saturating_sub(6),
            area.height.saturating_sub(4),
        );
        if modal_area.width == 0 || modal_area.height == 0 {
            return;
        }
        frame.render_widget(Clear, modal_area);
        click::add(modal_area, Click::ModalOverlay);
        let loading_suffix = if self.loading {
            AI_VIEWER_LOADING_SUFFIX
        } else {
            ""
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if self.error.is_some() {
                theme::red()
            } else {
                theme::magenta()
            }))
            .style(Style::default().bg(theme::bg_float()))
            .title(Line::from(vec![
                Span::styled(
                    self.title.clone(),
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{loading_suffix}{}", self.hint),
                    Style::default().fg(theme::fg_muted()),
                ),
            ]));
        let inner = block.inner(modal_area);
        let max_scroll = self
            .error
            .as_deref()
            .unwrap_or(&self.text)
            .lines()
            .count()
            .saturating_sub(inner.height.max(1) as usize) as u16;
        let scroll = self.scroll.min(max_scroll);
        let body = if let Some(err) = &self.error {
            Paragraph::new(Line::from(Span::styled(
                err.clone(),
                Style::default().fg(theme::red()),
            )))
        } else if self.text.is_empty() && self.loading {
            Paragraph::new(Line::from(Span::styled(
                AI_VIEWER_LOADING.to_string(),
                Style::default().fg(theme::fg_muted()),
            )))
        } else {
            Paragraph::new(self.text.clone()).style(Style::default().fg(theme::fg()))
        };
        frame.render_widget(body.block(block).scroll((scroll, 0)), modal_area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_chunk_separates_paragraphs_and_finish_replaces_text() {
        let mut viewer = AiViewer::new("test", 1);
        assert!(viewer.loading);
        viewer.append_chunk("first");
        viewer.append_chunk("second");
        assert_eq!(viewer.text, "first\nsecond");
        viewer.finish(Ok("final".to_string()));
        assert!(!viewer.loading);
        assert_eq!(viewer.text, "final");
        assert!(viewer.error.is_none());
    }

    #[test]
    fn finish_records_error() {
        let mut viewer = AiViewer::new("test", 1);
        viewer.finish(Err("boom".to_string()));
        assert!(!viewer.loading);
        assert_eq!(viewer.error.as_deref(), Some("boom"));
    }

    #[test]
    fn scroll_keys_clamp_and_close() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut viewer = AiViewer::new("test", 1);
        assert!(!viewer.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE), &tx));
        assert_eq!(viewer.scroll, 1);
        assert!(!viewer.handle_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE), &tx));
        assert_eq!(viewer.scroll, 0);
        assert!(viewer.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE), &tx));
    }
}
