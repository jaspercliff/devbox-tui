//! Favorite / recently used HTTP workspaces and their interactive picker.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::modules::http::{
    fuzzy::rank_with_keys,
    oc_yaml::{OC_FILE_NAME, oc_info_name},
    workspace::{HttpWorkspace, expand_work_dir},
};

const RECENT_FILE_NAME: &str = "http_recent_workspaces.json";
const MAX_RECENT_WORKSPACES: usize = 20;
const MAX_FILTER_QUERY_CHARS: usize = 64;
/// Within this window, frequently used workspaces outrank one-off recent ones;
/// beyond it, pure recency wins so stale favorites do not stay pinned forever.
const RECENCY_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;
const UNKNOWN_WORKSPACE_NAME: &str = "workspace";

const SOURCE_NONE: &str = "";
const SOURCE_CONFIG: &str = "[config]";
const SOURCE_LAST: &str = "[last]";
const SOURCE_CURRENT: &str = "[current]";
const SOURCE_CONFIG_LAST: &str = "[config, last]";
const SOURCE_CONFIG_CURRENT: &str = "[config, current]";
const SOURCE_LAST_CURRENT: &str = "[last, current]";
const SOURCE_CONFIG_LAST_CURRENT: &str = "[config, last, current]";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentWorkspace {
    pub path: String,
    pub uses: u32,
    pub last_used: u64,
}

#[derive(Debug, Clone)]
pub struct WorkspaceEntry {
    pub path: PathBuf,
    pub name: String,
    pub uses: u32,
    pub configured: bool,
    /// Workspace restored from `session.json` (top of the list on startup).
    pub last_session: bool,
    /// Currently open workspace.
    pub is_current: bool,
}

impl WorkspaceEntry {
    pub fn source_label(&self) -> &'static str {
        match (self.configured, self.last_session, self.is_current) {
            (true, true, true) => SOURCE_CONFIG_LAST_CURRENT,
            (true, true, false) => SOURCE_CONFIG_LAST,
            (true, false, true) => SOURCE_CONFIG_CURRENT,
            (true, false, false) => SOURCE_CONFIG,
            (false, true, true) => SOURCE_LAST_CURRENT,
            (false, true, false) => SOURCE_LAST,
            (false, false, true) => SOURCE_CURRENT,
            (false, false, false) => SOURCE_NONE,
        }
    }

    fn search_key(&self) -> String {
        format!(
            "{} {} {}",
            self.name,
            HttpWorkspace::display_dir(&None, &self.path),
            self.path.display()
        )
        .to_lowercase()
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Compare two recent workspaces: recent usage wins by default, with usage
/// count acting as a weighted boost for workspaces used within the same window.
fn compare_recent(a: &RecentWorkspace, b: &RecentWorkspace) -> std::cmp::Ordering {
    if a.last_used.abs_diff(b.last_used) <= RECENCY_WINDOW_SECS {
        b.uses
            .cmp(&a.uses)
            .then_with(|| b.last_used.cmp(&a.last_used))
    } else {
        b.last_used.cmp(&a.last_used)
    }
}

pub fn load_recent() -> Vec<RecentWorkspace> {
    let Some(dir) = crate::storage::state_dir() else {
        return Vec::new();
    };
    load_recent_from(&dir)
}

fn load_recent_from(dir: &Path) -> Vec<RecentWorkspace> {
    let path = dir.join(RECENT_FILE_NAME);
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<RecentWorkspace>>(&content)
        .unwrap_or_default()
        .into_iter()
        .filter(|item| !item.path.trim().is_empty())
        .collect()
}

fn save_recent_to(dir: &Path, items: &[RecentWorkspace]) {
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = crate::storage::write_atomic(&dir.join(RECENT_FILE_NAME), json.as_bytes());
    }
}

/// Remember a workspace that was actually opened (collection root or an
/// aggregated parent directory), bumping its usage count.
pub fn record_workspace(root: &Path) {
    let Some(dir) = crate::storage::state_dir() else {
        return;
    };
    record_workspace_in(&dir, root, now_unix_secs());
}

fn record_workspace_in(dir: &Path, root: &Path, now: u64) {
    let key = crate::storage::canonical_root(root)
        .to_string_lossy()
        .to_string();
    let mut items: Vec<RecentWorkspace> = load_recent_from(dir)
        .into_iter()
        .filter(|item| crate::storage::canonical_root(Path::new(&item.path)).is_dir())
        .collect();
    if let Some(existing) = items.iter_mut().find(|item| item.path == key) {
        existing.uses = existing.uses.saturating_add(1);
        existing.last_used = now;
    } else {
        items.push(RecentWorkspace {
            path: key,
            uses: 1,
            last_used: now,
        });
    }
    items.sort_by(compare_recent);
    items.truncate(MAX_RECENT_WORKSPACES);
    save_recent_to(dir, &items);
}

