//! Constants for the SSH module (no magic values in implementation files).

pub const MODULE_TITLE: &str = "Ssh";

pub const SSH_BIN: &str = "ssh";
pub const SSH_CONFIG_DIR: &str = ".ssh";
pub const SSH_CONFIG_FILE: &str = "config";

pub const SSH_FLAG_NO_REMOTE_COMMAND: &str = "-N";
pub const SSH_FLAG_STDIN_NULL: &str = "-n";
pub const SSH_FLAG_OPTION: &str = "-o";
pub const SSH_FLAG_LOCAL_FORWARD: &str = "-L";
pub const SSH_FLAG_NO_TTY: &str = "-T";
pub const SSH_FLAG_FORCE_TTY: &str = "-tt";
pub const SSH_FLAG_PORT: &str = "-p";
pub const SSH_FLAG_LOGIN: &str = "-l";
pub const SSH_FLAG_IDENTITY: &str = "-i";

pub const SSH_OPTION_BATCH_MODE: &str = "BatchMode=yes";
pub const SSH_OPTION_CONNECT_TIMEOUT: &str = "ConnectTimeout=10";
pub const SSH_OPTION_EXIT_ON_FORWARD_FAILURE: &str = "ExitOnForwardFailure=yes";
pub const LOCAL_FORWARD_BIND: &str = "127.0.0.1";

pub const CONFIG_KEY_HOST: &str = "host";
pub const CONFIG_KEY_MATCH: &str = "match";
pub const CONFIG_KEY_HOSTNAME: &str = "hostname";
pub const CONFIG_KEY_USER: &str = "user";
pub const GIT_SSH_USER: &str = "git";
pub const CONFIG_KEY_PORT: &str = "port";
pub const CONFIG_KEY_IDENTITY_FILE: &str = "identityfile";
pub const CONFIG_KEY_PROXY_JUMP: &str = "proxyjump";
pub const CONFIG_COMMENT_PREFIX: char = '#';
pub const CONFIG_WILDCARD_CHARS: [char; 2] = ['*', '?'];
pub const CONFIG_ASSIGNMENT_SEPARATOR: char = '=';
pub const ALIAS_SEPARATOR: char = '@';
pub const DEFAULT_SSH_PORT: u16 = 22;
pub const MIN_PORT: u16 = 1;
pub const MAX_PORT: u16 = u16::MAX;

pub const MAX_ALIAS_LEN: usize = 128;
pub const MAX_COMMAND_LEN: usize = 4096;
pub const MAX_REMOTE_HOST_LEN: usize = 255;
pub const MAX_USERNAME_LEN: usize = 64;
pub const MAX_HOSTS: usize = 200;
pub const MAX_RECENT_HOSTS: usize = 10;
pub const MAX_OUTPUT_CHARS: usize = 64 * 1024;
pub const MAX_OUTPUT_LINES: u16 = 4096;
pub const MAX_FORWARDS: usize = 16;
pub const MAX_CONFIG_LINE_LEN: usize = 8192;
pub const MANUAL_HOSTS_FILE: &str = "ssh_hosts.json";

pub const MSG_NO_SSH_CONFIG: &str =
    "No SSH hosts found: add Host entries to ~/.ssh/config or ssh_hosts in config.json";
