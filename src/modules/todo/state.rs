use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    #[default]
    Todo,
    InProgress,
    Done,
}

impl TodoStatus {
    pub const ALL: [TodoStatus; 3] = [TodoStatus::Todo, TodoStatus::InProgress, TodoStatus::Done];

    pub fn index(self) -> usize {
        match self {
            TodoStatus::Todo => 0,
            TodoStatus::InProgress => 1,
            TodoStatus::Done => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TodoStatus::Todo => "未开始",
            TodoStatus::InProgress => "进行中",
            TodoStatus::Done => "已完成",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            TodoStatus::Todo => "○",
            TodoStatus::InProgress => "◐",
            TodoStatus::Done => "✓",
        }
    }
}

/// Recurrence rule for a todo reminder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderRepeat {
    Daily,
    Weekly,
}

impl ReminderRepeat {
    pub fn label(self) -> &'static str {
        match self {
            ReminderRepeat::Daily => "每天",
            ReminderRepeat::Weekly => "每周",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            ReminderRepeat::Daily => "↻每天",
            ReminderRepeat::Weekly => "↻每周",
        }
    }

    pub fn days(self) -> i64 {
        match self {
            ReminderRepeat::Daily => 1,
            ReminderRepeat::Weekly => 7,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: u64,
    pub title: String,
    #[serde(default)]
    pub status: TodoStatus,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(default)]
    pub archived_at: Option<String>,
    /// Collection this todo belongs to; `None` means uncategorized (only shown in `All`).
    #[serde(default)]
    pub collection: Option<String>,
    /// Optional reminder time (`YYYY-MM-DD HH:MM`); `None` means no reminder.
    #[serde(default)]
    pub remind_at: Option<String>,
    /// Whether the system notification for `remind_at` has already been fired.
    #[serde(default)]
    pub remind_fired: bool,
    /// Repeat rule for the reminder (`None` = one-shot).
    #[serde(default)]
    pub remind_repeat: Option<ReminderRepeat>,
}

impl TodoItem {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TodoStore {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub items: Vec<TodoItem>,
    /// User-defined collections. `All` and `归档` are built-in and not stored here.
    #[serde(default)]
    pub collections: Vec<String>,
}

pub(super) fn store_path() -> Option<PathBuf> {
    crate::storage::state_dir().map(|d| d.join("todos.json"))
}

pub(super) fn load_from(path: &Path) -> TodoStore {
    let mut store: TodoStore = fs::read_to_string(path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default();
    let max_id = store.items.iter().map(|i| i.id).max().unwrap_or(0);
    if store.next_id <= max_id {
        store.next_id = max_id + 1;
    }
    if store.next_id == 0 {
        store.next_id = 1;
    }
    // Deduplicate collection names and drop empty ones.
    let mut seen: Vec<String> = Vec::new();
    for name in std::mem::take(&mut store.collections) {
        let name = name.trim().to_string();
        if !name.is_empty() && !seen.contains(&name) {
            seen.push(name);
        }
    }
    store.collections = seen;
    store
}

pub(super) fn save_to(path: &Path, store: &TodoStore) {
    if let Ok(json) = serde_json::to_vec_pretty(store) {
        let _ = crate::storage::write_atomic(path, &json);
    }
}

pub(super) fn load_store() -> TodoStore {
    match store_path() {
        Some(path) => load_from(&path),
        None => TodoStore {
            next_id: 1,
            items: Vec::new(),
            collections: Vec::new(),
        },
    }
}

pub fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

pub(super) fn parse_stamp(s: &str) -> Option<chrono::NaiveDateTime> {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").ok()
}

pub const REMINDER_PRESETS: [&str; 5] = [
    "10 分钟后",
    "30 分钟后",
    "1 小时后",
    "3 小时后",
    "明天 09:00",
];

/// Extra picker options after the presets and custom time input.
pub const REMINDER_REPEAT_DAILY: usize = REMINDER_PRESETS.len() + 1;
pub const REMINDER_REPEAT_WEEKLY: usize = REMINDER_PRESETS.len() + 2;
pub const REMINDER_CLEAR: usize = REMINDER_PRESETS.len() + 3;

/// Convert the preset index into an absolute reminder stamp.
pub fn preset_reminder_stamp(idx: usize) -> Option<String> {
    let now = chrono::Local::now().naive_local();
    let dt = match idx {
        0 => now + chrono::Duration::minutes(10),
        1 => now + chrono::Duration::minutes(30),
        2 => now + chrono::Duration::hours(1),
        3 => now + chrono::Duration::hours(3),
        4 => {
            let tomorrow = now.date().succ_opt()?;
            tomorrow.and_time(chrono::NaiveTime::from_hms_opt(9, 0, 0)?)
        }
        _ => return None,
    };
    Some(dt.format("%Y-%m-%d %H:%M").to_string())
}

/// Parse user input for a custom reminder time. Accepts `YYYY-MM-DD HH:MM` or
/// `HH:MM` (today, or tomorrow if that time already passed).
pub fn parse_reminder_input(input: &str) -> Result<chrono::NaiveDateTime, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("请输入提醒时间".to_string());
    }
    let now = chrono::Local::now().naive_local();
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M") {
        if dt <= now {
            return Err("提醒时间必须晚于当前时间".to_string());
        }
        return Ok(dt);
    }
    if let Ok(time) = chrono::NaiveTime::parse_from_str(s, "%H:%M") {
        let today = now.date().and_time(time);
        let dt = if today > now {
            today
        } else {
            today + chrono::Duration::days(1)
        };
        return Ok(dt);
    }
    Err("时间格式无效，请使用 YYYY-MM-DD HH:MM 或 HH:MM".to_string())
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(super) fn applescript_string(s: &str) -> String {
    let flat = s.replace(['\n', '\r'], " ");
    format!("\"{}\"", flat.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Fire a desktop notification. Runs detached and never blocks the TUI.
pub(super) fn send_system_notification(title: &str, body: &str) {
    use std::process::{Command, Stdio};

    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "display notification {} with title {}",
            applescript_string(body),
            applescript_string(title)
        );
        let _ = Command::new("osascript")
            .arg("-e")
            .arg(script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("notify-send")
            .arg(title)
            .arg(body)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (title, body);
    }
}

/// Entries shown in the left sidebar. `All` is always first, custom collections
/// follow in user order, and the built-in archive is pinned at the bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarEntry {
    All,
    Collection(String),
    Archive,
}

