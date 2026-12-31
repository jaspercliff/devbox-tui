use std::sync::OnceLock;

use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders},
};

use crate::config::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimMode {
    Normal,
    Insert,
    Search,
    Command,
}

impl VimMode {
    pub fn label(self) -> &'static str {
        match self {
            VimMode::Normal => " NORMAL ",
            VimMode::Insert => " INSERT ",
            VimMode::Search => " SEARCH ",
            VimMode::Command => " COMMAND ",
        }
    }

    pub fn bg_color(self) -> Color {
        match self {
            VimMode::Normal => blue(),
            VimMode::Insert => green(),
            VimMode::Search => orange(),
            VimMode::Command => yellow(),
        }
    }
}

/// Complete color palette so dark and light terminals can both be supported
/// without threading a palette argument through every render function.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Foreground used on top of colored pills/badges (always dark).
    pub on_accent: Color,
    /// Background painted for normal surfaces. `Reset` leaves the cell
    /// background to the terminal, so its own background / transparency shows.
    pub surface: Color,
    pub float: Color,
    pub highlight: Color,
    pub selected: Color,
    pub fg: Color,
    pub fg_muted: Color,
    pub border_inactive: Color,
    pub border_active: Color,
    pub blue: Color,
    pub cyan: Color,
    pub green: Color,
    pub yellow: Color,
    pub orange: Color,
    pub red: Color,
    pub magenta: Color,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            on_accent: Color::Rgb(26, 27, 38),
            surface: Color::Reset,
            float: Color::Rgb(36, 40, 59),
            highlight: Color::Rgb(41, 46, 66),
            selected: Color::Rgb(48, 62, 98),
            fg: Color::Rgb(192, 202, 245),
            fg_muted: Color::Rgb(86, 95, 137),
            border_inactive: Color::Rgb(59, 66, 97),
            border_active: Color::Rgb(122, 162, 247),
            blue: Color::Rgb(122, 162, 247),
            cyan: Color::Rgb(125, 207, 255),
            green: Color::Rgb(158, 206, 106),
            yellow: Color::Rgb(224, 175, 104),
            orange: Color::Rgb(255, 158, 100),
            red: Color::Rgb(247, 118, 142),
            magenta: Color::Rgb(187, 154, 247),
        }
    }

    pub fn light() -> Self {
        Self {
            on_accent: Color::Rgb(255, 255, 255),
            surface: Color::Reset,
            float: Color::Rgb(246, 248, 252),
            highlight: Color::Rgb(226, 232, 245),
            selected: Color::Rgb(205, 220, 248),
            fg: Color::Rgb(36, 42, 62),
            fg_muted: Color::Rgb(102, 112, 138),
            border_inactive: Color::Rgb(176, 184, 206),
            border_active: Color::Rgb(42, 96, 196),
            blue: Color::Rgb(42, 96, 196),
            cyan: Color::Rgb(0, 108, 148),
            green: Color::Rgb(38, 118, 48),
            yellow: Color::Rgb(152, 92, 0),
            orange: Color::Rgb(188, 82, 16),
            red: Color::Rgb(188, 36, 66),
            magenta: Color::Rgb(124, 58, 168),
        }
    }
}

static PALETTE: OnceLock<Palette> = OnceLock::new();

/// Initialize the palette from the loaded config. Call once at startup before
/// any rendering; subsequent calls are ignored.
pub fn init(theme: Theme) {
    let palette = match theme {
        Theme::Dark => Palette::dark(),
        Theme::Light => Palette::light(),
    };
    let _ = PALETTE.set(palette);
}

fn p() -> &'static Palette {
    PALETTE.get_or_init(Palette::dark)
}

pub fn bg() -> Color {
    p().on_accent
}
pub fn bg_surface() -> Color {
    p().surface
}
pub fn bg_float() -> Color {
    p().float
}
pub fn bg_highlight() -> Color {
    p().highlight
}
pub fn selected_bg() -> Color {
    p().selected
}
pub fn fg() -> Color {
    p().fg
}
pub fn fg_muted() -> Color {
    p().fg_muted
}
pub fn border_inactive() -> Color {
    p().border_inactive
}
pub fn border_active() -> Color {
    p().border_active
}
pub fn blue() -> Color {
    p().blue
}
pub fn cyan() -> Color {
    p().cyan
}
pub fn green() -> Color {
    p().green
}
pub fn yellow() -> Color {
    p().yellow
}
pub fn orange() -> Color {
    p().orange
}
pub fn red() -> Color {
    p().red
}
pub fn magenta() -> Color {
    p().magenta
}

pub fn base_style() -> Style {
    Style::default().bg(bg_surface()).fg(fg())
}

pub fn border_style(active: bool) -> Style {
    if active {
        Style::default().fg(border_active())
    } else {
        Style::default().fg(border_inactive())
    }
}

pub fn highlight_row_style() -> Style {
    Style::default()
        .bg(bg_highlight())
        .fg(fg())
        .add_modifier(Modifier::BOLD)
}

/// Rounded panel with a transparent (terminal) background.
pub fn rounded_block() -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(bg_surface()))
}

/// Rounded panel whose border is highlighted when `active`.
pub fn panel_block(active: bool) -> Block<'static> {
    rounded_block().border_style(border_style(active))
}

/// Style for a view/sub-tab pill.
pub fn pill_style(active: bool) -> Style {
    if active {
        Style::default()
            .bg(blue())
            .fg(bg())
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .bg(bg_highlight())
            .fg(fg_muted())
            .add_modifier(Modifier::BOLD)
    }
}

/// Centered rect clamped to the screen with a small margin.
pub fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(4));
    let h = height.min(area.height.saturating_sub(2));
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

/// Bottom-right rect clamped to the screen, leaving margins on the right and bottom.
pub fn bottom_right_rect(
    area: Rect,
    width: u16,
    height: u16,
    margin_right: u16,
    margin_bottom: u16,
) -> Rect {
    let max_width = area.width.saturating_sub(margin_right.saturating_add(1));
    let max_height = area.height.saturating_sub(margin_bottom.saturating_add(1));
    let w = width.min(max_width);
    let h = height.min(max_height);
    Rect {
        x: area
            .right()
            .saturating_sub(w.saturating_add(margin_right))
            .max(area.x),
        y: area
            .bottom()
            .saturating_sub(h.saturating_add(margin_bottom))
            .max(area.y),
        width: w,
        height: h,
    }
}
