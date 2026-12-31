use std::path::PathBuf;
use std::sync::OnceLock;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const ENV_HTTP_WORK_DIR: &str = "XDECK_HTTP_WORK_DIR";
const ENV_HTTP_WORKSPACES: &str = "XDECK_HTTP_WORKSPACES";
const ENV_CODE_REPO: &str = "XDECK_CODE_REPO";
const ENV_SSH_HOSTS: &str = "XDECK_SSH_HOSTS";
const WORKSPACES_SEPARATOR: char = ',';
const MAX_HTTP_WORKSPACES: usize = 20;
const MAX_HTTP_WORKSPACE_PATH_CHARS: usize = 512;
const DEFAULT_HTTP_WORK_DIR_NAME: &str = "x-http";

const ENV_KEYMAP_TELESCOPE: &str = "XDECK_KEYMAP_TELESCOPE";
const ENV_KEYMAP_COMMAND: &str = "XDECK_KEYMAP_COMMAND";
const ENV_KEYMAP_HELP: &str = "XDECK_KEYMAP_HELP";
const ENV_KEYMAP_QUIT: &str = "XDECK_KEYMAP_QUIT";
const ENV_KEYMAP_TABS: &str = "XDECK_KEYMAP_TABS";
const ENV_GIT_BRANCH_PREFIXES: &str = "XDECK_GIT_BRANCH_PREFIXES";
const ENV_AI_MODEL: &str = "XDECK_AI_MODEL";
const ENV_AI_COMMAND: &str = "XDECK_AI_COMMAND";
const AI_MODEL_MAX_CHARS: usize = 128;
const AI_MODEL_EXTRA_CHARS: &[char] = &['/', '.', '_', '-', '+', '@', ':', '#'];
const AI_COMMAND_MAX_TOKENS: usize = 32;
const AI_COMMAND_TOKEN_MAX_CHARS: usize = 1024;
const AI_COMMAND_ENV_JSON_PREFIX: char = '[';
const DEFAULT_BRANCH_PREFIXES: &[&str] = &[
    "feat", "fix", "hotfix", "refactor", "docs", "chore", "test", "perf", "style", "build", "ci",
    "revert",
];
const BRANCH_PREFIX_SEPARATOR: char = ',';
const BRANCH_PREFIX_EXTRA_CHARS: &[char] = &['-', '_'];

const DEFAULT_TELESCOPE_KEY: &str = "Ctrl+P";
const DEFAULT_COMMAND_KEY: &str = ":";
const DEFAULT_HELP_KEY: &str = "?";
const DEFAULT_QUIT_KEY: &str = "q";
const DEFAULT_TAB_KEYS: [&str; 7] = ["1", "2", "3", "4", "5", "6", "7"];
const DEFAULT_TABS_HINT: &str = "1-7:buf";
const SSH_HOSTS_SEPARATOR: char = ',';
const HINT_SUFFIX_BUF: &str = ":buf";
const HINT_JOINER: &str = "/";

const KEY_SEPARATOR: char = '+';
const MODIFIER_CTRL: &str = "ctrl";
const MODIFIER_CONTROL: &str = "control";
const MODIFIER_ALT: &str = "alt";
const MODIFIER_OPTION: &str = "option";
const MODIFIER_SHIFT: &str = "shift";
const MODIFIER_SUPER: &str = "super";
const MODIFIER_CMD: &str = "cmd";
const MOD_LABEL_CTRL: &str = "Ctrl+";
const MOD_LABEL_ALT: &str = "Alt+";
const MOD_LABEL_SUPER: &str = "Super+";

const KEY_ESC: &str = "esc";
const KEY_ESCAPE: &str = "escape";
const KEY_ENTER: &str = "enter";
const KEY_RETURN: &str = "return";
const KEY_TAB: &str = "tab";
const KEY_BACKTAB: &str = "backtab";
const KEY_BACKSPACE: &str = "backspace";
const KEY_UP: &str = "up";
const KEY_DOWN: &str = "down";
const KEY_LEFT: &str = "left";
const KEY_RIGHT: &str = "right";
const KEY_HOME: &str = "home";
const KEY_END: &str = "end";
const KEY_PAGEUP: &str = "pageup";
const KEY_PAGEDOWN: &str = "pagedown";
const KEY_DELETE: &str = "delete";
const KEY_INSERT: &str = "insert";
const KEY_SPACE: &str = "space";
const KEY_F_PREFIX: &str = "f";
const KEY_F_LABEL_PREFIX: &str = "F";
const KEY_F_MIN: u8 = 1;
const KEY_F_MAX: u8 = 12;

