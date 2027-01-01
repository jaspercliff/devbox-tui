use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike, Weekday};

use super::constants::*;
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
            TodoStatus::Todo => STATUS_TODO_LABEL,
            TodoStatus::InProgress => STATUS_IN_PROGRESS_LABEL,
            TodoStatus::Done => STATUS_DONE_LABEL,
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            TodoStatus::Todo => STATUS_TODO_ICON,
            TodoStatus::InProgress => STATUS_IN_PROGRESS_ICON,
            TodoStatus::Done => STATUS_DONE_ICON,
        }
    }
}

/// Priority badge for a todo (optional).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    High,
    Medium,
    Low,
}

impl Priority {
    pub fn label(self) -> &'static str {
        match self {
            Priority::High => PRIORITY_HIGH_LABEL,
            Priority::Medium => PRIORITY_MEDIUM_LABEL,
            Priority::Low => PRIORITY_LOW_LABEL,
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Priority::High => PRIORITY_HIGH_BADGE,
            Priority::Medium => PRIORITY_MEDIUM_BADGE,
            Priority::Low => PRIORITY_LOW_BADGE,
        }
    }

    /// Cycle `None → High → Medium → Low → None`.
    pub fn next(current: Option<Self>) -> Option<Self> {
        match current {
            None => Some(Priority::High),
            Some(Priority::High) => Some(Priority::Medium),
            Some(Priority::Medium) => Some(Priority::Low),
            Some(Priority::Low) => None,
        }
    }

    /// Parse CLI input (`high` / `中` / `none` …). `None` means invalid.
    pub fn parse_input(raw: &str) -> Option<Option<Self>> {
        let s = raw.trim().to_lowercase();
        if PRIORITY_INPUTS_NONE.contains(&s.as_str()) {
            return Some(None);
        }
        for (list, value) in [
            (PRIORITY_INPUTS_HIGH, Priority::High),
            (PRIORITY_INPUTS_MEDIUM, Priority::Medium),
            (PRIORITY_INPUTS_LOW, Priority::Low),
        ] {
            if list.contains(&s.as_str()) {
                return Some(Some(value));
            }
        }
        None
    }
}

/// Recurrence rule shared by repeating reminders and repeating tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderRepeat {
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    /// Every `n` days (`n >= 2`).
    EveryNDays(u32),
    /// Every `n` weeks (`n >= 2`).
    EveryNWeeks(u32),
    /// Specific weekdays, indexed Monday (0) through Sunday (6).
    WeekdaysOn([bool; 7]),
    /// The `nth` given weekday of each month (`1..=5`, `0..=6`).
    MonthlyNthWeekday {
        nth: u8,
        weekday: u8,
    },
}

impl ReminderRepeat {
    pub const ALL: [ReminderRepeat; 4] = [
        ReminderRepeat::Daily,
        ReminderRepeat::Weekdays,
        ReminderRepeat::Weekly,
        ReminderRepeat::Monthly,
    ];

