use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Persisted UI session so restarting the app lands back on the same tab and
/// selection. Stored at `~/.devbox-tui/session.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub active_tab: usize,
    pub docker_container_id: Option<String>,
    pub docker_sub_tab: Option<String>,
    pub docker_group_compose: bool,
    pub docker_connection: Option<String>,
    /// Working directory of the HTTP collection the session belongs to, so
    /// stale editor state is not restored into a different workspace.
    pub http_workspace: Option<String>,
    pub http_collection: Option<String>,
    pub http_method: String,
    pub http_url: String,
    pub http_sidebar_focus: Option<String>,
    pub http_collapsed_folders: Vec<String>,
    pub todo_collection: Option<String>,
    pub todo_focus: Option<String>,
    pub todo_board_column: Option<String>,
    pub todo_list_selected: usize,
    pub todo_board_selected: usize,
    pub git_sub_tab: Option<String>,
    pub git_focus: Option<String>,
    /// Active Git repository/worktree path and registered repositories.
    pub git_repo_path: Option<String>,
    pub git_repos: Vec<String>,
    pub command_history: Vec<String>,
}

pub fn session_path() -> Option<PathBuf> {
    crate::storage::state_dir().map(|dir| dir.join("session.json"))
}

pub fn load() -> Session {
    let Some(path) = session_path() else {
        return Session::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Session::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(session: &Session) {
    let Some(path) = session_path() else {
        return;
    };
    if let Ok(text) = serde_json::to_string_pretty(session) {
        let _ = crate::storage::write_atomic(&path, text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::Session;

    #[test]
    fn test_session_roundtrip_and_defaults() {
        let session = Session {
            active_tab: 2,
            docker_container_id: Some("abc123".to_string()),
            docker_sub_tab: Some("images".to_string()),
            docker_group_compose: true,
            docker_connection: Some("default".to_string()),
            http_workspace: Some("/tmp/java-lab".to_string()),
            http_collection: Some("Get users".to_string()),
            http_method: "POST".to_string(),
            http_url: "https://example.com/api".to_string(),
            http_sidebar_focus: Some("history".to_string()),
            http_collapsed_folders: vec!["v1".to_string()],
            todo_collection: Some("Work".to_string()),
            todo_focus: Some("sidebar".to_string()),
            todo_board_column: Some("in_progress".to_string()),
            todo_list_selected: 3,
            todo_board_selected: 1,
            git_sub_tab: Some("log".to_string()),
            git_focus: Some("detail".to_string()),
            git_repo_path: Some("/tmp/repo".to_string()),
            git_repos: vec!["/tmp/repo".to_string()],
            command_history: vec![":q".to_string()],
        };
        let json = serde_json::to_string(&session).unwrap();
        let back: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(back.active_tab, 2);
        assert_eq!(back.docker_container_id.as_deref(), Some("abc123"));
        assert!(back.docker_group_compose);
        assert_eq!(back.docker_connection.as_deref(), Some("default"));
        assert_eq!(back.http_url, "https://example.com/api");
        assert_eq!(back.http_sidebar_focus.as_deref(), Some("history"));
        assert_eq!(back.http_collapsed_folders, vec!["v1"]);
        assert_eq!(back.todo_collection.as_deref(), Some("Work"));
        assert_eq!(back.todo_board_column.as_deref(), Some("in_progress"));
        assert_eq!(back.git_sub_tab.as_deref(), Some("log"));
        assert_eq!(back.command_history, vec![":q"]);

        // Missing fields fall back to defaults (forward/backward compatible).
        let partial: Session = serde_json::from_str("{\"active_tab\":4}").unwrap();
        assert_eq!(partial.active_tab, 4);
        assert!(partial.docker_container_id.is_none());
        assert!(!partial.docker_group_compose);
        assert!(partial.todo_collection.is_none());
        assert!(partial.http_collapsed_folders.is_empty());
    }
}