/// Color scheme. `Light` uses dark foregrounds and high-contrast accents so
/// the UI stays readable on light-background terminals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub fn from_env_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// A single keyboard combination, e.g. `Ctrl+P`, `Alt+Enter`, `:`, `F2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCombo {
    pub code: KeyCode,
    /// `SHIFT` is normalized away: terminals report it inconsistently for
    /// printable characters and uppercase letters are handled by `KeyCode`.
    pub modifiers: KeyModifiers,
}

impl KeyCombo {
    pub fn parse(spec: &str) -> Option<Self> {
        if spec.is_empty() {
            return None;
        }
        let normalized = if spec == " " { KEY_SPACE } else { spec };
        let mut tokens: Vec<&str> = normalized.split(KEY_SEPARATOR).map(str::trim).collect();
        let key = tokens.pop()?;
        if key.is_empty() {
            return None;
        }
        let mut modifiers = KeyModifiers::NONE;
        for token in tokens {
            match token.to_ascii_lowercase().as_str() {
                MODIFIER_CTRL | MODIFIER_CONTROL => modifiers |= KeyModifiers::CONTROL,
                MODIFIER_ALT | MODIFIER_OPTION => modifiers |= KeyModifiers::ALT,
                MODIFIER_SHIFT => modifiers |= KeyModifiers::SHIFT,
                MODIFIER_SUPER | MODIFIER_CMD => modifiers |= KeyModifiers::SUPER,
                _ => return None,
            }
        }
        let code = parse_key_code(key)?;
        let code = match code {
            KeyCode::Char(c) if modifiers != KeyModifiers::NONE => {
                KeyCode::Char(c.to_ascii_lowercase())
            }
            other => other,
        };
        Some(Self {
            code,
            modifiers: modifiers & !KeyModifiers::SHIFT,
        })
    }

    pub fn matches(&self, event: KeyEvent) -> bool {
        if (event.modifiers & !KeyModifiers::SHIFT) != self.modifiers {
            return false;
        }
        match (self.code, event.code) {
            (KeyCode::Char(expected), KeyCode::Char(actual))
                if self.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                expected.eq_ignore_ascii_case(&actual)
            }
            _ => self.code == event.code,
        }
    }

    pub fn label(&self) -> String {
        let mut out = String::new();
        if self.modifiers.contains(KeyModifiers::CONTROL) {
            out.push_str(MOD_LABEL_CTRL);
        }
        if self.modifiers.contains(KeyModifiers::ALT) {
            out.push_str(MOD_LABEL_ALT);
        }
        if self.modifiers.contains(KeyModifiers::SUPER) {
            out.push_str(MOD_LABEL_SUPER);
        }
        let key = match self.code {
            KeyCode::Char(' ') => KEY_SPACE.to_string(),
            KeyCode::Char(c) => {
                if self.modifiers.contains(KeyModifiers::CONTROL) {
                    c.to_ascii_uppercase().to_string()
                } else {
                    c.to_string()
                }
            }
            KeyCode::Esc => KEY_ESC.to_string(),
            KeyCode::Enter => KEY_ENTER.to_string(),
            KeyCode::Tab => KEY_TAB.to_string(),
            KeyCode::BackTab => KEY_BACKTAB.to_string(),
            KeyCode::Backspace => KEY_BACKSPACE.to_string(),
            KeyCode::Up => KEY_UP.to_string(),
            KeyCode::Down => KEY_DOWN.to_string(),
            KeyCode::Left => KEY_LEFT.to_string(),
            KeyCode::Right => KEY_RIGHT.to_string(),
            KeyCode::Home => KEY_HOME.to_string(),
            KeyCode::End => KEY_END.to_string(),
            KeyCode::PageUp => KEY_PAGEUP.to_string(),
            KeyCode::PageDown => KEY_PAGEDOWN.to_string(),
            KeyCode::Delete => KEY_DELETE.to_string(),
            KeyCode::Insert => KEY_INSERT.to_string(),
            KeyCode::F(n) => format!("{KEY_F_LABEL_PREFIX}{n}"),
            other => format!("{other:?}"),
        };
        out.push_str(&key);
        out
    }
}

impl Serialize for KeyCombo {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.label())
    }
}