    pub fn label(self) -> Cow<'static, str> {
        match self {
            ReminderRepeat::Daily => REPEAT_DAILY_LABEL.into(),
            ReminderRepeat::Weekdays => REPEAT_WEEKDAYS_LABEL.into(),
            ReminderRepeat::Weekly => REPEAT_WEEKLY_LABEL.into(),
            ReminderRepeat::Monthly => REPEAT_MONTHLY_LABEL.into(),
            ReminderRepeat::EveryNDays(n) => {
                format!("{REPEAT_EVERY_PREFIX}{n}{REPEAT_EVERY_DAYS_SUFFIX}").into()
            }
            ReminderRepeat::EveryNWeeks(n) => {
                format!("{REPEAT_EVERY_PREFIX}{n}{REPEAT_EVERY_WEEKS_SUFFIX}").into()
            }
            ReminderRepeat::WeekdaysOn(days) => days
                .iter()
                .enumerate()
                .filter(|(_, enabled)| **enabled)
                .map(|(idx, _)| WEEKDAY_LABELS[idx])
                .collect::<Vec<_>>()
                .join(REPEAT_WEEKDAY_SEPARATOR)
                .into(),
            ReminderRepeat::MonthlyNthWeekday { nth, weekday } => format!(
                "{REPEAT_NTH_PREFIX}{nth}{REPEAT_NTH_MIDDLE}{}",
                WEEKDAY_LABELS[weekday as usize]
            )
            .into(),
        }
    }

    pub fn badge(self) -> String {
        format!("{REPEAT_BADGE_PREFIX}{}", self.label())
    }

    /// Parse a localized label (as exported to Markdown).
    pub fn parse_label(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if let Some(rule) = Self::ALL
            .into_iter()
            .find(|rule| rule.label().as_ref() == s)
        {
            return Some(rule);
        }
        if let Some(body) = s.strip_prefix(REPEAT_EVERY_PREFIX) {
            if let Some(n) = body
                .strip_suffix(REPEAT_EVERY_DAYS_SUFFIX)
                .and_then(|n| n.trim().parse::<u32>().ok())
                .filter(|n| *n >= 2)
            {
                return Some(Self::EveryNDays(n));
            }
            return body
                .strip_suffix(REPEAT_EVERY_WEEKS_SUFFIX)
                .and_then(|n| n.trim().parse::<u32>().ok())
                .filter(|n| *n >= 2)
                .map(Self::EveryNWeeks);
        }
        if let Some(rest) = s.strip_prefix(REPEAT_NTH_PREFIX)
            && let Some((nth_str, weekday_label)) = rest.split_once(REPEAT_NTH_MIDDLE)
            && let Ok(nth) = nth_str.trim().parse::<u8>()
            && (1..=5).contains(&nth)
            && let Some(weekday) = WEEKDAY_LABELS
                .iter()
                .position(|label| *label == weekday_label.trim())
        {
            return Some(Self::MonthlyNthWeekday {
                nth,
                weekday: weekday as u8,
            });
        }
        let days = s
            .split(REPEAT_WEEKDAY_SEPARATOR)
            .map(|label| WEEKDAY_LABELS.iter().position(|w| *w == label.trim()))
            .collect::<Option<Vec<_>>>()?;
        if !days.is_empty() && days.iter().all(|d| *d < WEEKDAY_LABELS.len()) {
            let mut flags = [false; 7];
            for day in days {
                flags[day] = true;
            }
            return Some(Self::WeekdaysOn(flags));
        }
        None
    }

    /// Parse a CLI `:repeat` argument into a rule (or `None` = off).
    pub fn parse_input(raw: &str) -> Option<Option<Self>> {
        let s = raw.trim().to_lowercase();
        if REPEAT_INPUTS_OFF.contains(&s.as_str()) {
            return Some(None);
        }
        if let Some(rule) = Self::ALL
            .into_iter()
            .find(|rule| rule.label().as_ref() == s)
        {
            return Some(Some(rule));
        }
        if REPEAT_INPUTS_DAILY.contains(&s.as_str()) {
            return Some(Some(Self::Daily));
        }
        let mut parts = s.splitn(2, ' ');
        let head = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim();
        match head {
            REPEAT_ARG_EVERY => {
                let n: u32 = arg
                    .strip_suffix(REPEAT_ARG_DAY_SUFFIX)
                    .or_else(|| arg.strip_suffix(REPEAT_ARG_WEEK_SUFFIX))?
                    .parse()
                    .ok()?;
                if n < 2 {
                    return None;
                }
                Some(Some(if arg.ends_with(REPEAT_ARG_WEEK_SUFFIX) {
                    Self::EveryNWeeks(n)
                } else {
                    Self::EveryNDays(n)
                }))
            }
            REPEAT_ARG_WEEKDAYS => {
                let mut flags = [false; 7];
                for token in arg.split(WEEKDAY_INPUT_SEPARATOR) {
                    let idx = WEEKDAY_INPUTS.iter().position(|w| *w == token.trim())?;
                    flags[idx] = true;
                }
                if !flags.iter().any(|f| *f) {
                    return None;
                }
                Some(Some(Self::WeekdaysOn(flags)))
            }
            REPEAT_ARG_NTH => {
                let (nth, weekday) = arg.split_once(REPEAT_ARG_SEPARATOR)?;
                let nth: u8 = nth.trim().parse().ok()?;
                let weekday = WEEKDAY_INPUTS.iter().position(|w| *w == weekday.trim())? as u8;
                if !(1..=5).contains(&nth) {
                    return None;
                }
                Some(Some(Self::MonthlyNthWeekday { nth, weekday }))
            }
            _ => Self::parse_label(raw).map(Some),
        }
    }

    /// Next occurrence strictly after `dt` according to this rule. `anchor_day`
    /// keeps monthly recurrence anchored to the original day of the month so
    /// `1/31 → 2/28 → 3/31` instead of drifting to the 28th forever.
    pub fn next_after(self, dt: NaiveDateTime, anchor_day: u32) -> NaiveDateTime {
        match self {
            ReminderRepeat::Daily => dt + chrono::Duration::days(1),
            ReminderRepeat::Weekdays => {
                let mut next = dt;
                loop {
                    next += chrono::Duration::days(1);
                    if !matches!(next.weekday(), Weekday::Sat | Weekday::Sun) {
                        return next;
                    }
                }
            }
            ReminderRepeat::Weekly => dt + chrono::Duration::days(7),
            ReminderRepeat::Monthly => advance_months_from_anchor(dt, anchor_day, 1),
            ReminderRepeat::EveryNDays(n) => {
                dt + chrono::Duration::days(n.clamp(1, REPEAT_STEP_MAX) as i64)
            }
            ReminderRepeat::EveryNWeeks(n) => {
                dt + chrono::Duration::weeks(n.clamp(1, REPEAT_STEP_MAX) as i64)
            }
            ReminderRepeat::WeekdaysOn(days) => {
                let mut next = dt;
                for _ in 0..WEEKDAY_LABELS.len() {
                    next += chrono::Duration::days(1);
                    if days[next.weekday().num_days_from_monday() as usize] {
                        return next;
                    }
                }
                dt + chrono::Duration::days(1)
            }
            ReminderRepeat::MonthlyNthWeekday { nth, weekday } => {
                if let Some(candidate) = nth_weekday_of_month(dt.year(), dt.month(), nth, weekday)
                    .and_then(|date| date.and_hms_opt(dt.hour(), dt.minute(), dt.second()))
                    && candidate > dt
                {
                    return candidate;
                }
                let next_month = next_month_start(dt);
                nth_weekday_of_month(next_month.year(), next_month.month(), nth, weekday)
                    .and_then(|date| date.and_hms_opt(dt.hour(), dt.minute(), dt.second()))
                    .unwrap_or(dt + chrono::Duration::days(1))
            }
        }
    }

    /// Cycle `None → Daily → Weekdays → Weekly → Monthly → None`, matching the
    /// reminder picker and documentation.
    pub fn cycle(current: Option<Self>) -> Option<Self> {
        match current {
            None => Some(ReminderRepeat::Daily),
            Some(ReminderRepeat::Daily) => Some(ReminderRepeat::Weekdays),
            Some(ReminderRepeat::Weekdays) => Some(ReminderRepeat::Weekly),
            Some(ReminderRepeat::Weekly) => Some(ReminderRepeat::Monthly),
            Some(ReminderRepeat::Monthly) => None,
            Some(_) => None,
        }
    }
}