pub const MSG_NO_HOST_SELECTED: &str = "No SSH host selected";
pub const MSG_INVALID_ALIAS: &str = "Invalid SSH host alias";
pub const MSG_INVALID_COMMAND: &str = "Invalid remote command";
pub const MSG_INVALID_PORT: &str = "Invalid port number";
pub const MSG_INVALID_REMOTE_HOST: &str = "Invalid remote host";
pub const MSG_INVALID_USER: &str = "Invalid SSH user";
pub const MSG_INVALID_IDENTITY: &str = "Invalid identity file path";
pub const MSG_HOST_ALREADY_EXISTS: &str = "SSH connection already exists";
pub const MSG_HOST_LIMIT: &str = "Maximum number of SSH hosts reached";
pub const MSG_HOST_ADDED: &str = "Added SSH connection: ";
pub const MSG_HOST_SAVE_FAILED: &str = "Failed to save SSH connection: ";
pub const MSG_STATE_DIR_UNAVAILABLE: &str = "cannot resolve ~/.xdeck state directory";
pub const MSG_DUPLICATE_FORWARD: &str = "Local port already forwarded";
pub const MSG_FORWARDS_FULL: &str = "Maximum number of active forwards reached";
pub const MSG_SSH_NOT_FOUND: &str = "ssh executable not found in PATH";
pub const MSG_COMMAND_FAILED: &str = "Remote command failed";
pub const MSG_COMMAND_OK: &str = "Remote command finished";
pub const MSG_FORWARD_STARTED: &str = "Port forward started";
pub const MSG_FORWARD_START_FAILED: &str = "Port forward failed";
pub const MSG_FORWARD_STOPPED: &str = "Port forward stopped";
pub const MSG_FORWARD_ENDED: &str = "Port forward ended";
pub const MSG_HOSTS_RELOADED: &str = "SSH hosts reloaded";
pub const MSG_COPIED_COMMAND: &str = "Copied ssh command to clipboard";
pub const MSG_OUTPUT_TRUNCATED: &str = "... (output truncated)";
pub const MSG_COMMAND_RUNNING: &str = "Running remote command...";
pub const MSG_COPY_FAILED_PREFIX: &str = "Failed to copy ssh command: ";

pub const PANEL_FORWARDS_TITLE: &str = " Port forwards ";
pub const PANEL_OUTPUT_TITLE: &str = " Output ";
pub const PANEL_COMMAND_TITLE: &str = " Remote command ";
pub const PANEL_FORWARD_DIALOG_TITLE: &str = " Add local port forward ";
pub const PANEL_FILTER_TITLE: &str = " Filter ";

pub const LABEL_EXIT: &str = "exit";
pub const LABEL_IDLE: &str = "idle";
pub const LABEL_EMPTY_FORWARDS_COMPACT: &str = "No forwards (f to add)";
pub const LABEL_EMPTY_OUTPUT: &str = "No command output yet (press c to run a remote command)";
pub const LABEL_DIALOG_COMMAND_HINT: &str = "Enter: run  Esc: cancel";
pub const LABEL_DIALOG_FORWARD_HINT: &str = "Tab: next field  Enter: start  Esc: cancel";

pub const FIELD_LABELS: [&str; 3] = ["Local port", "Remote host", "Remote port"];
pub const DIALOG_FIELD_LOCAL: u8 = 0;
pub const DIALOG_FIELD_REMOTE_HOST: u8 = 1;
pub const DIALOG_FIELD_REMOTE_PORT: u8 = 2;
pub const DIALOG_FIELD_COUNT: u8 = 3;

pub const SOURCE_SSH_CONFIG: &str = "ssh/config";
pub const SOURCE_USER_CONFIG: &str = "config.json";
pub const LABEL_SOURCE_SSH_CONFIG: &str = "SSH config";
pub const LABEL_SOURCE_MANUAL: &str = "Manual";
pub const SECTION_LINE_CHAR: &str = "─";

pub const KEY_BINDINGS: &[(&str, &str)] = &[
    ("Enter", "Connect (terminal)"),
    ("Ctrl+] q", "Disconnect terminal"),
    ("Ctrl+] ?", "Help"),
    ("A", "Add SSH connection"),
    ("n", "New collection (Tab: parent)"),
    ("a / d", "Move / remove host in collection"),
    ("b", "Edit host note"),
    ("c", "Run remote command"),
    ("t", "File transfer (dual pane)"),
    ("f", "Add local port forward"),
    ("x", "Stop port forward"),
    ("r", "Reload hosts"),
    ("/", "Filter hosts"),
    ("Tab", "Switch pane"),
    ("j/k", "Move / scroll"),
    ("y", "Copy ssh command"),
    ("Mouse", "All actions clickable"),
];

