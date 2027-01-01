mod ai;
pub mod client;
pub mod code_link;
mod code_picker;
mod curl;
mod external_edit;
mod fuzzy;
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
pub mod workspace_picker;

pub use code_picker::CodePickerState;
pub use state::*;
pub use workspace_picker::WorkspacePickerState;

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
    pub const DOC_PANE: u16 = 13;
    pub const WORKSPACE_PICKER_ROW: u16 = 14; // a = filtered row index
    pub const WORKSPACE_PICKER_DISMISS: u16 = 15;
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
        HttpRequestSpec, HttpResponseData, KeyValuePair, MAX_HISTORY_ENTRIES, execute_request,
        load_active_env, load_history, normalize_folder, now_hms, resolve_spec, save_active_env,
        save_history,
    },
    theme::VimMode,
};

const KEYBINDINGS_SIDEBAR: &[(&str, &str)] = &[
    ("j/k gg/G", "Move"),
    ("Enter", "Open / Fold"),
    ("a / A", "New request / Folder"),
    ("Space w", "Save"),
    ("dd / x", "Delete"),
    ("u", "Undo delete"),
    ("/", "Filter"),
    ("[ / ]", "Collections / History"),
    ("Space s", "Send (history)"),
    ("Space c / C", "Copy / Import cURL"),
    ("Space i", "AI analyze response"),
    ("r", "Rename"),
];
const KEYBINDINGS_URL: &[(&str, &str)] = &[
    ("h / l", "Method"),
    ("i / Enter", "Edit URL"),
    ("Space m", "Method picker"),
    ("Space s", "Send"),
    ("Space w", "Save"),
    ("Space e", "Env"),
    ("Space R", "Edit doc"),
    ("Space c / C", "Copy / Import cURL"),
    ("Space i", "AI analyze response"),
    ("gd / gl", "Jump / Link code"),
    ("r", "Rename"),
];
const KEYBINDINGS_REQUEST: &[(&str, &str)] = &[
    ("[ / ]", "Switch tab"),
    ("j / k", "Move"),
    ("a", "Add / Cycle auth"),
    ("i / Enter", "Edit item"),
    ("t", "Toggle enabled"),
    ("f / F", "Text / File field"),
    ("x / Delete", "Delete item"),
    ("=", "Format JSON"),
    ("Space b / B", "Body type"),
    ("Space R", "Edit doc"),
    ("Space E / D", "Edit body / doc"),
    ("Space Y", "Open .yml"),
    ("gd / gl", "Jump / Link code"),
    ("Space s", "Send"),
    ("Space w", "Save"),
    ("Space e", "Env"),
    ("Space c / C", "Copy / Import cURL"),
    ("Space i", "AI analyze response"),
];
const KEYBINDINGS_RESPONSE: &[(&str, &str)] = &[
    ("[ / ]", "Body / Headers"),
    ("/", "Search"),
    ("n / N", "Next / Prev match"),
    ("j/k gg/G", "Scroll"),
    ("Ctrl+d / u", "Half page"),
    ("y", "Copy body"),
    ("Space w", "Save response"),
    ("Space V", "View in editor"),
    ("Space s", "Send"),
    ("Space c / C", "Copy / Import cURL"),
    ("Space i", "AI analyze response"),
];
const KEYBINDINGS_CODE_PICKER: &[(&str, &str)] = &[
    ("Type", "Filter"),
    ("↑↓ / Ctrl-j/k", "Move"),
    ("PgUp/PgDn", "Preview"),
    ("Enter", "Bind"),
    ("Ctrl-u", "Clear query"),
    ("Ctrl-r", "Reload"),
    ("Esc", "Cancel"),
];

impl Module for HttpModule {
    fn title(&self) -> &'static str {
        "HTTP"
    }

    fn is_capturing_input(&self) -> bool {
        self.input_mode != InputMode::Normal
            || self.code_picker.active
            || self.workspace_picker.active
            || self.ai_viewer.is_some()
    }

    fn vim_mode(&self) -> VimMode {
        if self.ai_viewer.is_some() {
            return VimMode::Command;
        }
        if self.code_picker.active || self.workspace_picker.active {
            return VimMode::Search;
        }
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
        if self.code_picker.active {
            return Some("LinkCode".to_string());
        }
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
        if self.code_picker.active {
            return KEYBINDINGS_CODE_PICKER;
        }
        match self.focus {
            HttpFocus::Sidebar => KEYBINDINGS_SIDEBAR,
            HttpFocus::UrlBar => KEYBINDINGS_URL,
            HttpFocus::Request => KEYBINDINGS_REQUEST,
            HttpFocus::Response => KEYBINDINGS_RESPONSE,
        }
    }
}