fn workspace_name(root: &Path) -> String {
    let marker = root.join(OC_FILE_NAME);
    if let Ok(content) = fs::read_to_string(marker)
        && let Some(name) = oc_info_name(&content)
        && !name.trim().is_empty()
    {
        return name;
    }
    root.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(UNKNOWN_WORKSPACE_NAME)
        .to_string()
}

fn resolve_entry_path(raw: &str) -> PathBuf {
    let expanded = expand_work_dir(raw);
    crate::storage::canonical_root(&HttpWorkspace::resolve(&expanded).unwrap_or(expanded))
}

/// Merge configured favorite workspaces (in config order) with recently opened
/// ones (MRU with usage weighting), deduplicating and dropping missing paths.
/// When `session_workspace` exists it is promoted to the top and marked `[last]`.
pub fn collect_entries(
    session_workspace: Option<&str>,
    current_root: &Path,
) -> Vec<WorkspaceEntry> {
    let configured: Vec<String> = crate::config::get().http_workspaces.clone();
    collect_entries_with_context(&configured, &load_recent(), session_workspace, current_root)
}

fn collect_entries_with_context(
    configured: &[String],
    recent: &[RecentWorkspace],
    session_workspace: Option<&str>,
    current_root: &Path,
) -> Vec<WorkspaceEntry> {
    let current_path = resolve_entry_path(&current_root.to_string_lossy());
    let session_path = session_workspace
        .map(resolve_entry_path)
        .filter(|p| p.is_dir());

    let mut entries: Vec<WorkspaceEntry> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    for raw in configured {
        let path = resolve_entry_path(raw);
        if !path.is_dir() || seen.contains(&path) {
            continue;
        }
        seen.push(path.clone());
        let uses = recent
            .iter()
            .find(|item| crate::storage::canonical_root(Path::new(&item.path)) == path)
            .map(|item| item.uses)
            .unwrap_or_default();
        let is_current = path == current_path;
        entries.push(WorkspaceEntry {
            name: workspace_name(&path),
            path,
            uses,
            configured: true,
            last_session: false,
            is_current,
        });
    }

    let mut recent_sorted: Vec<&RecentWorkspace> = recent.iter().collect();
    recent_sorted.sort_by(|a, b| compare_recent(a, b));
    for item in recent_sorted {
        let path = resolve_entry_path(&item.path);
        if !path.is_dir() || seen.contains(&path) {
            continue;
        }
        seen.push(path.clone());
        let is_current = path == current_path;
        entries.push(WorkspaceEntry {
            name: workspace_name(&path),
            path,
            uses: item.uses,
            configured: false,
            last_session: false,
            is_current,
        });
    }

    if let Some(session_path) = session_path {
        if let Some(idx) = entries.iter().position(|entry| entry.path == session_path) {
            entries[idx].last_session = true;
            let entry = entries.remove(idx);
            entries.insert(0, entry);
        } else {
            let is_current = session_path == current_path;
            entries.insert(
                0,
                WorkspaceEntry {
                    name: workspace_name(&session_path),
                    path: session_path,
                    uses: 0,
                    configured: false,
                    last_session: true,
                    is_current,
                },
            );
        }
    }

    entries
}

#[derive(Debug, Clone, Default)]
pub struct WorkspacePickerState {
    pub active: bool,
    pub entries: Vec<WorkspaceEntry>,
    /// Indices into `entries` that match `query`, best fuzzy match first.
    pub filtered: Vec<usize>,
    /// Index into `filtered`.
    pub selected: usize,
    pub query: String,
    keys: Vec<String>,
}