pub const CLICK_HOSTS: u16 = 1;
pub const CLICK_FORWARDS: u16 = 2;
pub const CLICK_OUTPUT: u16 = 3;
pub const CLICK_HOST_ROW: u16 = 4;
pub const CLICK_FORWARD_ROW: u16 = 5;
pub const CLICK_COLLECTIONS: u16 = 6;
pub const CLICK_COLLECTION_ROW: u16 = 7;
pub const CLICK_TERMINAL: u16 = 8;
pub const CLICK_BTN_CONNECT: u16 = 9;
pub const CLICK_BTN_DISCONNECT: u16 = 10;
pub const CLICK_BTN_COMMAND: u16 = 11;
pub const CLICK_BTN_TRANSFER: u16 = 12;
pub const CLICK_BTN_ADD_FORWARD: u16 = 13;
pub const CLICK_BTN_RELOAD: u16 = 14;
pub const CLICK_BTN_FILTER: u16 = 15;
pub const CLICK_BTN_COPY: u16 = 16;
pub const CLICK_BTN_NEW_COLLECTION: u16 = 17;
pub const CLICK_BTN_RENAME_COLLECTION: u16 = 18;
pub const CLICK_BTN_DELETE_COLLECTION: u16 = 19;
pub const CLICK_BTN_ADD_TO_COLLECTION: u16 = 20;
pub const CLICK_BTN_REMOVE_FROM_COLLECTION: u16 = 21;
pub const CLICK_BTN_STOP_FORWARD: u16 = 22;
pub const CLICK_DIALOG_CONFIRM: u16 = 23;
pub const CLICK_DIALOG_CANCEL: u16 = 24;
pub const CLICK_DIALOG_FIELD: u16 = 25;
pub const CLICK_COLLECTION_PICK_ROW: u16 = 26;
pub const CLICK_TRANSFER_PANE: u16 = 27;
pub const CLICK_TRANSFER_PATH: u16 = 28;
pub const CLICK_TRANSFER_ROW: u16 = 29;
pub const CLICK_TRANSFER_MARK: u16 = 30;
pub const CLICK_TRANSFER_UPLOAD: u16 = 31;
pub const CLICK_TRANSFER_DOWNLOAD: u16 = 32;
pub const CLICK_TRANSFER_REFRESH: u16 = 33;
pub const CLICK_TRANSFER_CLOSE: u16 = 34;
pub const CLICK_TRANSFER_UP: u16 = 35;
pub const CLICK_TRANSFER_APPLY_PATH: u16 = 36;
pub const CLICK_BTN_NOTE: u16 = 37;
pub const CLICK_DIALOG_PARENT: u16 = 38;
pub const CLICK_BTN_ADD_HOST: u16 = 39;

pub const BTN_CONNECT: &str = "[Connect]";
pub const BTN_DISCONNECT: &str = "[Disconnect]";
pub const BTN_COMMAND: &str = "[Command]";
pub const BTN_TRANSFER: &str = "[Transfer]";
pub const BTN_FORWARD: &str = "[Forward]";
pub const BTN_RELOAD: &str = "[Reload]";
pub const BTN_FILTER: &str = "[Filter]";
pub const BTN_COPY: &str = "[Copy]";
pub const BTN_NEW_COLLECTION: &str = "[+ Collection]";
pub const BTN_ADD_HOST: &str = "[+ Host]";
pub const BTN_RENAME_COLLECTION: &str = "[Rename]";
pub const BTN_DELETE_COLLECTION: &str = "[Delete]";
pub const BTN_ADD_TO_COLLECTION: &str = "[Move]";
pub const BTN_NOTE: &str = "[Note]";
pub const BTN_REMOVE_FROM_COLLECTION: &str = "[Remove]";
pub const BTN_STOP_FORWARD: &str = "[Stop Fwd]";
pub const BTN_RUN: &str = "[Run]";
pub const BTN_START: &str = "[Start]";
pub const BTN_SAVE: &str = "[Save]";
pub const BTN_APPLY: &str = "[Apply]";
pub const BTN_CANCEL: &str = "[Cancel]";
pub const BTN_UPLOAD: &str = "[Upload]";
pub const BTN_DOWNLOAD: &str = "[Download]";
pub const BTN_REFRESH: &str = "[Refresh]";
pub const BTN_CLOSE: &str = "[Close]";
pub const BTN_UP: &str = "[Up]";

