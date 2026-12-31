pub mod ai;
#[cfg(test)]
mod click_tests;
pub mod docker;
pub mod git;
pub mod github;
pub mod http;
pub mod ssh;
pub mod todo;
pub mod utils;

use crossterm::event::{KeyEvent, MouseEvent};
use ratatui::{Frame, layout::Rect};
use tokio::sync::mpsc;

use crate::{action::Action, theme::VimMode};

pub trait Module {
    fn title(&self) -> &'static str;
    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>);
    fn handle_mouse(&mut self, _mouse: MouseEvent, _tx: &mpsc::UnboundedSender<Action>) {}
    /// Handle a click registered during rendering (`kind`, `a`, `b` are module-defined).
    /// `double` is true when the same region was clicked twice quickly.
    fn handle_click(
        &mut self,
        _kind: u16,
        _a: u16,
        _b: u16,
        _double: bool,
        _tx: &mpsc::UnboundedSender<Action>,
    ) {
    }
    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>);
    /// Called on every UI tick while this module is active (spinner animation).
    fn on_tick(&mut self) {}
    fn render(&mut self, frame: &mut Frame, area: Rect);
    fn keybindings(&self) -> &'static [(&'static str, &'static str)];
    fn is_capturing_input(&self) -> bool {
        false
    }
    fn vim_mode(&self) -> VimMode {
        VimMode::Normal
    }
    fn status_context(&self) -> String {
        String::new()
    }
    /// Current focus/view label used to make `?` help context-sensitive.
    fn focus_context(&self) -> Option<String> {
        None
    }
    fn handle_command(&mut self, _cmd: &str, _tx: &mpsc::UnboundedSender<Action>) -> bool {
        false
    }
}
