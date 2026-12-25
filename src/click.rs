//! Render-time hit testing for mouse clicks.
//!
//! Every widget that should react to clicks registers its screen [`Rect`] and a
//! [`Click`] payload while rendering. Because modals are rendered last, their
//! hits naturally take precedence over the widgets underneath (later hits win).
//! This keeps click geometry in sync with what is actually drawn without
//! duplicating layout calculations in event handlers.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(450);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Tab(usize),
    CloseHelp,
    DismissToast,
    ToggleHelp,
    CommandMode,
    /// A modal overlay: swallows clicks so widgets underneath are not hit.
    ModalOverlay,
    /// Module-local click: (kind, a, b) interpreted by the active module.
    Module(u16, u16, u16),
}

#[derive(Clone, Copy, Debug)]
struct Hit {
    rect: Rect,
    click: Click,
}

thread_local! {
    static HITS: RefCell<Vec<Hit>> = const { RefCell::new(Vec::new()) };
}

pub fn clear() {
    HITS.with(|hits| hits.borrow_mut().clear());
}

pub fn add(rect: Rect, click: Click) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    HITS.with(|hits| hits.borrow_mut().push(Hit { rect, click }));
}

pub fn hit(x: u16, y: u16) -> Option<Click> {
    HITS.with(|hits| {
        hits.borrow()
            .iter()
            .rev()
            .find(|h| {
                x >= h.rect.x
                    && x < h.rect.x.saturating_add(h.rect.width)
                    && y >= h.rect.y
                    && y < h.rect.y.saturating_add(h.rect.height)
            })
            .map(|h| h.click)
    })
}

/// Tracks the previous click so a quick repeated click on the same target can
/// trigger the widget's primary (double-click) action.
#[derive(Default)]
pub struct ClickTracker {
    last: Option<(Click, Instant)>,
}

impl ClickTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_mouse(&mut self, mouse: &MouseEvent) -> Option<(Click, bool)> {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return None;
        }
        let click = hit(mouse.column, mouse.row)?;
        let now = Instant::now();
        let double = self
            .last
            .is_some_and(|(prev, at)| prev == click && now.duration_since(at) <= DOUBLE_CLICK_INTERVAL);
        self.last = if double { None } else { Some((click, now)) };
        Some((click, double))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_uses_last_registered_region() {
        clear();
        add(Rect::new(0, 0, 20, 5), Click::Tab(0));
        add(Rect::new(5, 2, 4, 2), Click::DismissToast);
        assert_eq!(hit(1, 1), Some(Click::Tab(0)));
        assert_eq!(hit(6, 3), Some(Click::DismissToast));
        assert_eq!(hit(25, 3), None);
        clear();
    }

    #[test]
    fn double_click_detection() {
        clear();
        add(Rect::new(0, 0, 10, 1), Click::Tab(1));
        let mut tracker = ClickTracker::new();
        let down = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: 2,
            row: 0,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };
        assert_eq!(tracker.on_mouse(&down), Some((Click::Tab(1), false)));
        assert_eq!(tracker.on_mouse(&down), Some((Click::Tab(1), true)));
        clear();
    }
}