pub const BUTTON_GAP: u16 = 1;
pub const ACTION_BAR_ROWS: u16 = 2;
pub const ACTION_ROW_HEIGHT: u16 = 1;
pub const DIALOG_BUTTON_ROW_HEIGHT: u16 = 1;
pub const TABLE_HEADER_ROWS: u16 = 1;

pub const HOSTS_PANE_PERCENT: u16 = 50;
pub const DIALOG_WIDTH_PERCENT: u16 = 62;
pub const DIALOG_HEIGHT: u16 = 8;
pub const FORWARD_DIALOG_HEIGHT: u16 = 10;
pub const SCROLL_STEP: u16 = 3;
pub const SCROLL_PAGE: u16 = 12;

pub const DEFAULT_FORWARD_LOCAL_PORT: &str = "8080";
pub const DEFAULT_FORWARD_REMOTE_HOST: &str = "127.0.0.1";
pub const DEFAULT_FORWARD_REMOTE_PORT: &str = "80";
pub const CMD_SSH: &str = "ssh";
pub const CMD_SSH_ADD: &str = "sshadd";
pub const CMD_SSH_RELOAD: &str = "sshreload";
pub const CMD_SSH_CMD: &str = "sshcmd";
pub const CMD_SSH_FORWARD: &str = "sshforward";
pub const CMD_ARG_SEPARATOR: char = ' ';
pub const PORT_INPUT_MAX_LEN: usize = 5;

// ---------------------------------------------------------------------------
// File transfer
// ---------------------------------------------------------------------------

pub const CMD_SSH_TRANSFER: &str = "sshtransfer";
pub const KEY_TRANSFER: char = 't';

pub const REMOTE_LIST_CMD: &str = "ls -lA";
pub const REMOTE_PWD_CMD: &str = "pwd";
pub const REMOTE_UPLOAD_CMD_PREFIX: &str = "cat > ";
pub const REMOTE_DOWNLOAD_CMD_PREFIX: &str = "cat ";
pub const SHELL_QUOTE: char = '\'';
pub const SHELL_QUOTE_ESCAPED: &str = "'\\''";
pub const PATH_SEPARATOR: char = '/';
pub const ROOT_PATH: &str = "/";
pub const PARENT_ENTRY_NAME: &str = "..";
pub const HOME_ENV: &str = "HOME";
pub const PATH_MAX_LEN: usize = 4096;
pub const ENTRY_NAME_MAX_LEN: usize = 255;
pub const MAX_TRANSFER_ENTRIES: usize = 2000;
pub const MAX_TRANSFER_FILES: usize = 50;
pub const PROGRESS_REPORT_INTERVAL_BYTES: u64 = 256 * 1024;
pub const BYTES_PER_KB: u64 = 1024;
pub const BYTES_PER_MB: u64 = 1024 * 1024;
pub const BYTES_PER_GB: u64 = 1024 * 1024 * 1024;
pub const PERCENT_MAX: u64 = 100;
pub const LS_TOTAL_PREFIX: &str = "total ";
pub const LS_SYMLINK_ARROW: &str = " -> ";
pub const LS_FIELD_COUNT: usize = 9;
pub const LS_PERMS_DIR_FLAG: char = 'd';
pub const LS_PERMS_LINK_FLAG: char = 'l';
pub const LS_SIZE_FIELD: usize = 4;
pub const LS_NAME_FIELD: usize = 8;