fn parse_key_code(raw: &str) -> Option<KeyCode> {
    if raw.chars().count() == 1 {
        return Some(KeyCode::Char(raw.chars().next().unwrap()));
    }
    match raw.to_ascii_lowercase().as_str() {
        KEY_ESC | KEY_ESCAPE => Some(KeyCode::Esc),
        KEY_ENTER | KEY_RETURN => Some(KeyCode::Enter),
        KEY_TAB => Some(KeyCode::Tab),
        KEY_BACKTAB => Some(KeyCode::BackTab),
        KEY_BACKSPACE => Some(KeyCode::Backspace),
        KEY_UP => Some(KeyCode::Up),
        KEY_DOWN => Some(KeyCode::Down),
        KEY_LEFT => Some(KeyCode::Left),
        KEY_RIGHT => Some(KeyCode::Right),
        KEY_HOME => Some(KeyCode::Home),
        KEY_END => Some(KeyCode::End),
        KEY_PAGEUP => Some(KeyCode::PageUp),
        KEY_PAGEDOWN => Some(KeyCode::PageDown),
        KEY_DELETE => Some(KeyCode::Delete),
        KEY_INSERT => Some(KeyCode::Insert),
        KEY_SPACE => Some(KeyCode::Char(' ')),
        _ => {
            let lowered = raw.to_ascii_lowercase();
            let rest = lowered.strip_prefix(KEY_F_PREFIX)?;
            let n: u8 = rest.parse().ok()?;
            (KEY_F_MIN..=KEY_F_MAX)
                .contains(&n)
                .then_some(KeyCode::F(n))
        }
    }
}

/// Global action resolved from a `KeyEvent`, in precedence order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalAction {
    Telescope,
    Command,
    Help,
    Quit,
    SwitchTab(usize),
}

/// Overrides for global (Normal mode) keybindings in `config.json`.
#[derive(Debug, Clone, Serialize)]
pub struct KeymapConfig {
    pub telescope: KeyCombo,
    pub command: KeyCombo,
    pub help: KeyCombo,
    pub quit: KeyCombo,
    pub tabs: Vec<KeyCombo>,
}

impl Default for KeymapConfig {
    fn default() -> Self {
        Self {
            telescope: KeyCombo::parse(DEFAULT_TELESCOPE_KEY).unwrap(),
            command: KeyCombo::parse(DEFAULT_COMMAND_KEY).unwrap(),
            help: KeyCombo::parse(DEFAULT_HELP_KEY).unwrap(),
            quit: KeyCombo::parse(DEFAULT_QUIT_KEY).unwrap(),
            tabs: DEFAULT_TAB_KEYS
                .iter()
                .filter_map(|s| KeyCombo::parse(s))
                .collect(),
        }
    }
}

impl KeymapConfig {
    /// Resolve a key press to a global action. Individual invalid overrides fall
    /// back to their defaults during deserialization.
    pub fn resolve(&self, event: KeyEvent) -> Option<GlobalAction> {
        if self.telescope.matches(event) {
            return Some(GlobalAction::Telescope);
        }
        if self.command.matches(event) {
            return Some(GlobalAction::Command);
        }
        if self.help.matches(event) {
            return Some(GlobalAction::Help);
        }
        if self.quit.matches(event) {
            return Some(GlobalAction::Quit);
        }
        for (idx, combo) in self.tabs.iter().enumerate() {
            if combo.matches(event) {
                return Some(GlobalAction::SwitchTab(idx));
            }
        }
        None
    }

    pub fn tab_labels(&self) -> Vec<String> {
        self.tabs.iter().map(KeyCombo::label).collect()
    }

    pub fn tabs_hint(&self) -> String {
        let labels = self.tab_labels();
        if labels.len() == DEFAULT_TAB_KEYS.len()
            && labels
                .iter()
                .zip(DEFAULT_TAB_KEYS)
                .all(|(actual, expected)| actual == expected)
        {
            DEFAULT_TABS_HINT.to_string()
        } else {
            format!("{}{HINT_SUFFIX_BUF}", labels.join(HINT_JOINER))
        }
    }
}

#[derive(Deserialize, Default)]
struct KeymapRaw {
    telescope: Option<String>,
    command: Option<String>,
    help: Option<String>,
    quit: Option<String>,
    tabs: Option<Vec<String>>,
}

impl<'de> Deserialize<'de> for KeymapConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = KeymapRaw::deserialize(deserializer)?;
        let defaults = Self::default();
        Ok(Self {
            telescope: raw
                .telescope
                .as_deref()
                .and_then(KeyCombo::parse)
                .unwrap_or(defaults.telescope),
            command: raw
                .command
                .as_deref()
                .and_then(KeyCombo::parse)
                .unwrap_or(defaults.command),
            help: raw
                .help
                .as_deref()
                .and_then(KeyCombo::parse)
                .unwrap_or(defaults.help),
            quit: raw
                .quit
                .as_deref()
                .and_then(KeyCombo::parse)
                .unwrap_or(defaults.quit),
            tabs: raw
                .tabs
                .filter(|list| !list.is_empty())
                .map(|list| {
                    list.iter()
                        .take(DEFAULT_TAB_KEYS.len())
                        .filter_map(|s| KeyCombo::parse(s))
                        .collect()
                })
                .filter(|tabs: &Vec<KeyCombo>| !tabs.is_empty())
                .unwrap_or(defaults.tabs),
        })
    }
}