fn next_month_start(dt: NaiveDateTime) -> NaiveDate {
    let total = dt.year() * 12 + (dt.month() as i32 - 1) + 1;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(dt.date())
}

pub(super) fn nth_weekday_of_month(
    year: i32,
    month: u32,
    nth: u8,
    weekday: u8,
) -> Option<NaiveDate> {
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    let offset = first.weekday().num_days_from_monday() as i32;
    let delta = (weekday as i32 - offset).rem_euclid(7);
    let day = 1 + delta + (nth.clamp(1, 5) as i32 - 1) * 7;
    let last = last_day_of_month(year, month) as i32;
    NaiveDate::from_ymd_opt(year, month, day.min(last) as u32)
}

/// One checklist entry inside a todo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Subtask {
    pub title: String,
    #[serde(default)]
    pub done: bool,
}

/// Advance `dt` by `months` while restoring the original `anchor_day` (clamped
/// to the target month's last day). Anchoring prevents `1/31 → 2/28 → 3/28`
/// drift across short months.
pub(super) fn advance_months_from_anchor(
    dt: NaiveDateTime,
    anchor_day: u32,
    months: u32,
) -> NaiveDateTime {
    let total = dt.year() * 12 + (dt.month() as i32 - 1) + months as i32;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    let last = last_day_of_month(year, month);
    let day = anchor_day.clamp(1, last);
    NaiveDate::from_ymd_opt(year, month, day)
        .and_then(|date| date.and_hms_opt(dt.hour(), dt.minute(), dt.second()))
        .unwrap_or(dt)
}

fn last_day_of_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|first| first.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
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
    /// Optional priority badge.
    #[serde(default)]
    pub priority: Option<Priority>,
    /// Optional due date (`YYYY-MM-DD`).
    #[serde(default)]
    pub due_at: Option<String>,
    /// Optional free-form single-line note.
    #[serde(default)]
    pub notes: Option<String>,
    /// Optional checklist entries.
    #[serde(default)]
    pub subtasks: Vec<Subtask>,
    /// Git branch linked to this todo.
    #[serde(default)]
    pub branch: Option<String>,
    /// Repeat rule for the task itself: completing it spawns the next occurrence.
    #[serde(default)]
    pub task_repeat: Option<ReminderRepeat>,
    /// Original day-of-month anchor for monthly reminder recurrence.
    #[serde(default)]
    pub remind_anchor_day: Option<u32>,
    /// Original day-of-month anchor for monthly due-date recurrence.
    #[serde(default)]
    pub due_anchor_day: Option<u32>,
    /// Last date (`YYYY-MM-DD`) on which a repeating task/reminder may fire.
    #[serde(default)]
    pub repeat_until: Option<String>,
    /// Number of future occurrences still allowed (`None` = unlimited).
    #[serde(default)]
    pub repeat_times: Option<u32>,
}

impl TodoItem {
    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }

    /// Day-of-month anchor for `remind_repeat`, derived from the first
    /// configured reminder if this item predates the anchor field.
    pub fn reminder_anchor_day(&self) -> u32 {
        self.remind_anchor_day
            .or_else(|| {
                self.remind_at
                    .as_deref()
                    .and_then(parse_stamp)
                    .map(|dt| dt.day())
            })
            .unwrap_or(DEFAULT_MONTHLY_ANCHOR_DAY)
    }

    /// Day-of-month anchor for `task_repeat`'s due date.
    pub fn due_anchor_day(&self) -> u32 {
        self.due_anchor_day
            .or_else(|| {
                self.due_at
                    .as_deref()
                    .and_then(|s| NaiveDate::parse_from_str(s, DATE_FMT).ok())
                    .map(|d| d.day())
            })
            .unwrap_or(DEFAULT_MONTHLY_ANCHOR_DAY)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TodoStore {
    /// Schema version for future migrations; legacy files without this field
    /// deserialize as `0` and are normalized to the current version on load.
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub items: Vec<TodoItem>,
    /// User-defined collections. `All` and `归档` are built-in and not stored here.
    #[serde(default)]
    pub collections: Vec<String>,
    /// Collections created automatically for Git repositories. Shown in their
    /// own group below `归档`, so every repository keeps its own collection.
    #[serde(default)]
    pub repo_collections: Vec<String>,
    /// Last collection a todo was created in or moved to; used when adding from All.
    #[serde(default)]
    pub last_collection: Option<String>,
    /// Named filter views `(name, query)` persisted for quick reuse.
    #[serde(default)]
    pub saved_filters: Vec<(String, String)>,
    /// Per-collection icon / color overrides, keyed by collection name.
    #[serde(default)]
    pub collection_styles: BTreeMap<String, CollectionStyle>,
    /// User-created sub-collections nested under repository collections,
    /// keyed by repository collection name (display order preserved).
    #[serde(default)]
    pub repo_sub_collections: BTreeMap<String, Vec<String>>,
    /// Timestamp of the last weekly automatic archive run (Monday 00:00 local
    /// week boundary), persisted so tasks completed mid-week are not archived
    /// until the next Monday.
    #[serde(default)]
    pub last_auto_archive: Option<String>,
}

/// Visual override for a collection row in the sidebar and panel title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CollectionStyle {
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
}