pub const MSG_NO_FILES_SELECTED: &str = "No files selected (Space to select, l/h uses cursor file)";
pub const MSG_INVALID_PATH: &str = "Invalid directory path";
pub const MSG_TRANSFER_BUSY: &str = "A transfer is already in progress";
pub const MSG_TRANSFER_PREPARING: &str = "Preparing transfer...";
pub const MSG_TRANSFER_DIR_FAILED: &str = "Failed to list directory";
pub const MSG_REMOTE_HOME_FAILED: &str = "Failed to resolve remote home directory";
pub const MSG_UPLOAD_DONE: &str = "Uploaded";
pub const MSG_DOWNLOAD_DONE: &str = "Downloaded";
pub const MSG_FILES_SUFFIX: &str = " file(s)";
pub const MSG_UPLOAD_FAILED: &str = "Upload failed";
pub const MSG_DOWNLOAD_FAILED: &str = "Download failed";
pub const MSG_SSH_TRANSFER_NOT_FOUND: &str = "ssh executable not found in PATH";

pub const PANEL_TRANSFER_TITLE: &str = " File Transfer ";
pub const PANEL_TRANSFER_LOCAL: &str = " Local ";
pub const PANEL_TRANSFER_REMOTE: &str = " Remote ";
pub const PANEL_TRANSFER_PROGRESS: &str = " Transfer Progress ";
pub const BADGE_SSH: &str = " SSH ";
pub const LABEL_MARK_DIR: &str = "▸";
pub const LABEL_MARK_SELECTED: &str = "[x]";
pub const LABEL_MARK_UNSELECTED: &str = "[ ]";
pub const LABEL_DIRECTION_UPLOAD: &str = " Local → Remote ";
pub const LABEL_DIRECTION_DOWNLOAD: &str = " Remote → Local ";
pub const LABEL_DIRECTION_SEPARATOR: &str = " ⇄ ";
pub const LABEL_TRANSFER_IDLE: &str = "Ready · Space: select  l: upload  h: download";
pub const LABEL_TRANSFER_HINT: &str =
    "Click row: cursor  Click mark: select  Double-click: open  Click path: edit";
pub const LABEL_TRANSFER_LOADING: &str = "Loading...";
pub const LABEL_DIALOG_TRANSFER_CONTEXT: &str = "file transfer";
pub const LABEL_TRANSFER_PATH_PREFIX: &str = "Path: ";
pub const LABEL_TRANSFER_EMPTY: &str = "No files";
pub const LABEL_PERCENT_SUFFIX: &str = "%";
pub const DIALOG_CURSOR: &str = "▏";
pub const LABEL_EMPTY: &str = "";
pub const LABEL_SEPARATOR_DOT: &str = " · ";
pub const LABEL_SELECTED_COUNT: &str = " selected";
pub const LABEL_BYTES_UNKNOWN: &str = "?";
pub const UNIT_B: &str = "B";
pub const UNIT_KB: &str = "KB";
pub const UNIT_MB: &str = "MB";
pub const UNIT_GB: &str = "GB";

pub const MARK_COLUMN_WIDTH: u16 = 5;
pub const SIZE_COLUMN_WIDTH: u16 = 10;
pub const NAME_COLUMN_MIN: u16 = 16;
pub const TRANSFER_DIALOG_WIDTH_PERCENT: u16 = 88;
pub const TRANSFER_DIALOG_HEIGHT_PERCENT: u16 = 78;
pub const TRANSFER_DIALOG_MIN_HEIGHT: u16 = 22;
pub const TRANSFER_PANEL_GAP: u16 = 2;
pub const TRANSFER_PATH_HEIGHT: u16 = 2;
pub const TRANSFER_DIRECTION_HEIGHT: u16 = 1;
pub const TRANSFER_PROGRESS_HEIGHT: u16 = 5;
pub const TRANSFER_HINT_HEIGHT: u16 = 1;
pub const TRANSFER_SIDE_LOCAL: u16 = 0;
pub const TRANSFER_SIDE_REMOTE: u16 = 1;