/// User configuration loaded from `~/.xdeck/config.json` (or
/// `XDECK_CONFIG`). Every field has a default and can be overridden by
/// `XDECK_*` environment variables.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: Theme,
    /// Main event loop tick in milliseconds.
    pub tick_ms: u64,
    /// How often (seconds) to check whether the weekly auto-archive (Monday
    /// 00:00 local time) is due.
    pub auto_archive_check_secs: u64,
    /// How often (seconds) to check for due todo reminders.
    pub reminder_check_secs: u64,
    /// How often (seconds) to persist the UI session.
    pub session_save_secs: u64,
    /// Fixed working directory for HTTP OpenCollection requests. When set it
    /// takes precedence over cwd auto-discovery, so the app can be started
    /// from anywhere. Defaults to `None` (auto-discover, then scratch dir).
    pub http_work_dir: Option<String>,
    /// Favorite HTTP OpenCollection workspaces offered in the picker when no
    /// workspace is discovered from the current directory. Supports `~`.
    pub http_workspaces: Vec<String>,
    /// Code repository root used to resolve `x-code` request bindings and to
    /// scan source files for the `gl` picker. Supports `~`; when `None` the
    /// nearest ancestor with Gradle settings / `.git` is used.
    pub code_repo: Option<String>,
    /// Check GitHub Releases for a newer version in the background on startup.
    pub check_updates: bool,
    /// Minimum interval (hours) between background update checks. The last
    /// result is cached in `~/.xdeck/update_check.json`.
    pub update_check_interval_hours: u64,
    /// Overrides for global (Normal mode) keyboard shortcuts.
    pub keymap: KeymapConfig,
    /// Prefixes offered when generating a Git branch name from a todo.
    pub git_branch_prefixes: Vec<String>,
    /// Command template used for TUI AI drafts (commit message / branch name).
    /// First token is the executable (or wrapper script); `{prompt}` and
    /// `{model}` placeholders are substituted at runtime. Defaults to
    /// `opencode run --format json --title ... --model {model} {prompt}`;
    /// other CLI tools (e.g. `["claude", "-p", "{prompt}"]`) also work.
    pub ai_command: Vec<String>,
    /// Value substituted for `{model}` in `ai_command`. `None` omits the
    /// standalone `{model}` token (and its preceding flag).
    pub ai_model: Option<String>,
    /// Extra SSH host aliases shown in the Ssh module alongside `~/.ssh/config`.
    pub ssh_hosts: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            tick_ms: 250,
            auto_archive_check_secs: 60,
            reminder_check_secs: 1,
            session_save_secs: 5,
            http_work_dir: None,
            http_workspaces: Vec::new(),
            code_repo: None,
            check_updates: true,
            update_check_interval_hours: 24,
            keymap: KeymapConfig::default(),
            git_branch_prefixes: default_branch_prefixes(),
            ai_command: crate::modules::ai::constants::default_ai_command(),
            ai_model: None,
            ssh_hosts: Vec::new(),
        }
    }
}