pub(super) fn store_path() -> Option<PathBuf> {
    crate::storage::state_dir().map(|d| d.join("todos.json"))
}

/// Apply schema migrations up to [`STORE_VERSION`]. Newer versions are never
/// migrated here (see `load_from_checked_with_state`).
fn migrate_store(mut store: TodoStore) -> TodoStore {
    match store.version {
        0 => {
            // Legacy files had no `version`, `completed_at`, or `created_at`.
            for item in &mut store.items {
                if item.status == TodoStatus::Done && item.completed_at.is_none() {
                    item.completed_at = Some(
                        item.archived_at
                            .clone()
                            .or_else(|| {
                                (!item.created_at.is_empty()).then(|| item.created_at.clone())
                            })
                            .unwrap_or_else(now_stamp),
                    );
                }
            }
            store.version = STORE_VERSION;
        }
        STORE_VERSION => {}
        _ => {}
    }
    store
}

fn normalize_store(mut store: TodoStore) -> TodoStore {
    store = migrate_store(store);
    let max_id = store.items.iter().map(|i| i.id).max().unwrap_or(0);
    if store.next_id <= max_id {
        store.next_id = max_id + 1;
    }
    if store.next_id == 0 {
        store.next_id = 1;
    }
    // Even for a current-version file, repair completed items that lost
    // `completed_at` (e.g. hand-edited JSON) so auto-archive can pick them up.
    for item in &mut store.items {
        if item.status == TodoStatus::Done && item.completed_at.as_deref().is_none_or(str::is_empty)
        {
            item.completed_at = Some(
                item.archived_at
                    .clone()
                    .or_else(|| (!item.created_at.is_empty()).then(|| item.created_at.clone()))
                    .unwrap_or_else(now_stamp),
            );
        }
    }
    store.collections = dedupe_names(std::mem::take(&mut store.collections));
    store.repo_collections = dedupe_names(std::mem::take(&mut store.repo_collections));
    // A name cannot live in both groups; the repository group owns it.
    store
        .collections
        .retain(|name| !store.repo_collections.contains(name));
    // Sub-collections must belong to a known repository and stay globally unique.
    let mut seen: BTreeSet<String> = store
        .collections
        .iter()
        .chain(store.repo_collections.iter())
        .cloned()
        .collect();
    let mut grouped = std::mem::take(&mut store.repo_sub_collections);
    let mut subs = BTreeMap::new();
    for repo in &store.repo_collections {
        let Some(mut names) = grouped.remove(repo) else {
            continue;
        };
        names.retain(|name| seen.insert(name.clone()));
        if !names.is_empty() {
            subs.insert(repo.clone(), names);
        }
    }
    store.repo_sub_collections = subs;
    store
}

fn empty_store() -> TodoStore {
    TodoStore {
        version: STORE_VERSION,
        next_id: 1,
        ..Default::default()
    }
}

/// Move a `todos.json` aside with `suffix` and a timestamp so a save or
/// migration cannot destroy it.
fn backup_store_file(path: &Path, suffix: &str) -> Option<PathBuf> {
    let name = path.file_name()?.to_string_lossy();
    let stamp = chrono::Local::now().format(COMPACT_STAMP_FMT).to_string();
    let backup = path.with_file_name(format!("{name}.{suffix}-{stamp}"));
    if fs::rename(path, &backup).is_ok() {
        return Some(backup);
    }
    if fs::copy(path, &backup).is_ok() {
        return Some(backup);
    }
    None
}

/// Load a store, reporting and backing up corrupted or newer-version files
/// instead of silently discarding them. `read_only` is set when the file was
/// created by a newer version of the app.
pub(super) fn load_from_checked_with_state(path: &Path) -> (TodoStore, Option<String>, bool) {
    let Ok(content) = fs::read_to_string(path) else {
        return (empty_store(), None, false);
    };
    match serde_json::from_str::<TodoStore>(&content) {
        Ok(store) if store.version > STORE_VERSION => {
            let warning = match backup_store_file(path, FUTURE_BACKUP_SUFFIX) {
                Some(backup) => format!(
                    "{MSG_FUTURE_STORE_PREFIX}{}{MSG_FUTURE_STORE_SUFFIX}{}",
                    store.version,
                    backup.display()
                ),
                None => MSG_FUTURE_STORE_BACKUP_FAILED.to_string(),
            };
            (empty_store(), Some(warning), true)
        }
        Ok(store) => (normalize_store(store), None, false),
        Err(_) => {
            let warning = match backup_store_file(path, CORRUPT_BACKUP_SUFFIX) {
                Some(backup) => format!("{MSG_CORRUPT_STORE_PREFIX}{}", backup.display()),
                None => MSG_CORRUPT_STORE_BACKUP_FAILED.to_string(),
            };
            (empty_store(), Some(warning), false)
        }
    }
}

/// Load a store, reporting (and backing up) a corrupted file instead of
/// silently discarding it.
#[cfg(test)]
pub(super) fn load_from_checked(path: &Path) -> (TodoStore, Option<String>) {
    let (store, warning, _) = load_from_checked_with_state(path);
    (store, warning)
}

