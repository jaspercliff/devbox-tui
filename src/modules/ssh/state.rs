use std::collections::{HashMap, HashSet};

use ratatui::widgets::TableState;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::constants::*;
use super::pty::PtySession;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshHostSource {
    SshConfig,
    UserConfig,
}

impl SshHostSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::SshConfig => SOURCE_SSH_CONFIG,
            Self::UserConfig => SOURCE_USER_CONFIG,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SshHost {
    pub alias: String,
    pub hostname: String,
    pub user: Option<String>,
    pub port: Option<u16>,
    pub identity_file: Option<String>,
    pub proxy_jump: Option<String>,
    pub source: SshHostSource,
}

impl SshHost {
    pub fn display_target(&self) -> String {
        let mut out = match &self.user {
            Some(user) => format!("{user}@{}", self.hostname),
            None => self.hostname.clone(),
        };
        if let Some(port) = self.port
            && port != DEFAULT_SSH_PORT
        {
            out.push(':');
            out.push_str(&port.to_string());
        }
        out
    }

    pub fn command_preview(&self) -> String {
        if self.source == SshHostSource::UserConfig && self.hostname != self.alias {
            let mut parts = vec![SSH_BIN.to_string()];
            if let Some(port) = self.port
                && port != DEFAULT_SSH_PORT
            {
                parts.push(SSH_FLAG_PORT.to_string());
                parts.push(port.to_string());
            }
            if let Some(user) = &self.user {
                parts.push(SSH_FLAG_LOGIN.to_string());
                parts.push(user.clone());
            }
            if let Some(identity) = &self.identity_file {
                parts.push(SSH_FLAG_IDENTITY.to_string());
                parts.push(identity.clone());
            }
            parts.push(self.hostname.clone());
            return parts.join(CMD_ARG_SEPARATOR.to_string().as_str());
        }
        format!("{SSH_BIN} {}", self.alias)
    }
}

/// A manually added connection persisted in `~/.xdeck/ssh_hosts.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManualHost {
    pub alias: String,
    pub hostname: String,
    pub user: Option<String>,
    pub port: Option<u16>,
    pub identity_file: Option<String>,
}