impl Config {
    /// Parse a JSON string, apply environment overrides and clamp values.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let mut config: Self = serde_json::from_str(text)?;
        config.apply_env();
        config.clamp();
        Ok(config)
    }

    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| Self::from_json(&text).ok())
            .unwrap_or_else(|| {
                let mut config = Self::default();
                config.apply_env();
                config.clamp();
                config
            })
    }

    fn apply_env(&mut self) {
        if let Ok(value) = std::env::var("XDECK_THEME")
            && let Some(theme) = Theme::from_env_str(&value)
        {
            self.theme = theme;
        }
        if let Some(v) = env_u64("XDECK_TICK_MS") {
            self.tick_ms = v;
        }
        if let Some(v) = env_u64("XDECK_AUTO_ARCHIVE_CHECK_SECS") {
            self.auto_archive_check_secs = v;
        }
        if let Some(v) = env_u64("XDECK_REMINDER_CHECK_SECS") {
            self.reminder_check_secs = v;
        }
        if let Some(v) = env_u64("XDECK_SESSION_SAVE_SECS") {
            self.session_save_secs = v;
        }
        if let Ok(value) = std::env::var(ENV_HTTP_WORK_DIR)
            && !value.trim().is_empty()
        {
            self.http_work_dir = Some(value);
        }
        if let Ok(value) = std::env::var(ENV_HTTP_WORKSPACES) {
            self.http_workspaces = sanitize_http_workspaces(
                value
                    .split(WORKSPACES_SEPARATOR)
                    .map(str::to_string)
                    .collect(),
            );
        }
        if let Ok(value) = std::env::var(ENV_CODE_REPO)
            && !value.trim().is_empty()
        {
            self.code_repo = Some(value);
        }
        if let Ok(value) = std::env::var("XDECK_CHECK_UPDATES") {
            match value.trim().to_ascii_lowercase().as_str() {
                "0" | "false" | "no" | "off" => self.check_updates = false,
                "1" | "true" | "yes" | "on" => self.check_updates = true,
                _ => {}
            }
        }
        if let Some(v) = env_u64("XDECK_UPDATE_CHECK_INTERVAL_HOURS") {
            self.update_check_interval_hours = v;
        }
        if let Some(combo) = env_key(ENV_KEYMAP_TELESCOPE) {
            self.keymap.telescope = combo;
        }
        if let Some(combo) = env_key(ENV_KEYMAP_COMMAND) {
            self.keymap.command = combo;
        }
        if let Some(combo) = env_key(ENV_KEYMAP_HELP) {
            self.keymap.help = combo;
        }
        if let Some(combo) = env_key(ENV_KEYMAP_QUIT) {
            self.keymap.quit = combo;
        }
        if let Ok(value) = std::env::var(ENV_KEYMAP_TABS) {
            let combos: Vec<KeyCombo> = value.split(',').filter_map(KeyCombo::parse).collect();
            if !combos.is_empty() {
                self.keymap.tabs = combos;
            }
        }
        if let Ok(value) = std::env::var(ENV_GIT_BRANCH_PREFIXES) {
            let prefixes = sanitize_branch_prefixes(
                value
                    .split(BRANCH_PREFIX_SEPARATOR)
                    .map(str::to_string)
                    .collect(),
            );
            if !prefixes.is_empty() {
                self.git_branch_prefixes = prefixes;
            }
        }
        if let Some(model) = std::env::var(ENV_AI_MODEL)
            .ok()
            .and_then(|value| sanitize_ai_model(&value))
        {
            self.ai_model = Some(model);
        }
        if let Ok(value) = std::env::var(ENV_AI_COMMAND)
            && let Some(tokens) = parse_ai_command_env(&value)
        {
            self.ai_command = tokens;
        }
        if let Ok(value) = std::env::var(ENV_SSH_HOSTS) {
            self.ssh_hosts = sanitize_ssh_hosts(
                value
                    .split(SSH_HOSTS_SEPARATOR)
                    .map(str::to_string)
                    .collect(),
            );
        }
    }

    fn clamp(&mut self) {
        self.tick_ms = self.tick_ms.clamp(50, 60_000);
        self.auto_archive_check_secs = self.auto_archive_check_secs.clamp(1, 86_400);
        self.reminder_check_secs = self.reminder_check_secs.clamp(1, 3600);
        self.session_save_secs = self.session_save_secs.clamp(1, 3600);
        self.update_check_interval_hours = self.update_check_interval_hours.clamp(1, 8760);
        self.git_branch_prefixes =
            sanitize_branch_prefixes(std::mem::take(&mut self.git_branch_prefixes));
        self.ai_model = self.ai_model.take().and_then(|m| sanitize_ai_model(&m));
        self.ai_command = sanitize_ai_command(std::mem::take(&mut self.ai_command));
        self.http_workspaces = sanitize_http_workspaces(std::mem::take(&mut self.http_workspaces));
        self.ssh_hosts = sanitize_ssh_hosts(std::mem::take(&mut self.ssh_hosts));
    }
}

fn sanitize_ssh_hosts(values: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in values {
        let alias = raw.trim();
        if !crate::modules::ssh::client::is_valid_alias(alias) || out.iter().any(|a| a == alias) {
            continue;
        }
        out.push(alias.to_string());
        if out.len() >= crate::modules::ssh::constants::MAX_HOSTS {
            break;
        }
    }
    out
}

/// Keep favorite workspace paths trimmed, deduplicated and bounded.
fn sanitize_http_workspaces(values: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for raw in values {
        let path = raw.trim();
        if path.is_empty()
            || path.chars().count() > MAX_HTTP_WORKSPACE_PATH_CHARS
            || !seen.insert(path.to_string())
        {
            continue;
        }
        out.push(path.to_string());
        if out.len() >= MAX_HTTP_WORKSPACES {
            break;
        }
    }
    out
}