impl WorkspacePickerState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Open the picker for an explicit user request (shows an empty-state hint
    /// when there are no favorites yet).
    pub fn open(&mut self, session_workspace: Option<&str>, current_root: &Path) -> usize {
        self.entries = collect_entries(session_workspace, current_root);
        self.keys = self
            .entries
            .iter()
            .map(WorkspaceEntry::search_key)
            .collect();
        self.query.clear();
        self.selected = 0;
        self.recompute();
        self.active = true;
        self.filtered.len()
    }

    /// Open on startup only when at least one favorite / recent workspace exists.
    pub fn open_if_non_empty(
        &mut self,
        session_workspace: Option<&str>,
        current_root: &Path,
    ) -> usize {
        let count = self.open(session_workspace, current_root);
        if count == 0 {
            self.close();
        }
        count
    }

    pub fn close(&mut self) {
        self.active = false;
        self.query.clear();
        self.filtered.clear();
        self.selected = 0;
    }

    pub fn recompute(&mut self) {
        if self.keys.len() != self.entries.len() {
            self.keys = self
                .entries
                .iter()
                .map(WorkspaceEntry::search_key)
                .collect();
        }
        self.filtered = rank_with_keys(&self.keys, &self.query);
        if self.filtered.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.filtered.len() - 1);
        }
    }

    pub fn move_selection(&mut self, delta: i32) {
        if self.filtered.is_empty() {
            return;
        }
        let len = self.filtered.len() as i32;
        self.selected = (self.selected as i32 + delta).rem_euclid(len) as usize;
    }

    pub fn select_filtered_row(&mut self, row: usize) {
        if row < self.filtered.len() {
            self.selected = row;
        }
    }

    pub fn push_query_char(&mut self, c: char) {
        if self.query.chars().count() < MAX_FILTER_QUERY_CHARS {
            self.query.push(c);
        }
    }

    pub fn pop_query_char(&mut self) {
        self.query.pop();
    }

    pub fn selected_entry(&self) -> Option<&WorkspaceEntry> {
        self.filtered
            .get(self.selected)
            .and_then(|idx| self.entries.get(*idx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_collection(dir: &Path, name: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(OC_FILE_NAME), format!("info:\n  name: {name}\n")).unwrap();
    }

    #[test]
    fn test_record_and_collect_entries() {
        let base = std::env::temp_dir().join(format!("xdeck-ws-picker-{}", now_unix_secs()));
        let _ = fs::remove_dir_all(&base);
        let dir_a = base.join("a");
        let dir_b = base.join("b");
        make_collection(&dir_a, "Alpha");
        make_collection(&dir_b, "Beta");

        record_workspace_in(&base, &dir_a, 100);
        record_workspace_in(&base, &dir_b, 200);
        record_workspace_in(&base, &dir_a, 300);

        let recent = load_recent_from(&base);
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].uses, 2);
        assert_eq!(recent[0].last_used, 300);

        // MRU + usage weighting: old high-frequency workspace does not outrank
        // a workspace used recently outside the recency window.
        let mut stale = recent.clone();
        stale[0].last_used = 100;
        stale[1].last_used = 300 + RECENCY_WINDOW_SECS + 1;
        // `Greater` means `a` sorts after `b` (descending order).
        assert_eq!(
            compare_recent(&stale[0], &stale[1]),
            std::cmp::Ordering::Greater
        );

        let entries = collect_entries_with_context(
            &[dir_b.to_string_lossy().to_string()],
            &recent,
            None,
            &dir_a,
        );
        assert_eq!(entries.len(), 2);
        assert!(entries[0].configured);
        assert_eq!(entries[0].name, "Beta");
        assert_eq!(entries[1].name, "Alpha");
        assert_eq!(entries[1].uses, 2);
        assert!(entries[1].is_current);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_session_workspace_promoted_to_top() {
        let base = std::env::temp_dir().join(format!("xdeck-ws-session-{}", now_unix_secs()));
        let _ = fs::remove_dir_all(&base);
        let alpha = base.join("alpha");
        let beta = base.join("beta");
        make_collection(&alpha, "Alpha");
        make_collection(&beta, "Beta");

        let recent = vec![RecentWorkspace {
            path: alpha.to_string_lossy().to_string(),
            uses: 10,
            last_used: 1000,
        }];
        let entries = collect_entries_with_context(
            &[alpha.to_string_lossy().to_string()],
            &recent,
            Some(beta.to_string_lossy().as_ref()),
            &alpha,
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Beta");
        assert!(entries[0].last_session);
        assert_eq!(entries[0].source_label(), "[last]");
        assert_eq!(entries[1].name, "Alpha");
        assert!(entries[1].configured);
        assert!(entries[1].is_current);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_picker_fuzzy_filter_and_navigation() {
        let base = std::env::temp_dir().join(format!("xdeck-ws-picker-filter-{}", now_unix_secs()));
        let _ = fs::remove_dir_all(&base);
        make_collection(&base.join("alpha"), "Alpha");
        make_collection(&base.join("beta"), "Beta");

        let mut picker = WorkspacePickerState {
            entries: collect_entries_with_context(
                &[
                    base.join("alpha").to_string_lossy().to_string(),
                    base.join("beta").to_string_lossy().to_string(),
                ],
                &[],
                None,
                &base,
            ),
            ..Default::default()
        };
        picker.recompute();
        assert_eq!(picker.filtered.len(), 2);
        picker.move_selection(1);
        assert_eq!(picker.selected, 1);
        picker.move_selection(1);
        assert_eq!(picker.selected, 0);

        picker.push_query_char('b');
        picker.push_query_char('e');
        picker.recompute();
        assert!(!picker.filtered.is_empty());
        assert_eq!(picker.selected_entry().unwrap().name, "Beta");

        picker.pop_query_char();
        picker.pop_query_char();
        picker.recompute();
        assert_eq!(picker.filtered.len(), 2);

        // Fuzzy subsequence matching ranks Beta above Alpha even though both
        // full paths contain `b` then `t` as an ordered subsequence. Use
        // deterministic keys so temp-path characters cannot affect the score.
        picker.keys = vec!["alpha".to_string(), "beta".to_string()];
        picker.query = "bt".to_string();
        picker.recompute();
        assert!(!picker.filtered.is_empty());
        assert_eq!(picker.selected_entry().unwrap().name, "Beta");

        picker.query = "zzzzzz".to_string();
        picker.recompute();
        assert!(picker.filtered.is_empty());

        picker.close();
        assert!(!picker.active);

        let _ = fs::remove_dir_all(&base);
    }
}