// ---------------------------------------------------------------------------
// Embedded PTY terminal
// ---------------------------------------------------------------------------

pub const TERM_ENV: &str = "TERM";
pub const TERM_VALUE: &str = "xterm-256color";
pub const COLORTERM_ENV: &str = "COLORTERM";
pub const COLORTERM_VALUE: &str = "truecolor";
pub const TERMINAL_SCROLLBACK: usize = 2000;
pub const TERMINAL_READ_CHUNK: usize = 16 * 1024;
pub const PTY_READ_QUEUE_CHUNKS: usize = 32;
pub const PTY_OUTPUT_FLUSH_MS: u64 = 8;
pub const PTY_PENDING_MAX_BYTES: usize = 64 * 1024;
pub const TERMINAL_DRAIN_WAIT_MS: u64 = 200;
pub const TERMINAL_MIN_SIZE: u16 = 1;
pub const TERMINAL_DEFAULT_ROWS: u16 = 24;
pub const TERMINAL_DEFAULT_COLS: u16 = 80;
pub const TERMINAL_HINT_HEIGHT: u16 = ACTION_BAR_ROWS;
pub const WIDE_CELL_WIDTH: u16 = 2;

pub const ESC_BYTE: u8 = 0x1b;
pub const CR_BYTE: u8 = b'\r';
pub const DEL_BYTE: u8 = 0x7f;
pub const CTRL_BYTE_MASK: u8 = 0x1f;
pub const CTRL_SPACE_BYTE: u8 = 0x00;
pub const CTRL_C_BYTE: u8 = 0x03;
pub const ANSI_UP: &[u8] = b"\x1b[A";
pub const ANSI_DOWN: &[u8] = b"\x1b[B";
pub const ANSI_RIGHT: &[u8] = b"\x1b[C";
pub const ANSI_LEFT: &[u8] = b"\x1b[D";
pub const ANSI_SS3_UP: &[u8] = b"\x1bOA";
pub const ANSI_SS3_DOWN: &[u8] = b"\x1bOB";
pub const ANSI_SS3_RIGHT: &[u8] = b"\x1bOC";
pub const ANSI_SS3_LEFT: &[u8] = b"\x1bOD";
pub const ANSI_HOME: &[u8] = b"\x1b[H";
pub const ANSI_END: &[u8] = b"\x1b[F";
pub const ANSI_INSERT: &[u8] = b"\x1b[2~";
pub const ANSI_DELETE: &[u8] = b"\x1b[3~";
pub const ANSI_PAGE_UP: &[u8] = b"\x1b[5~";
pub const ANSI_PAGE_DOWN: &[u8] = b"\x1b[6~";
pub const ANSI_F1: &[u8] = b"\x1bOP";
pub const ANSI_F2: &[u8] = b"\x1bOQ";
pub const ANSI_F3: &[u8] = b"\x1bOR";
pub const ANSI_F4: &[u8] = b"\x1bOS";
pub const ANSI_F5: &[u8] = b"\x1b[15~";
pub const ANSI_F6: &[u8] = b"\x1b[17~";
pub const ANSI_F7: &[u8] = b"\x1b[18~";
pub const ANSI_F8: &[u8] = b"\x1b[19~";
pub const ANSI_F9: &[u8] = b"\x1b[20~";
pub const ANSI_F10: &[u8] = b"\x1b[21~";
pub const ANSI_F11: &[u8] = b"\x1b[23~";
pub const ANSI_F12: &[u8] = b"\x1b[24~";