fn default_branch_prefixes() -> Vec<String> {
    DEFAULT_BRANCH_PREFIXES
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// Keep only safe lowercase prefixes (`[a-z0-9_-]`), deduplicate and fall
/// back to the built-in list when nothing valid remains.
fn sanitize_branch_prefixes(values: Vec<String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for raw in values {
        let prefix = raw.trim().to_ascii_lowercase();
        if prefix.is_empty()
            || prefix.chars().any(|c| {
                !c.is_ascii_lowercase()
                    && !c.is_ascii_digit()
                    && !BRANCH_PREFIX_EXTRA_CHARS.contains(&c)
            })
        {
            continue;
        }
        if !seen.contains(&prefix) {
            seen.push(prefix);
        }
    }
    if seen.is_empty() {
        default_branch_prefixes()
    } else {
        seen
    }
}

/// Keep model specs in `provider/model#variant` shape: trim, reject empty,
/// whitespace, control characters or flag-like leading characters.
fn sanitize_ai_model(raw: &str) -> Option<String> {
    let model = raw.trim();
    if model.is_empty() || model.chars().count() > AI_MODEL_MAX_CHARS {
        return None;
    }
    let first = model.chars().next()?;
    if !first.is_ascii_alphanumeric() {
        return None;
    }
    if !model
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || AI_MODEL_EXTRA_CHARS.contains(&c))
    {
        return None;
    }
    Some(model.to_string())
}

/// Validate a raw command template: trim tokens, reject empty/overlong tokens,
/// control characters, too many tokens, or a flag-like first token. Returns
/// `None` when the template is unusable so callers can fall back to the
/// built-in default.
fn valid_ai_command(values: Vec<String>) -> Option<Vec<String>> {
    let tokens: Vec<String> = values
        .into_iter()
        .map(|token| token.trim().to_string())
        .collect();
    if tokens.is_empty() || tokens.len() > AI_COMMAND_MAX_TOKENS {
        return None;
    }
    if tokens
        .first()
        .is_some_and(|first| first.starts_with(crate::modules::ai::constants::FLAG_PREFIX))
    {
        return None;
    }
    if tokens.iter().any(|token| {
        token.is_empty()
            || token.chars().count() > AI_COMMAND_TOKEN_MAX_CHARS
            || token.chars().any(char::is_control)
    }) {
        return None;
    }
    Some(tokens)
}

fn sanitize_ai_command(values: Vec<String>) -> Vec<String> {
    valid_ai_command(values).unwrap_or_else(crate::modules::ai::constants::default_ai_command)
}

/// Parse `XDECK_AI_COMMAND`: a JSON string array when it starts with `[`,
/// otherwise whitespace-separated tokens. Invalid input yields `None` so the
/// existing (file/default) setting is kept.
fn parse_ai_command_env(raw: &str) -> Option<Vec<String>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let tokens = if trimmed.starts_with(AI_COMMAND_ENV_JSON_PREFIX) {
        serde_json::from_str::<Vec<String>>(trimmed).ok()?
    } else {
        trimmed.split_whitespace().map(str::to_string).collect()
    };
    valid_ai_command(tokens)
}

fn env_u64(key: &str) -> Option<u64> {
    std::env::var(key).ok().and_then(|v| v.trim().parse().ok())
}

fn env_key(key: &str) -> Option<KeyCombo> {
    std::env::var(key).ok().and_then(|v| KeyCombo::parse(&v))
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("XDECK_CONFIG")
        .map(PathBuf::from)
        .or_else(|| crate::storage::state_dir().map(|dir| dir.join("config.json")))
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// Process-wide configuration snapshot, initialized on first access.
pub fn get() -> &'static Config {
    CONFIG.get_or_init(Config::load)
}

/// The explicitly configured HTTP working directory (config file or
/// `XDECK_HTTP_WORK_DIR`), expanded for `~`. `None` keeps startup
/// auto-discovery from the current directory.
pub fn configured_http_work_dir() -> Option<PathBuf> {
    get()
        .http_work_dir
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(crate::modules::http::workspace::expand_work_dir)
}

/// Scratch HTTP working directory used when nothing is configured and no
/// collection is discovered from the current directory.
pub fn http_work_dir() -> PathBuf {
    configured_http_work_dir()
        .unwrap_or_else(|| std::env::temp_dir().join(DEFAULT_HTTP_WORK_DIR_NAME))
}

#[cfg(test)]
mod tests {
    use super::{
        Config, GlobalAction, KeyCode, KeyCombo, KeyEvent, KeyModifiers, KeymapConfig, Theme,
    };

