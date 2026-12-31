use super::constants::*;
use crate::external_edit::ExternalEdit;
use crate::modules::utils::tools::{DiffLine, JwtDecoded, PortProcess};
use ratatui::widgets::TableState;
use tui_textarea::TextArea;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UtilsSubTab {
    Json,
    Base64,
    Diff,
    Jwt,
    KillPort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UtilsFocus {
    InputA,
    InputBOrOutput, // Output in Json/Base64, InputB in Diff
    DiffOutput,     // Only used in Diff
}

pub struct UtilsModule {
    pub sub_tab: UtilsSubTab,
    pub focus: UtilsFocus,
    pub insert_mode: bool,

    pub json_input: TextArea<'static>,
    pub json_output: String,
    pub json_error: Option<String>,
    pub json_scroll: u16,

    pub b64_input: TextArea<'static>,
    pub b64_output: String,
    pub b64_error: Option<String>,
    pub b64_url_safe: bool,
    pub b64_scroll: u16,

    pub diff_left: TextArea<'static>,
    pub diff_right: TextArea<'static>,
    pub diff_lines: Vec<DiffLine>,
    pub diff_scroll: u16,

    pub jwt_input: TextArea<'static>,
    pub jwt_decoded: Option<JwtDecoded>,
    pub jwt_error: Option<String>,
    pub jwt_scroll: u16,

    pub port_filter: String,
    pub port_filter_mode: bool,
    pub port_processes: Vec<PortProcess>,
    pub port_table_state: TableState,
    pub port_confirm: Option<PortConfirm>,

    /// Draft currently open in the external editor, if any.
    pub(super) external_edit: Option<UtilsExternalEdit>,

    pub(super) pending_g: bool,
    pub(super) pending_ctrl_w: bool,
    pub(super) space_pending: bool,
}

/// Multi-line input that can be handed off to the external editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UtilsEditTarget {
    Json,
    Base64,
    Jwt,
    DiffLeft,
    DiffRight,
}

impl UtilsEditTarget {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Json => EDIT_LABEL_JSON,
            Self::Base64 => EDIT_LABEL_BASE64,
            Self::Jwt => EDIT_LABEL_JWT,
            Self::DiffLeft => EDIT_LABEL_DIFF_LEFT,
            Self::DiffRight => EDIT_LABEL_DIFF_RIGHT,
        }
    }

    pub(super) fn file_name(self) -> &'static str {
        match self {
            Self::Json => EDIT_FILE_JSON,
            Self::Base64 => EDIT_FILE_BASE64,
            Self::Jwt => EDIT_FILE_JWT,
            Self::DiffLeft => EDIT_FILE_DIFF_LEFT,
            Self::DiffRight => EDIT_FILE_DIFF_RIGHT,
        }
    }
}

pub(super) struct UtilsExternalEdit {
    pub(super) target: UtilsEditTarget,
    pub(super) edit: ExternalEdit,
}

impl UtilsExternalEdit {
    pub(super) fn new(target: UtilsEditTarget, edit: ExternalEdit) -> Self {
        Self { target, edit }
    }
}

/// Click kinds used with `crate::click::Click::Module(kind, a, b)`.
pub(crate) mod click_kind {
    pub const SUB_TAB: u16 = 1; // a = 0..4 (Json/Base64/Diff/Jwt/KillPort)
    pub const PANE: u16 = 2; // a = 0 InputA, 1 InputB/Output, 2 DiffOutput
    pub const PANE_EDIT: u16 = 3; // double-click: a = pane, enter insert mode
    pub const ROW: u16 = 4; // a = port table row index
    pub const CONFIRM: u16 = 5; // a = 1 confirm, 0 cancel
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortConfirm {
    Pid {
        pid: String,
        command: String,
        force: bool,
    },
    Port {
        port: u16,
        force: bool,
    },
}