pub const PANEL_TERMINAL_TITLE: &str = " Terminal ";
pub const LABEL_TERMINAL_ESC_HINT: &str = " Ctrl+] q: disconnect · Ctrl+] ?: help · Ctrl+]: cancel";
pub const LABEL_TERMINAL_HINT: &str =
    "Enter: connect  Ctrl+] q: disconnect  Ctrl+] ?: help  t: transfer  c: command";
pub const LABEL_TERMINAL_ACTIVE_HINT: &str =
    "Ctrl+] q: disconnect  Ctrl+] ?: help  Ctrl+] t: transfer";
pub const LABEL_FORWARD_ARROW: &str = " → ";
pub const LABEL_TERMINAL_CURSOR: &str = " ";
pub const LABEL_TERMINAL_SPACE: &str = " ";
pub const LABEL_MID_DOT: &str = " · ";
pub const MSG_TERMINAL_CONNECTED: &str = "Connected to ";
pub const MSG_TERMINAL_EXITED: &str = "SSH session ended: ";
pub const MSG_TERMINAL_EXIT_STATUS: &str = "SSH terminal exited with status ";
pub const MSG_TERMINAL_START_FAILED: &str = "Failed to start SSH terminal: ";
pub const MSG_TERMINAL_INPUT_FAILED: &str = "Failed to write to SSH terminal: ";
pub const MSG_TERMINAL_DISCONNECTED: &str = "SSH terminal disconnected";

// ---------------------------------------------------------------------------
// Collections & narrow sidebar
// ---------------------------------------------------------------------------

pub const SIDEBAR_WIDTH_PERCENT: u16 = 26;
pub const SIDEBAR_FORWARDS_HEIGHT_PERCENT: u16 = 24;
pub const TABLE_SECTION_SEPARATOR_HEIGHT: u16 = 1;

pub const PANEL_COLLECTIONS_TITLE: &str = " Collections ";
pub const LABEL_ALL_COLLECTION: &str = "All";
pub const HEADER_COLLECTIONS: [&str; 2] = ["Collection", "Count"];
pub const COLLECTION_COUNT_WIDTH: u16 = 5;
pub const HEADER_HOSTS_COMPACT: [&str; 3] = ["Host", "Target", "Note"];
pub const HOST_COLUMN_PERCENT: u16 = 30;
pub const TARGET_COLUMN_PERCENT: u16 = 35;
pub const COLLECTION_TREE_INDENT: &str = "  ";
pub const COLLECTION_TREE_BRANCH: &str = "└ ";
pub const HEADER_FORWARDS_COMPACT: [&str; 2] = ["Local", "Remote"];
pub const LABEL_COLLECTION_MARK: &str = "•";
pub const LABEL_HOSTS_EMPTY_FILTERED: &str = "No hosts in this collection";

pub const MAX_COLLECTION_NAME_LEN: usize = 48;
pub const MAX_COLLECTIONS: usize = 32;
pub const MAX_HOST_NOTE_LEN: usize = 120;
pub const DIALOG_COLLECTION_HEIGHT: u16 = 9;
pub const DIALOG_COLLECTION_PICK_HEIGHT: u16 = 19;
pub const DIALOG_HOST_NOTE_HEIGHT: u16 = 7;
pub const DIALOG_PARENT_ROW_HEIGHT: u16 = 1;
pub const PANEL_COLLECTION_CREATE_TITLE: &str = " New collection ";
pub const PANEL_COLLECTION_RENAME_TITLE: &str = " Rename collection ";
pub const PANEL_COLLECTION_PICK_TITLE: &str = " Move host to collection ";
pub const PANEL_HOST_NOTE_TITLE: &str = " Host note ";
pub const PANEL_HOST_ADD_TITLE: &str = " Add SSH connection ";
pub const LABEL_DIALOG_COLLECTION_HINT: &str = "Tab: parent  Enter: save  Esc: cancel";
pub const LABEL_DIALOG_COLLECTION_PICK_HINT: &str = "j/k: select  Enter: move  Esc: cancel";
pub const LABEL_DIALOG_HOST_NOTE_HINT: &str = "Enter: save  Esc: cancel";
pub const LABEL_DIALOG_HOST_ADD_HINT: &str = "Tab: next field  Enter: save  Esc: cancel";
pub const LABEL_COLLECTION_DIALOG_FIELD: &str = "Name";
pub const LABEL_PARENT_FIELD: &str = "Parent";
pub const LABEL_PARENT_NONE: &str = "None";
pub const LABEL_HOST_NOTE_FIELD: &str = "Note";
pub const LABEL_PARENT_SEPARATOR: &str = " ⇄ ";