#[cfg(test)]
pub(super) fn load_from(path: &Path) -> TodoStore {
    load_from_checked(path).0
}

/// Trim, drop empty names and deduplicate while preserving the original order.
pub(super) fn dedupe_names(names: Vec<String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for name in names {
        let name = name.trim().to_string();
        if !name.is_empty() && !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

/// Keep the previous `todos.json` as `todos.json.bak` before overwriting.
fn backup_existing_file(path: &Path) -> Option<PathBuf> {
    if !path.exists() {
        return None;
    }
    let name = path.file_name()?.to_string_lossy();
    let backup = path.with_file_name(format!("{name}.{BACKUP_SUFFIX}"));
    fs::copy(path, &backup).ok().map(|_| backup)
}

/// Persist the store, keeping one previous copy as `todos.json.bak`.
/// Backup failure is non-fatal, but a serialization or atomic-write failure is
/// reported so the UI can warn the user instead of showing a false success.
pub(super) fn save_to_checked(path: &Path, store: &TodoStore) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(store).map_err(|err| err.to_string())?;
    let _ = backup_existing_file(path);
    crate::storage::write_atomic(path, &json).map_err(|err| err.to_string())
}

#[cfg(test)]
pub(super) fn save_to(path: &Path, store: &TodoStore) {
    let _ = save_to_checked(path, store);
}

pub(super) fn load_store_checked() -> (TodoStore, Option<String>, bool) {
    match store_path() {
        Some(path) => load_from_checked_with_state(&path),
        None => (empty_store(), None, false),
    }
}

pub fn now_stamp() -> String {
    chrono::Local::now().format(DATE_TIME_FMT).to_string()
}

pub(super) fn parse_stamp(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, DATE_TIME_FMT).ok()
}

pub fn today_date() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// Parse a due-date input (`YYYY-MM-DD` or `MM-DD`, current year).
pub fn parse_due_input(input: &str) -> Result<NaiveDate, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(MSG_DUE_INVALID.to_string());
    }
    if let Ok(date) = NaiveDate::parse_from_str(s, DATE_FMT) {
        return Ok(date);
    }
    // `MM-DD` (current year): chrono needs a year to parse a full date.
    let year = today_date().year();
    if let Ok(date) = NaiveDate::parse_from_str(&format!("{year}-{s}"), DATE_FMT) {
        return Ok(date);
    }
    Err(MSG_DUE_INVALID.to_string())
}

/// Preset due date for picker index (`0..DUE_PRESETS.len()`).
pub fn due_preset_date(idx: usize) -> Option<NaiveDate> {
    let days = *DUE_PRESET_DAYS.get(idx)?;
    Some(today_date() + chrono::Duration::days(days))
}

pub fn format_due(date: NaiveDate) -> String {
    date.format(DATE_FMT).to_string()
}

/// Shift a due date forward by repeat rule occurrences, skipping past
/// occurrences until it is on or after `today`. Monthly recurrence restores
/// `anchor_day` (the original due day) so short months do not cause drift.
pub fn shift_due_for_repeat(
    due: NaiveDate,
    rule: ReminderRepeat,
    today: NaiveDate,
    anchor_day: u32,
) -> NaiveDate {
    let base = due
        .and_hms_opt(DAY_START_HOUR, DAY_START_MINUTE, DAY_START_SECOND)
        .unwrap_or_default();
    let mut month_step = 1u32;
    let mut next = due;
    loop {
        match rule {
            ReminderRepeat::Daily => next += chrono::Duration::days(1),
            ReminderRepeat::Weekdays => loop {
                next += chrono::Duration::days(1);
                if !matches!(next.weekday(), Weekday::Sat | Weekday::Sun) {
                    break;
                }
            },
            ReminderRepeat::Weekly => next += chrono::Duration::days(7),
            ReminderRepeat::Monthly => {
                next = advance_months_from_anchor(base, anchor_day, month_step).date();
                month_step += 1;
            }
            ReminderRepeat::MonthlyNthWeekday { nth, weekday } => {
                let total = due.year() * 12 + (due.month() as i32 - 1) + month_step as i32;
                let y = total.div_euclid(12);
                let m = (total.rem_euclid(12) + 1) as u32;
                next = nth_weekday_of_month(y, m, nth, weekday).unwrap_or(due);
                month_step += 1;
            }
            _ => {
                next = rule
                    .next_after(
                        next.and_hms_opt(DAY_START_HOUR, DAY_START_MINUTE, DAY_START_SECOND)
                            .unwrap_or_default(),
                        anchor_day,
                    )
                    .date();
            }
        }
        if next >= today {
            return next;
        }
    }
}

pub const REMINDER_PRESETS: [&str; 5] = [
    REMINDER_PRESET_10M,
    REMINDER_PRESET_30M,
    REMINDER_PRESET_1H,
    REMINDER_PRESET_3H,
    REMINDER_PRESET_TOMORROW,
];

/// Extra picker options after the presets and custom time input.
pub const REMINDER_REPEAT_DAILY: usize = REMINDER_PRESETS.len() + 1;
pub const REMINDER_REPEAT_WEEKLY: usize = REMINDER_PRESETS.len() + 2;
pub const REMINDER_REPEAT_WEEKDAYS: usize = REMINDER_PRESETS.len() + 3;
pub const REMINDER_REPEAT_MONTHLY: usize = REMINDER_PRESETS.len() + 4;
pub const REMINDER_CLEAR: usize = REMINDER_PRESETS.len() + 5;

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
            tomorrow.and_time(chrono::NaiveTime::from_hms_opt(
                DEFAULT_REMINDER_HOUR,
                DEFAULT_REMINDER_MINUTE,
                0,
            )?)
        }
        _ => return None,
    };
    Some(dt.format(DATE_TIME_FMT).to_string())
}