impl ManualHost {
    pub fn to_ssh_host(&self) -> SshHost {
        SshHost {
            alias: self.alias.clone(),
            hostname: self.hostname.clone(),
            user: self.user.clone(),
            port: self.port,
            identity_file: self.identity_file.clone(),
            proxy_jump: None,
            source: SshHostSource::UserConfig,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ManualHostStore {
    pub hosts: Vec<ManualHost>,
}

#[derive(Debug, Clone)]
pub struct SshOutput {
    pub alias: String,
    pub command: String,
    pub text: String,
    pub exit_code: Option<i32>,
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub struct PortForward {
    pub id: u64,
    pub alias: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub cancel: CancellationToken,
}

impl Drop for PortForward {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl PortForward {
    pub fn display_remote(&self) -> String {
        format!("{}:{}", self.remote_host, self.remote_port)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshCollection {
    pub name: String,
    pub hosts: Vec<String>,
    #[serde(default)]
    pub parent: Option<String>,
}

/// A flattened tree row for the Collections sidebar.
#[derive(Debug, Clone)]
pub struct CollectionRow {
    pub label: String,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone)]
pub struct SshSessionSnapshot {
    pub selected_host: Option<String>,
    pub recent_hosts: Vec<String>,
    pub collections: Vec<SshCollection>,
    pub active_collection: Option<String>,
    pub host_notes: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshFocus {
    Collections,
    Hosts,
    Forwards,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionNameMode {
    Create,
    Rename,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferSide {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct TransferProgress {
    pub direction: TransferDirection,
    pub transferred: u64,
    pub total: u64,
    pub done: bool,
    pub message: String,
    pub is_error: bool,
}

#[derive(Debug, Clone)]
pub struct TransferState {
    pub alias: String,
    pub side: TransferSide,
    pub local_path: String,
    pub remote_path: String,
    pub local_entries: Vec<TransferEntry>,
    pub remote_entries: Vec<TransferEntry>,
    pub local_cursor: usize,
    pub remote_cursor: usize,
    pub local_selected: HashSet<String>,
    pub remote_selected: HashSet<String>,
    pub direction: TransferDirection,
    pub path_input: Option<String>,
    pub progress: Option<TransferProgress>,
    pub busy: bool,
    pub seq: u64,
    pub transfer_id: u64,
}

impl TransferState {
    pub fn new(alias: String, local_path: String) -> Self {
        Self {
            alias,
            side: TransferSide::Local,
            local_path,
            remote_path: String::new(),
            local_entries: Vec::new(),
            remote_entries: Vec::new(),
            local_cursor: 0,
            remote_cursor: 0,
            local_selected: HashSet::new(),
            remote_selected: HashSet::new(),
            direction: TransferDirection::Upload,
            path_input: None,
            progress: None,
            busy: true,
            seq: 0,
            transfer_id: 0,
        }
    }

    pub fn entries(&self, side: TransferSide) -> &[TransferEntry] {
        match side {
            TransferSide::Local => &self.local_entries,
            TransferSide::Remote => &self.remote_entries,
        }
    }

    pub fn cursor(&self, side: TransferSide) -> usize {
        match side {
            TransferSide::Local => self.local_cursor,
            TransferSide::Remote => self.remote_cursor,
        }
    }

    pub fn selected(&self, side: TransferSide) -> &HashSet<String> {
        match side {
            TransferSide::Local => &self.local_selected,
            TransferSide::Remote => &self.remote_selected,
        }
    }

    pub fn path(&self, side: TransferSide) -> &str {
        match side {
            TransferSide::Local => &self.local_path,
            TransferSide::Remote => &self.remote_path,
        }
    }

    pub fn display_path(&self, side: TransferSide) -> String {
        let path = self.path(side);
        match side {
            TransferSide::Local => home_prefix(path),
            TransferSide::Remote => format!("{}:{path}", self.alias),
        }
    }
}

pub fn home_prefix(path: &str) -> String {
    let home = std::env::var(HOME_ENV).unwrap_or_default();
    if !home.is_empty() {
        if path == home {
            return HOME_TILDE.to_string();
        }
        if let Some(rest) = path.strip_prefix(&format!("{home}{PATH_SEPARATOR}")) {
            return format!("{HOME_TILDE}{PATH_SEPARATOR}{rest}");
        }
    }
    path.to_string()
}

pub(super) const HOME_TILDE: &str = "~";

#[derive(Debug, Clone)]
pub enum SshDialog {
    None,
    Command {
        buffer: String,
    },
    Forward {
        local_port: String,
        remote_host: String,
        remote_port: String,
        field: u8,
    },
    Transfer(Box<TransferState>),
    CollectionName {
        mode: CollectionNameMode,
        buffer: String,
        parent: Option<String>,
    },
    CollectionPick {
        alias: String,
        cursor: usize,
    },
    HostNote {
        alias: String,
        buffer: String,
    },
    HostAdd {
        alias: String,
        hostname: String,
        user: String,
        port: String,
        identity_file: String,
        field: u8,
    },
}

pub struct SshModule {
    pub hosts: Vec<SshHost>,
    pub hosts_state: TableState,
    pub filter: String,
    pub filter_mode: bool,
    pub focus: SshFocus,
    pub dialog: SshDialog,
    pub output: Option<SshOutput>,
    pub output_scroll: u16,
    pub forwards: Vec<PortForward>,
    pub forwards_state: TableState,
    pub recent_hosts: Vec<String>,
    pub next_forward_id: u64,
    pub collections: Vec<SshCollection>,
    pub host_notes: HashMap<String, String>,
    pub active_collection: Option<String>,
    pub collections_state: TableState,
    pub session: Option<PtySession>,
    pub next_session_id: u64,
}

pub(crate) mod click_kind {
    pub const HOSTS: u16 = super::CLICK_HOSTS;
    pub const FORWARDS: u16 = super::CLICK_FORWARDS;
    pub const OUTPUT: u16 = super::CLICK_OUTPUT;
    pub const HOST_ROW: u16 = super::CLICK_HOST_ROW;
    pub const FORWARD_ROW: u16 = super::CLICK_FORWARD_ROW;
    pub const COLLECTIONS: u16 = super::CLICK_COLLECTIONS;
    pub const COLLECTION_ROW: u16 = super::CLICK_COLLECTION_ROW;
    pub const TERMINAL: u16 = super::CLICK_TERMINAL;
    pub const BTN_CONNECT: u16 = super::CLICK_BTN_CONNECT;
    pub const BTN_DISCONNECT: u16 = super::CLICK_BTN_DISCONNECT;
    pub const BTN_COMMAND: u16 = super::CLICK_BTN_COMMAND;
    pub const BTN_TRANSFER: u16 = super::CLICK_BTN_TRANSFER;
    pub const BTN_ADD_FORWARD: u16 = super::CLICK_BTN_ADD_FORWARD;
    pub const BTN_RELOAD: u16 = super::CLICK_BTN_RELOAD;
    pub const BTN_FILTER: u16 = super::CLICK_BTN_FILTER;
    pub const BTN_COPY: u16 = super::CLICK_BTN_COPY;
    pub const BTN_NEW_COLLECTION: u16 = super::CLICK_BTN_NEW_COLLECTION;
    pub const BTN_ADD_HOST: u16 = super::CLICK_BTN_ADD_HOST;
    pub const BTN_RENAME_COLLECTION: u16 = super::CLICK_BTN_RENAME_COLLECTION;
    pub const BTN_DELETE_COLLECTION: u16 = super::CLICK_BTN_DELETE_COLLECTION;
    pub const BTN_ADD_TO_COLLECTION: u16 = super::CLICK_BTN_ADD_TO_COLLECTION;
    pub const BTN_REMOVE_FROM_COLLECTION: u16 = super::CLICK_BTN_REMOVE_FROM_COLLECTION;
    pub const BTN_STOP_FORWARD: u16 = super::CLICK_BTN_STOP_FORWARD;
    pub const DIALOG_CONFIRM: u16 = super::CLICK_DIALOG_CONFIRM;
    pub const DIALOG_CANCEL: u16 = super::CLICK_DIALOG_CANCEL;
    pub const DIALOG_FIELD: u16 = super::CLICK_DIALOG_FIELD;
    pub const COLLECTION_PICK_ROW: u16 = super::CLICK_COLLECTION_PICK_ROW;
    pub const TRANSFER_PANE: u16 = super::CLICK_TRANSFER_PANE;
    pub const TRANSFER_PATH: u16 = super::CLICK_TRANSFER_PATH;
    pub const TRANSFER_ROW: u16 = super::CLICK_TRANSFER_ROW;
    pub const TRANSFER_MARK: u16 = super::CLICK_TRANSFER_MARK;
    pub const TRANSFER_UPLOAD: u16 = super::CLICK_TRANSFER_UPLOAD;
    pub const TRANSFER_DOWNLOAD: u16 = super::CLICK_TRANSFER_DOWNLOAD;
    pub const TRANSFER_REFRESH: u16 = super::CLICK_TRANSFER_REFRESH;
    pub const TRANSFER_CLOSE: u16 = super::CLICK_TRANSFER_CLOSE;
    pub const TRANSFER_UP: u16 = super::CLICK_TRANSFER_UP;
    pub const TRANSFER_APPLY_PATH: u16 = super::CLICK_TRANSFER_APPLY_PATH;
    pub const BTN_NOTE: u16 = super::CLICK_BTN_NOTE;
    pub const DIALOG_PARENT: u16 = super::CLICK_DIALOG_PARENT;
}