pub const HOST_FORM_LABELS: [&str; 5] = ["Name", "Host", "User", "Port", "Identity file"];
pub const DIALOG_HOST_FIELD_ALIAS: u8 = 0;
pub const DIALOG_HOST_FIELD_HOSTNAME: u8 = 1;
pub const DIALOG_HOST_FIELD_USER: u8 = 2;
pub const DIALOG_HOST_FIELD_PORT: u8 = 3;
pub const DIALOG_HOST_FIELD_IDENTITY: u8 = 4;
pub const DIALOG_HOST_FIELD_COUNT: u8 = 5;
pub const DIALOG_HOST_ADD_HEIGHT: u16 = 12;

pub const MSG_COLLECTION_CREATED: &str = "Collection created: ";
pub const MSG_COLLECTION_RENAMED: &str = "Collection renamed: ";
pub const MSG_COLLECTION_DELETED: &str = "Collection deleted: ";
pub const MSG_NO_COLLECTION_SELECTED: &str = "Select a custom collection first";
pub const MSG_COLLECTION_ADDED: &str = "Moved host to collection: ";
pub const MSG_HOST_NOTE_SAVED: &str = "Saved note for ";
pub const MSG_COLLECTION_PARENT_INVALID: &str = "Invalid parent collection";
pub const MSG_COLLECTION_REMOVED: &str = "Removed host from collection: ";
pub const MSG_COLLECTION_NAME_EMPTY: &str = "Collection name cannot be empty";
pub const MSG_COLLECTION_NAME_INVALID: &str = "Invalid collection name";
pub const MSG_COLLECTION_NAME_TOO_LONG: &str = "Collection name is too long";
pub const MSG_COLLECTION_DUPLICATE: &str = "Collection already exists";
pub const MSG_COLLECTION_NOT_FOUND: &str = "Collection not found";
pub const MSG_COLLECTION_ALL_PROTECTED: &str = "All is built-in and cannot be renamed or deleted";
pub const MSG_COLLECTION_LIMIT: &str = "Maximum number of collections reached";
pub const MSG_COLLECTION_NONE: &str = "Create a collection with n first";
pub const MSG_COLLECTION_NO_HOSTS: &str = "No custom collections available";
pub const MSG_HOST_NOT_IN_COLLECTION: &str = "Host is not in the current collection";
pub const MSG_COLLECTION_HOST_ADDED_ALREADY: &str = "Host is already in this collection";
pub const MSG_COLLECTION_HOST_NOT_FOUND: &str = "Host alias not found in ~/.ssh/config";

pub const KEY_NEW_COLLECTION: char = 'n';
pub const KEY_ADD_HOST: char = 'A';
pub const KEY_ADD_TO_COLLECTION: char = 'a';
pub const KEY_HOST_NOTE: char = 'b';
pub const KEY_HELP: char = '?';
pub const KEY_REMOVE_FROM_COLLECTION: char = 'd';
pub const KEY_DISCONNECT: char = 'q';
pub const KEY_ESC_PREFIX: char = ']';
pub const FOCUS_LABEL_COLLECTIONS: &str = "collections";
pub const FOCUS_LABEL_HOSTS: &str = "hosts";
pub const FOCUS_LABEL_FORWARDS: &str = "forwards";
pub const FOCUS_LABEL_TERMINAL: &str = "terminal";