/// Convert a snooze preset index into an absolute stamp from now.
pub fn snooze_stamp(idx: usize) -> Option<String> {
    let minutes = *SNOOZE_MINUTES.get(idx)?;
    let dt = chrono::Local::now().naive_local() + chrono::Duration::minutes(minutes);
    Some(dt.format(DATE_TIME_FMT).to_string())
}

/// Parse user input for a custom reminder time. Accepts `YYYY-MM-DD HH:MM` or
/// `HH:MM` (today, or tomorrow if that time already passed).
pub fn parse_reminder_input(input: &str) -> Result<chrono::NaiveDateTime, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err(MSG_REMINDER_TIME_EMPTY.to_string());
    }
    let now = chrono::Local::now().naive_local();
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, DATE_TIME_FMT) {
        if dt <= now {
            return Err(MSG_REMINDER_TIME_PAST.to_string());
        }
        return Ok(dt);
    }
    if let Ok(time) = chrono::NaiveTime::parse_from_str(s, TIME_FMT) {
        let today = now.date().and_time(time);
        let dt = if today > now {
            today
        } else {
            today + chrono::Duration::days(1)
        };
        return Ok(dt);
    }
    Err(MSG_REMINDER_TIME_INVALID.to_string())
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(super) fn applescript_string(s: &str) -> String {
    let flat = s.replace(['\n', '\r'], " ");
    format!("\"{}\"", flat.replace('\\', "\\\\").replace('"', "\\\""))
}

fn ring_bell() {
    use std::io::Write;
    let _ = std::io::stdout().write_all(&[NOTIFY_BELL_BYTE]);
    let _ = std::io::stdout().flush();
}

#[cfg(target_os = "windows")]
fn windows_notify_script(title: &str, body: &str) -> String {
    use super::constants::{
        WINDOWS_NOTIFY_ESCAPED_QUOTE, WINDOWS_NOTIFY_PREFIX, WINDOWS_NOTIFY_QUOTE,
    };
    let quote = |s: &str| {
        format!(
            "{q}{}{q}",
            s.replace(WINDOWS_NOTIFY_QUOTE, WINDOWS_NOTIFY_ESCAPED_QUOTE),
            q = WINDOWS_NOTIFY_QUOTE
        )
    };
    format!("{WINDOWS_NOTIFY_PREFIX}{}, {}", quote(title), quote(body))
}

/// Fire a desktop notification. Runs detached and never blocks the TUI;
/// falls back to a terminal bell when the platform notifier cannot spawn.
pub(super) fn send_system_notification(title: &str, body: &str) {
    use std::process::{Command, Stdio};

    #[cfg(target_os = "macos")]
    let notified = {
        let script = format!(
            "{APPLESCRIPT_NOTIFY_PREFIX}{}{APPLESCRIPT_NOTIFY_WITH_TITLE}{}",
            applescript_string(body),
            applescript_string(title)
        );
        Command::new(APPLE_NOTIFY_CMD)
            .arg(APPLE_NOTIFY_ARG)
            .arg(script)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    };
    #[cfg(target_os = "linux")]
    let notified = Command::new(LINUX_NOTIFY_CMD)
        .arg(title)
        .arg(body)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok();
    #[cfg(target_os = "windows")]
    let notified = Command::new(super::constants::WINDOWS_NOTIFY_PROGRAM)
        .arg(WINDOWS_SHELL_NO_PROFILE)
        .arg(WINDOWS_SHELL_COMMAND)
        .arg(windows_notify_script(title, body))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok();
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let notified = {
        let _ = (title, body);
        false
    };

    if !notified {
        ring_bell();
    }
}

/// Entries shown in the left sidebar. `All` is always first, user collections
/// follow in user order, the built-in archive separates the user group from the
/// Git repository group, and one entry per known repository comes last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarEntry {
    All,
    Collection(String),
    Archive,
    RepoCollection(String),
    /// User-created collection nested under a repository collection.
    RepoSubCollection {
        repo: String,
        name: String,
    },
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
            TodoColumn::Todo => COLUMN_KEY_TODO,
            TodoColumn::InProgress => COLUMN_KEY_IN_PROGRESS,
            TodoColumn::Done => COLUMN_KEY_DONE,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            COLUMN_KEY_TODO => Some(Self::Todo),
            COLUMN_KEY_IN_PROGRESS => Some(Self::InProgress),
            COLUMN_KEY_DONE => Some(Self::Done),
            _ => None,
        }
    }
}

/// Read-only display ordering for the three board columns. Only [`BoardSort::Manual`]
/// allows drag/keyboard reordering; the others sort a view without touching the
/// persisted store order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoardSort {
    #[default]
    Manual,
    Priority,
    Due,
    Created,
}