    #[test]
    fn test_defaults_and_json_override() {
        let default = Config::default();
        assert_eq!(default.theme, Theme::Dark);
        assert_eq!(default.tick_ms, 250);
        assert_eq!(default.auto_archive_check_secs, 60);
        assert_eq!(default.reminder_check_secs, 1);

        assert!(default.check_updates);
        assert_eq!(default.update_check_interval_hours, 24);
        assert_eq!(default.keymap.telescope.label(), "Ctrl+P");
        assert_eq!(
            default.keymap.tab_labels(),
            vec!["1", "2", "3", "4", "5", "6", "7"]
        );
        assert_eq!(default.ai_model, None);
        assert_eq!(
            default.ai_command,
            crate::modules::ai::constants::default_ai_command()
        );

        let cfg = Config::from_json(
            r#"{"theme":"light","tick_ms":100,"auto_archive_check_secs":30,"session_save_secs":10,"http_work_dir":"/tmp/my-http","check_updates":false,"update_check_interval_hours":6}"#,
        )
        .unwrap();
        assert_eq!(cfg.theme, Theme::Light);
        assert_eq!(cfg.tick_ms, 100);
        assert_eq!(cfg.auto_archive_check_secs, 30);
        assert_eq!(cfg.session_save_secs, 10);
        assert_eq!(cfg.reminder_check_secs, 1);
        assert_eq!(cfg.http_work_dir.as_deref(), Some("/tmp/my-http"));
        assert!(!cfg.check_updates);
        assert_eq!(cfg.update_check_interval_hours, 6);
    }

