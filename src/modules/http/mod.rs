pub mod client;
mod input;
mod keys;
mod logic;
mod logic_click;
pub mod oc_yaml;
mod state;
#[cfg(test)]
mod tests;
mod ui;
mod update;
pub mod workspace;

pub use state::*;

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(super) mod click_kind {
    pub const SIDEBAR_TAB: u16 = 1; // a = 0 Collections, 1 History
    pub const PANE: u16 = 2; // a = HttpFocus index
    pub const SIDEBAR_ROW: u16 = 3; // a = visible row index
    pub const REQUEST_TAB: u16 = 4; // a = 0..3
    pub const RESPONSE_TAB: u16 = 5; // a = 0 Body, 1 Headers
    pub const KV_ROW: u16 = 6; // a = row index (params/headers/form)
    pub const SEND: u16 = 7;
    pub const BODY_TYPE: u16 = 8; // a = BodyType::ALL index
    pub const INPUT: u16 = 9; // a = 255 Enter, 254 Esc, otherwise focus field
    pub const CONFIRM: u16 = 10; // a = 1 confirm, 0 cancel
    pub const MODAL_OPTION: u16 = 11; // a = option index
    pub const URL_EDIT: u16 = 12;
}

use std::collections::HashSet;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Frame, layout::Rect, widgets::ListState};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tui_textarea::TextArea;

use crate::{
    action::{Action, HttpAction},
    modules::Module,
    modules::http::client::{
        AuthConfig, BodyType, FormField, HttpEnvironment, HttpHistoryEntry, HttpMethod,
        HttpRequestSpec, HttpResponseData, KeyValuePair, execute_request, load_active_env,
        load_history, normalize_folder, now_hms, resolve_spec, save_active_env, save_history,
    },
    theme::VimMode,
};

impl Module for HttpModule {
    fn title(&self) -> &'static str {
        "HTTP"
    }

    fn is_capturing_input(&self) -> bool {
        self.input_mode != InputMode::Normal
    }

    fn vim_mode(&self) -> VimMode {
        match self.input_mode {
            InputMode::Normal => VimMode::Normal,
            InputMode::SearchingResponse | InputMode::SearchingSidebar { .. } => VimMode::Search,
            InputMode::EnvModal { .. } | InputMode::ConfirmDelete { .. } => VimMode::Command,
            _ => VimMode::Insert,
        }
    }

    fn status_context(&self) -> String {
        format!(
            "[{}] {} {}",
            self.active_env_name(),
            self.current.method.as_str(),
            self.current.name
        )
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        self.handle_command(cmd, tx)
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('z') | KeyCode::Char('Z'))
        {
            self.undo_last(tx);
            return;
        }
        self.handle_key(key, tx);
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        self.update(action, tx);
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_http(self, frame, area);
    }

    fn handle_click(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.handle_click_event(kind, a, b, double, tx);
    }

    fn focus_context(&self) -> Option<String> {
        let mut parts = vec![
            match self.sidebar_tab {
                SidebarTab::Collections => "Collections",
                SidebarTab::History => "History",
            }
            .to_string(),
        ];
        if !matches!(self.input_mode, InputMode::Normal) {
            parts.push("Input".to_string());
        } else {
            parts.push(
                match self.focus {
                    HttpFocus::Sidebar => "Sidebar",
                    HttpFocus::Request => "Request",
                    HttpFocus::Response => "Response",
                    HttpFocus::UrlBar => "UrlBar",
                }
                .to_string(),
            );
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("C-hjkl", "Pane"),
            ("s", "Send"),
            ("w", "Save"),
            ("W", "SaveResp"),
            ("x", "Delete"),
            ("n", "New"),
            ("N", "Folder"),
            ("E", "Env"),
            ("y", "Copy"),
            ("/", "Search"),
            ("H", "Hist/Coll"),
            ("r", "Rename"),
            ("B", "BodyMode"),
        ]
    }
}