impl BoardSort {
    pub const ALL: [BoardSort; 4] = [
        BoardSort::Manual,
        BoardSort::Priority,
        BoardSort::Due,
        BoardSort::Created,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BoardSort::Manual => SORT_MANUAL_LABEL,
            BoardSort::Priority => SORT_PRIORITY_LABEL,
            BoardSort::Due => SORT_DUE_LABEL,
            BoardSort::Created => SORT_CREATED_LABEL,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            BoardSort::Manual => SORT_MANUAL,
            BoardSort::Priority => SORT_PRIORITY,
            BoardSort::Due => SORT_DUE,
            BoardSort::Created => SORT_CREATED,
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|sort| sort.key().eq_ignore_ascii_case(raw.trim()))
    }

    pub fn next(self) -> Self {
        match self {
            BoardSort::Manual => BoardSort::Priority,
            BoardSort::Priority => BoardSort::Due,
            BoardSort::Due => BoardSort::Created,
            BoardSort::Created => BoardSort::Manual,
        }
    }

    pub fn is_read_only(self) -> bool {
        self != BoardSort::Manual
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArchiveTimeFilter {
    #[default]
    All,
    Today,
    Last7Days,
    Last30Days,
}

impl ArchiveTimeFilter {
    pub fn next(self) -> Self {
        match self {
            Self::All => Self::Today,
            Self::Today => Self::Last7Days,
            Self::Last7Days => Self::Last30Days,
            Self::Last30Days => Self::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部时间",
            Self::Today => "今天归档",
            Self::Last7Days => "近 7 天",
            Self::Last30Days => "近 30 天",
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
    /// Stable identity used by session snapshots; repository entries get a
    /// prefix so they never collide with a user collection of the same name.
    pub fn key(&self) -> String {
        match self {
            SidebarEntry::All => SIDEBAR_ALL_KEY.to_string(),
            SidebarEntry::Archive => SIDEBAR_ARCHIVE_KEY.to_string(),
            SidebarEntry::Collection(name) => name.clone(),
            SidebarEntry::RepoCollection(name) => {
                format!("{REPO_ENTRY_KEY_PREFIX}{name}")
            }
            SidebarEntry::RepoSubCollection { repo, name } => {
                format!("{REPO_SUB_ENTRY_KEY_PREFIX}{repo}/{name}")
            }
        }
    }

    /// Name of the underlying collection, shared by all collection kinds.
    pub fn collection_name(&self) -> Option<&str> {
        match self {
            SidebarEntry::Collection(name)
            | SidebarEntry::RepoCollection(name)
            | SidebarEntry::RepoSubCollection { name, .. } => Some(name),
            _ => None,
        }
    }

    /// Human-readable name shown in status bars and exports.
    pub fn label(&self) -> String {
        match self {
            SidebarEntry::All => SIDEBAR_ALL_KEY.to_string(),
            SidebarEntry::Archive => SIDEBAR_ARCHIVE_LABEL.to_string(),
            SidebarEntry::Collection(name)
            | SidebarEntry::RepoCollection(name)
            | SidebarEntry::RepoSubCollection { name, .. } => name.clone(),
        }
    }
}

/// One checklist entry parsed from an imported Markdown file, including all
/// metadata and its nested subtask lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedChecklistItem {
    pub title: String,
    pub tags: Vec<String>,
    pub done: bool,
    pub collection: Option<String>,
    pub remind_at: Option<String>,
    pub remind_repeat: Option<ReminderRepeat>,
    pub priority: Option<Priority>,
    pub due_at: Option<String>,
    pub task_repeat: Option<ReminderRepeat>,
    pub repeat_until: Option<String>,
    pub repeat_times: Option<u32>,
    pub branch: Option<String>,
    pub notes: Option<String>,
    pub subtasks: Vec<Subtask>,
}

impl ParsedChecklistItem {
    pub(crate) fn new(title: String, tags: Vec<String>, done: bool) -> Self {
        Self {
            title,
            tags,
            done,
            collection: None,
            remind_at: None,
            remind_repeat: None,
            priority: None,
            due_at: None,
            task_repeat: None,
            repeat_until: None,
            repeat_times: None,
            branch: None,
            notes: None,
            subtasks: Vec::new(),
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
        ids: Vec<u64>,
        buffer: String,
    },
    NewCollection {
        buffer: String,
        /// Repository the new sub-collection is nested under (`None` = top-level).
        repo: Option<String>,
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
    ConfirmDeleteBatch {
        ids: Vec<u64>,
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
    SnoozePicker {
        id: u64,
        selected: usize,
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
    /// Prompt for the Markdown import source path.
    ImportMarkdown {
        buffer: String,
    },
    /// Generate a Git branch name from the selected todo. English titles skip
    /// this dialog; Chinese titles pick a suggested name (or type their own)
    /// and any title can switch the prefix here.
    BranchName {
        id: u64,
        prefixes: Vec<String>,
        prefix_index: usize,
        buffer: String,
        candidates: Vec<String>,
        selected: Option<usize>,
        /// Whether the active directory is a Git worktree (Enter creates the branch).
        create_repo: bool,
    },
    /// Choose a target collection for one or more todos.
    MovePicker {
        ids: Vec<u64>,
        selected: usize,
    },
    /// Choose a due-date preset for one or more todos.
    DuePicker {
        ids: Vec<u64>,
        selected: usize,
    },
    /// Custom due-date input for one or more todos.
    DueInput {
        ids: Vec<u64>,
        buffer: String,
    },
    /// Single-line notes editor for one todo.
    Notes {
        id: u64,
        buffer: String,
    },
    /// Subtask checklist manager for one todo.
    Subtasks {
        id: u64,
        selected: usize,
    },
    /// Add (`edit_index == None`) or edit one subtask. New subtasks go at
    /// `insert_at` when set (the `o` path), otherwise at the end (`a`).
    SubtaskInput {
        id: u64,
        edit_index: Option<usize>,
        insert_at: Option<usize>,
        origin: SubtaskInputOrigin,
        buffer: String,
    },
    /// Read-only detail view with metadata, notes and subtasks.
    Detail {
        id: u64,
        scroll: usize,
    },
    /// Confirmation preview before importing a Markdown checklist.
    ImportPreview {
        path: String,
        entries: Vec<ParsedChecklistItem>,
        duplicates: usize,
        selected: usize,
    },
    /// Missed and upcoming reminders with jump-to-todo navigation.
    ReminderList {
        selected: usize,
    },
    /// Streaming AI subtask-splitting viewer for one todo (`Enter` applies).
    AiSubtasks {
        id: u64,
        viewer: crate::modules::ai::AiViewer,
    },
}

/// Where a [`TodoModal::SubtaskInput`] was opened from, so cancel / save can
/// return to the right view and selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtaskInputOrigin {
    /// Opened from the subtask manager modal (its selected row, `0` = `own`).
    Modal { selected: usize },
    /// Opened directly on an inline subtask row in the board.
    Board { selected_subtask: Option<usize> },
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

/// Mouse drag state for reordering inline subtasks under one board todo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TodoSubtaskDrag {
    pub item_id: u64,
    pub from_row: usize,
    pub target_row: usize,
}

/// Mouse drag state for reordering sidebar collections vertically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoCollectionDrag {
    /// Collection entry being dragged (`Collection` or `RepoSubCollection`).
    pub entry: SidebarEntry,
    /// Hovered sibling entry index in `sidebar_entries()`.
    pub target: usize,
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
    /// Active read-only sort view for board columns (not persisted).
    pub board_sort: BoardSort,
    /// Focused inline subtask row under the selected board todo (`None` = the
    /// todo itself). Cleared whenever the board selection / column changes.
    pub selected_subtask: Option<usize>,
    /// First rendered board row of the active column, captured after the last
    /// render so mouse hit-testing matches the scrolled viewport.
    pub(super) board_scroll_col: TodoColumn,
    pub(super) board_scroll_offset: usize,
    /// `g` motion prefix armed: `gg` jumps to the first entry.
    pub pending_g: bool,
    /// Case-insensitive substring filter applied to visible todo titles/tags/notes.
    pub filter: String,
    /// Active tag filter (exact, case-insensitive match against `TodoItem::tags`).
    pub tag_filter: Option<String>,
    /// Archive time-range filter (only applied in `SidebarEntry::Archive`).
    pub archive_time_filter: ArchiveTimeFilter,
    /// Archive collection filter: `None` = all, `Some(Some(name))` = collection, `Some(None)` = uncategorized.
    pub archive_collection_filter: Option<Option<String>>,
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
    /// Multi-step undo snapshots of the whole store (newest last).
    pub(super) undo: Vec<TodoStore>,
    /// Approximate JSON byte size of each snapshot in `undo` (same order).
    pub(super) undo_sizes: Vec<usize>,
    /// Running sum of `undo_sizes`, capped by [`UNDO_MAX_BYTES`].
    pub(super) undo_bytes: usize,
    /// Ids marked for batch operations in the board.
    pub multi_selected: Vec<u64>,
    /// Anchor row for Shift+Up/Down range selection in the active column.
    pub multi_anchor: Option<usize>,
    /// Todos whose inline subtask rows are collapsed (no extra display marks).
    pub collapsed_todos: Vec<u64>,
    /// Repository collections whose nested sub-collections are collapsed in the sidebar.
    pub collapsed_repos: BTreeSet<String>,
    /// Active mouse drag for inline subtask reordering.
    pub subtask_drag: Option<TodoSubtaskDrag>,
    /// Active mouse drag for reordering sidebar collections.
    pub collection_drag: Option<TodoCollectionDrag>,
    /// Rendered sidebar rows as `(absolute_y, sidebar entry index)`; captured
    /// during render so collection drag hit-testing matches what is on screen.
    pub(super) sidebar_hit_rows: Vec<(u16, usize)>,
    /// Collection of the Git repository the app was started in (if any).
    /// All known repositories live in `store.repo_collections`.
    pub repo_collection: Option<String>,
    /// Cached current Git branch of the active repository (for matching todos).
    pub current_branch: Option<String>,
    pub(super) last_branch_check: Instant,
    /// Startup warning (e.g. corrupted todos.json was backed up), shown once.
    pub(super) load_warning: Option<String>,
    /// Set when `todos.json` was created by a newer schema version; blocks all
    /// writes so an older binary cannot silently downgrade the data.
    pub(super) read_only: bool,
    /// Last disk write failure, surfaced as an error toast on the next tick.
    pub(super) save_error: Option<String>,
    /// True when the in-memory store has changes not yet written to disk.
    pub(super) persist_dirty: bool,
    /// When the first unflushed change was queued (for debounce).
    pub(super) persist_since: Option<Instant>,
    /// Ids of stale reminders missed while the app was closed, shown in the
    /// missed-reminder view until dismissed.
    pub missed_reminders: Vec<u64>,
    /// Ids from the most recent notification batch, marked in the reminder list.
    pub last_notified_ids: Vec<u64>,
    /// True while an AI branch-name request is in flight for the dialog.
    pub ai_pending: bool,
    /// Monotonic AI request id; older replies are discarded.
    pub ai_request_seq: u64,
}