    #[test]
    fn test_forward_compatible_and_clamped() {
        let cfg = Config::from_json(r#"{"unknown_key":true,"tick_ms":0}"#).unwrap();
        assert_eq!(cfg.tick_ms, 50);
        assert_eq!(cfg.auto_archive_check_secs, 60);
    }

    #[test]
    fn test_branch_prefixes_sanitized() {
        let cfg = Config::from_json(
            r#"{"git_branch_prefixes":["Feat","fix","fix","bad prefix","","FEAT"]}"#,
        )
        .unwrap();
        assert_eq!(
            cfg.git_branch_prefixes,
            vec!["feat".to_string(), "fix".to_string()]
        );
        let fallback = Config::from_json(r#"{"git_branch_prefixes":["!!!"]}"#).unwrap();
        assert_eq!(
            fallback.git_branch_prefixes,
            Config::default().git_branch_prefixes
        );
        assert_eq!(
            Config::default()
                .git_branch_prefixes
                .first()
                .map(String::as_str),
            Some("feat")
        );
    }

    #[test]
    fn test_ai_model_sanitized() {
        let cfg = Config::from_json(r#"{"ai_model":"  magpie/grok/grok-4.7  "}"#).unwrap();
        assert_eq!(cfg.ai_model.as_deref(), Some("magpie/grok/grok-4.7"));
        let variant = Config::from_json(r#"{"ai_model":"magpie/grok/grok-4.7@500k"}"#).unwrap();
        assert_eq!(
            variant.ai_model.as_deref(),
            Some("magpie/grok/grok-4.7@500k")
        );
        let too_long = "a".repeat(super::AI_MODEL_MAX_CHARS + 1);
        for bad in ["", "   ", "bad model", "--model", "a;b", too_long.as_str()] {
            let json = format!(r#"{{"ai_model":"{bad}"}}"#);
            let cfg = Config::from_json(&json).unwrap();
            assert_eq!(cfg.ai_model, None, "should reject {bad:?}");
        }
    }

    #[test]
    fn test_ai_command_sanitized() {
        let default = crate::modules::ai::constants::default_ai_command();
        let cfg = Config::from_json(r#"{"ai_command":[" claude ","-p","{prompt}"]}"#).unwrap();
        assert_eq!(
            cfg.ai_command,
            vec![
                "claude".to_string(),
                "-p".to_string(),
                "{prompt}".to_string()
            ]
        );
        let too_long = "a".repeat(super::AI_COMMAND_TOKEN_MAX_CHARS + 1);
        let too_many: Vec<String> = (0..=super::AI_COMMAND_MAX_TOKENS)
            .map(|i| format!("arg{i}"))
            .collect();
        let too_many_json = serde_json::to_string(&too_many).unwrap();
        let bad_cases = [
            r#"{"ai_command":[]}"#.to_string(),
            r#"{"ai_command":["claude",""]}"#.to_string(),
            r#"{"ai_command":["--model","{model}"]}"#.to_string(),
            format!(r#"{{"ai_command":["claude","{too_long}"]}}"#),
            format!(r#"{{"ai_command":{too_many_json}}}"#),
            r#"{"ai_command":["claude","bad\nline"]}"#.to_string(),
        ];
        for json in bad_cases {
            let cfg = Config::from_json(&json).unwrap();
            assert_eq!(cfg.ai_command, default, "should fall back for {json}");
        }
    }

    #[test]
    fn test_ai_command_env_parsing() {
        let parse = super::parse_ai_command_env;
        assert_eq!(
            parse(r#"["claude","-p","{prompt}"]"#),
            Some(vec![
                "claude".to_string(),
                "-p".to_string(),
                "{prompt}".to_string()
            ])
        );
        assert_eq!(
            parse("opencode run {prompt}"),
            Some(vec![
                "opencode".to_string(),
                "run".to_string(),
                "{prompt}".to_string()
            ])
        );
        assert_eq!(parse("   "), None);
        assert_eq!(parse("[not json"), None);
        assert_eq!(parse("--model {model}"), None);
    }

    #[test]
    fn test_invalid_json_falls_back_to_defaults() {
        assert!(Config::from_json("{bad json").is_err());
        assert_eq!(Theme::from_env_str("LIGHT"), Some(Theme::Light));
        assert_eq!(Theme::from_env_str("solarized"), None);
    }

    #[test]
    fn test_keymap_parse_and_resolve() {
        assert_eq!(KeyCombo::parse("ctrl+p").unwrap().label(), "Ctrl+P");
        assert_eq!(KeyCombo::parse("Alt+F2").unwrap().label(), "Alt+F2");
        assert_eq!(KeyCombo::parse("F12").unwrap().code, KeyCode::F(12));
        assert_eq!(KeyCombo::parse(" ").unwrap().label(), "space");
        assert!(KeyCombo::parse("Ctrl+Bogus").is_none());
        assert!(KeyCombo::parse("F13").is_none());

        let cfg = Config::from_json(
            r#"{"keymap":{"telescope":"Ctrl+Space","command":";","help":"F1","quit":"Z","tabs":["F2","F3","F4","F5","F6"]}}"#,
        )
        .unwrap();
        let km = &cfg.keymap;
        assert_eq!(
            km.resolve(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::CONTROL)),
            Some(GlobalAction::Telescope)
        );
        assert_eq!(
            km.resolve(KeyEvent::new(KeyCode::Char(';'), KeyModifiers::NONE)),
            Some(GlobalAction::Command)
        );
        assert_eq!(
            km.resolve(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE)),
            Some(GlobalAction::Help)
        );
        assert_eq!(
            km.resolve(KeyEvent::new(KeyCode::Char('Z'), KeyModifiers::SHIFT)),
            Some(GlobalAction::Quit)
        );
        assert_eq!(
            km.resolve(KeyEvent::new(KeyCode::F(6), KeyModifiers::NONE)),
            Some(GlobalAction::SwitchTab(4))
        );
        assert_eq!(
            km.resolve(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL)),
            None
        );
    }

    #[test]
    fn test_code_repo_config() {
        assert_eq!(Config::default().code_repo, None);
        let cfg = Config::from_json(r#"{"code_repo":"~/java-lab"}"#).unwrap();
        assert_eq!(cfg.code_repo.as_deref(), Some("~/java-lab"));
    }

    #[test]
    fn test_http_workspaces_sanitized() {
        let cfg =
            Config::from_json(r#"{"http_workspaces":[" ~/api ","/tmp/api","/tmp/b","/tmp/b",""]}"#)
                .unwrap();
        assert_eq!(cfg.http_workspaces, vec!["~/api", "/tmp/api", "/tmp/b"]);
    }

    #[test]
    fn test_ssh_hosts_sanitized() {
        let cfg = Config::from_json(
            r#"{"ssh_hosts":[" dev ","alice@prod","dev","-oProxyCommand=id",""]}"#,
        )
        .unwrap();
        assert_eq!(cfg.ssh_hosts, vec!["dev", "alice@prod"]);
    }

    #[test]
    fn test_keymap_invalid_override_falls_back_per_field() {
        let cfg = Config::from_json(
            r#"{"keymap":{"telescope":"NotAKey","tabs":["F2","bad","F4","F5","F6","F7"]}}"#,
        )
        .unwrap();
        assert_eq!(cfg.keymap.telescope.label(), "Ctrl+P");
        assert_eq!(cfg.keymap.tab_labels(), vec!["F2", "F4", "F5", "F6", "F7"]);
        assert_eq!(KeymapConfig::default().quit.label(), "q");
    }
}
