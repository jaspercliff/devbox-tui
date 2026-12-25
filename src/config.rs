use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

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

const ENV_HTTP_WORK_DIR: &str = "DEVBOX_TUI_HTTP_WORK_DIR";
const DEFAULT_HTTP_WORK_DIR_NAME: &str = "x-http";

/// User configuration loaded from `~/.devbox-tui/config.json` (or
/// `DEVBOX_TUI_CONFIG`). Every field has a default and can be overridden by
/// `DEVBOX_TUI_*` environment variables.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: Theme,
    /// Main event loop tick in milliseconds.
    pub tick_ms: u64,
    /// Completed todos older than this many days are archived automatically.
    pub auto_archive_days: i64,
    /// How often (seconds) to check for todos eligible for auto-archive.
    pub auto_archive_check_secs: u64,
    /// How often (seconds) to check for due todo reminders.
    pub reminder_check_secs: u64,
    /// How often (seconds) to persist the UI session.
    pub session_save_secs: u64,
    /// Working directory for HTTP OpenCollection requests when no collection
    /// repository is detected from the current directory. Defaults to a
    /// subdirectory of the system temp directory.
    pub http_work_dir: Option<String>,
    /// Check GitHub Releases for a newer version in the background on startup.
    pub check_updates: bool,
    /// Minimum interval (hours) between background update checks. The last
    /// result is cached in `~/.devbox-tui/update_check.json`.
    pub update_check_interval_hours: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            tick_ms: 250,
            auto_archive_days: 7,
            auto_archive_check_secs: 60,
            reminder_check_secs: 1,
            session_save_secs: 5,
            http_work_dir: None,
            check_updates: true,
            update_check_interval_hours: 24,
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
        if let Ok(value) = std::env::var("DEVBOX_TUI_THEME")
            && let Some(theme) = Theme::from_env_str(&value)
        {
            self.theme = theme;
        }
        if let Some(v) = env_u64("DEVBOX_TUI_TICK_MS") {
            self.tick_ms = v;
        }
        if let Some(v) = env_i64("DEVBOX_TUI_AUTO_ARCHIVE_DAYS") {
            self.auto_archive_days = v;
        }
        if let Some(v) = env_u64("DEVBOX_TUI_AUTO_ARCHIVE_CHECK_SECS") {
            self.auto_archive_check_secs = v;
        }
        if let Some(v) = env_u64("DEVBOX_TUI_REMINDER_CHECK_SECS") {
            self.reminder_check_secs = v;
        }
        if let Some(v) = env_u64("DEVBOX_TUI_SESSION_SAVE_SECS") {
            self.session_save_secs = v;
        }
        if let Ok(value) = std::env::var(ENV_HTTP_WORK_DIR)
            && !value.trim().is_empty()
        {
            self.http_work_dir = Some(value);
        }
        if let Ok(value) = std::env::var("DEVBOX_TUI_CHECK_UPDATES") {
            match value.trim().to_ascii_lowercase().as_str() {
                "0" | "false" | "no" | "off" => self.check_updates = false,
                "1" | "true" | "yes" | "on" => self.check_updates = true,
                _ => {}
            }
        }
        if let Some(v) = env_u64("DEVBOX_TUI_UPDATE_CHECK_INTERVAL_HOURS") {
            self.update_check_interval_hours = v;
        }
    }

    fn clamp(&mut self) {
        self.tick_ms = self.tick_ms.clamp(50, 60_000);
        self.auto_archive_days = self.auto_archive_days.clamp(0, 3650);
        self.auto_archive_check_secs = self.auto_archive_check_secs.clamp(1, 86_400);
        self.reminder_check_secs = self.reminder_check_secs.clamp(1, 3600);
        self.session_save_secs = self.session_save_secs.clamp(1, 3600);
        self.update_check_interval_hours = self.update_check_interval_hours.clamp(1, 8760);
    }
}

fn env_u64(key: &str) -> Option<u64> {
    std::env::var(key).ok().and_then(|v| v.trim().parse().ok())
}

fn env_i64(key: &str) -> Option<i64> {
    std::env::var(key).ok().and_then(|v| v.trim().parse().ok())
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("DEVBOX_TUI_CONFIG")
        .map(PathBuf::from)
        .or_else(|| crate::storage::state_dir().map(|dir| dir.join("config.json")))
}

static CONFIG: OnceLock<Config> = OnceLock::new();

/// Process-wide configuration snapshot, initialized on first access.
pub fn get() -> &'static Config {
    CONFIG.get_or_init(Config::load)
}

/// Resolve the HTTP working directory: configured path if present, otherwise
/// `<tmp>/x-http`. Used when the current directory is outside any collection.
pub fn http_work_dir() -> PathBuf {
    match get().http_work_dir.as_deref().map(str::trim) {
        Some(path) if !path.is_empty() => crate::modules::http::workspace::expand_work_dir(path),
        _ => std::env::temp_dir().join(DEFAULT_HTTP_WORK_DIR_NAME),
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Theme};

    #[test]
    fn test_defaults_and_json_override() {
        let default = Config::default();
        assert_eq!(default.theme, Theme::Dark);
        assert_eq!(default.tick_ms, 250);
        assert_eq!(default.auto_archive_days, 7);
        assert_eq!(default.reminder_check_secs, 1);

        assert!(default.check_updates);
        assert_eq!(default.update_check_interval_hours, 24);

        let cfg = Config::from_json(
            r#"{"theme":"light","tick_ms":100,"auto_archive_days":14,"session_save_secs":10,"http_work_dir":"/tmp/my-http","check_updates":false,"update_check_interval_hours":6}"#,
        )
        .unwrap();
        assert_eq!(cfg.theme, Theme::Light);
        assert_eq!(cfg.tick_ms, 100);
        assert_eq!(cfg.auto_archive_days, 14);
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
        assert_eq!(cfg.auto_archive_days, 7);
    }

    #[test]
    fn test_invalid_json_falls_back_to_defaults() {
        assert!(Config::from_json("{bad json").is_err());
        assert_eq!(Theme::from_env_str("LIGHT"), Some(Theme::Light));
        assert_eq!(Theme::from_env_str("solarized"), None);
    }
}
