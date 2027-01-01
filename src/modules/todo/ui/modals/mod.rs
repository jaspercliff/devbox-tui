use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph, Wrap},
};

use super::super::click_kind::*;
use super::super::constants::*;
use super::super::git_bridge;
use super::super::{
    ParsedChecklistItem, REMINDER_PRESETS, ReminderRepeat, TodoModal, TodoModule, TodoStatus,
    due_preset_date, format_due, today_date,
};
use super::helpers::*;
use crate::click::{self, Click};
use crate::theme;

mod main;
pub(crate) use main::*;
mod prompts;
pub(crate) use prompts::*;
mod forms;
pub(crate) use forms::*;
mod pickers;
pub(crate) use pickers::*;
mod detail;
pub(crate) use detail::*;
mod misc;
pub(crate) use misc::*;