/// Selected column in the right-hand board (status view only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoColumn {
    Todo,
    InProgress,
    Done,
}

impl TodoColumn {
    pub const ALL: [TodoColumn; 3] = [TodoColumn::Todo, TodoColumn::InProgress, TodoColumn::Done];

    pub fn status(self) -> TodoStatus {
        match self {
            TodoColumn::Todo => TodoStatus::Todo,
            TodoColumn::InProgress => TodoStatus::InProgress,
            TodoColumn::Done => TodoStatus::Done,
        }
    }

    pub fn from_status(status: TodoStatus) -> Self {
        match status {
            TodoStatus::Todo => TodoColumn::Todo,
            TodoStatus::InProgress => TodoColumn::InProgress,
            TodoStatus::Done => TodoColumn::Done,
        }
    }

    pub fn index(self) -> usize {
        match self {
            TodoColumn::Todo => 0,
            TodoColumn::InProgress => 1,
            TodoColumn::Done => 2,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            TodoColumn::Todo => "todo",
            TodoColumn::InProgress => "in_progress",
            TodoColumn::Done => "done",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "todo" => Some(Self::Todo),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoFocus {
    Sidebar,
    List,
}

impl TodoFocus {
    pub fn key(self) -> &'static str {
        match self {
            TodoFocus::Sidebar => "sidebar",
            TodoFocus::List => "list",
        }
    }
}

impl SidebarEntry {
    pub fn key(&self) -> String {
        match self {
            SidebarEntry::All => "All".to_string(),
            SidebarEntry::Archive => "Archive".to_string(),
            SidebarEntry::Collection(name) => name.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TodoModal {
    None,
    New {
        buffer: String,
    },
    Edit {
        id: u64,
        buffer: String,
    },
    Tags {
        id: u64,
        buffer: String,
    },
    NewCollection {
        buffer: String,
    },
    RenameCollection {
        old: String,
        buffer: String,
    },
    ConfirmDelete {
        id: u64,
        title: String,
        from_archive: bool,
    },
    ConfirmDeleteCollection {
        name: String,
    },
    ConfirmClearArchive,
    ReminderPicker {
        id: u64,
        selected: usize,
    },
    ReminderInput {
        id: u64,
        buffer: String,
    },
    /// Live title filter; `original` is restored if the user cancels with `Esc`.
    Filter {
        buffer: String,
        original: String,
    },
    /// Tag picker for filtering the board by tag.
    TagPicker {
        selected: usize,
    },
    /// Prompt for the Markdown export destination.
    ExportMarkdown {
        buffer: String,
    },
}

/// Mouse drag-and-drop state for reordering todos within/between board columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TodoDrag {
    pub item_id: u64,
    pub from_col: TodoColumn,
    pub from_row: usize,
    pub target_col: TodoColumn,
    pub target_row: usize,
}

/// In-memory snapshot of the most recent destructive operation, so `u` can
/// restore it without touching disk until the undo itself is persisted.
#[derive(Debug, Clone)]
pub enum TodoUndo {
    DeleteItem(TodoItem),
    ClearArchive(Vec<TodoItem>),
    DeleteCollection {
        name: String,
        index: usize,
        moved: Vec<u64>,
    },
}

pub struct TodoModule {
    pub store: TodoStore,
    /// Where to persist changes; `None` disables disk writes (used by tests).
    pub(super) path: Option<PathBuf>,
    pub focus: TodoFocus,
    /// Selected index in [`Self::sidebar_entries`].
    pub sidebar_selected: usize,
    /// Selected row in the right-hand list for the current sidebar entry.
    pub list_selected: usize,
    /// Selected column in the three-column board.
    pub board_column: TodoColumn,
    /// Selected row inside the current board column.
    pub board_selected: usize,
    /// `Space` prefix armed: next `h`/`l` moves the selected item between columns.
    pub space_pending: bool,
    /// Case-insensitive substring filter applied to visible todo titles.
    pub filter: String,
    /// Active tag filter (exact, case-insensitive match against `TodoItem::tags`).
    pub tag_filter: Option<String>,
    /// Active mouse drag-and-drop operation.
    pub drag: Option<TodoDrag>,
    /// Last rendered body rect (used to translate mouse coordinates).
    pub last_area: Rect,
    pub modal: TodoModal,
    pub sidebar_state: ListState,
    pub list_state: ListState,
    pub(super) last_archive_check: Instant,
    pub(super) last_reminder_check: Instant,
    /// Disabled in tests (`path == None`) so unit tests never pop desktop notifications.
    pub(super) system_notify: bool,
    pub(super) undo: Option<TodoUndo>,
}
