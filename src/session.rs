use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};

/// Persisted UI session so restarting the app lands back on the same tab and
/// selection. Stored at `~/.xdeck/session.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub active_tab: usize,
    pub docker_container_id: Option<String>,
    pub docker_sub_tab: Option<String>,
    pub docker_group_compose: bool,
    pub docker_connection: Option<String>,
    /// Collapsed compose-project directories in the container tree.
    pub docker_collapsed_projects: Vec<String>,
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
    pub todo_filter: Option<String>,
    pub todo_tag_filter: Option<String>,
    pub git_sub_tab: Option<String>,
    pub git_focus: Option<String>,
    pub git_extra_sub_tab: Option<String>,
    /// Whether the merged Git Log view displays the graph layout.
    pub git_log_graph: bool,
    /// Selected row per Git sub-tab, ordered by `GitSubTab::index`.
    pub git_selections: Vec<usize>,
    pub git_detail_scroll: u16,
    pub git_detail_horizontal_scroll: u16,
    pub git_detail_page: usize,
    /// Files list directory grouping and collapsed directories.
    pub git_group_dirs: bool,
    pub git_collapsed_dirs: Vec<String>,
    /// Active Git repository/worktree path and registered repositories.
    pub git_repo_path: Option<String>,
    pub git_repos: Vec<String>,
    pub github_sub_tab: Option<String>,
    pub github_pull_filter: Option<String>,
    pub github_issue_filter: Option<String>,
    pub ssh_selected_host: Option<String>,
    pub ssh_recent_hosts: Vec<String>,
    pub ssh_collections: Vec<crate::modules::ssh::SshCollection>,
    pub ssh_host_notes: HashMap<String, String>,
    pub ssh_active_collection: Option<String>,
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
    use std::collections::HashMap;

    use super::Session;

    #[test]
    fn test_session_roundtrip_and_defaults() {
        let session = Session {
            active_tab: 2,
            docker_container_id: Some("abc123".to_string()),
            docker_sub_tab: Some("images".to_string()),
            docker_group_compose: true,
            docker_connection: Some("default".to_string()),
            docker_collapsed_projects: vec!["blog".to_string()],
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
            todo_filter: Some("bug".to_string()),
            todo_tag_filter: Some("work".to_string()),
            git_sub_tab: Some("log".to_string()),
            git_focus: Some("detail".to_string()),
            git_extra_sub_tab: Some("stashes".to_string()),
            git_log_graph: true,
            git_selections: vec![2, 0, 1, 0, 3],
            git_detail_scroll: 5,
            git_detail_horizontal_scroll: 8,
            git_detail_page: 1,
            git_group_dirs: true,
            git_collapsed_dirs: vec!["src/".to_string()],
            git_repo_path: Some("/tmp/repo".to_string()),
            git_repos: vec!["/tmp/repo".to_string()],
            github_sub_tab: Some("issues".to_string()),
            github_pull_filter: Some("review".to_string()),
            github_issue_filter: Some("created".to_string()),
            ssh_selected_host: Some("dev".to_string()),
            ssh_recent_hosts: vec!["dev".to_string(), "prod".to_string()],
            ssh_collections: vec![crate::modules::ssh::SshCollection {
                name: "Prod".to_string(),
                hosts: vec!["prod".to_string()],
                parent: None,
            }],
            ssh_host_notes: HashMap::from([("prod".to_string(), "Primary database".to_string())]),
            ssh_active_collection: Some("Prod".to_string()),
            command_history: vec![":q".to_string()],
        };
        let json = serde_json::to_string(&session).unwrap();
        let back: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(back.active_tab, 2);
        assert_eq!(back.docker_container_id.as_deref(), Some("abc123"));
        assert!(back.docker_group_compose);
        assert_eq!(back.docker_connection.as_deref(), Some("default"));
        assert_eq!(back.docker_collapsed_projects, vec!["blog"]);
        assert_eq!(back.http_url, "https://example.com/api");
        assert_eq!(back.http_sidebar_focus.as_deref(), Some("history"));
        assert_eq!(back.http_collapsed_folders, vec!["v1"]);
        assert_eq!(back.todo_collection.as_deref(), Some("Work"));
        assert_eq!(back.todo_board_column.as_deref(), Some("in_progress"));
        assert_eq!(back.todo_filter.as_deref(), Some("bug"));
        assert_eq!(back.todo_tag_filter.as_deref(), Some("work"));
        assert_eq!(back.git_sub_tab.as_deref(), Some("log"));
        assert_eq!(back.git_extra_sub_tab.as_deref(), Some("stashes"));
        assert!(back.git_log_graph);
        assert_eq!(back.git_selections, vec![2, 0, 1, 0, 3]);
        assert_eq!(back.git_detail_scroll, 5);
        assert_eq!(back.git_detail_horizontal_scroll, 8);
        assert_eq!(back.git_detail_page, 1);
        assert!(back.git_group_dirs);
        assert_eq!(back.git_collapsed_dirs, vec!["src/"]);
        assert_eq!(back.github_sub_tab.as_deref(), Some("issues"));
        assert_eq!(back.github_pull_filter.as_deref(), Some("review"));
        assert_eq!(back.github_issue_filter.as_deref(), Some("created"));
        assert_eq!(back.ssh_selected_host.as_deref(), Some("dev"));
        assert_eq!(back.ssh_recent_hosts, vec!["dev", "prod"]);
        assert_eq!(back.ssh_collections.len(), 1);
        assert_eq!(back.ssh_collections[0].name, "Prod");
        assert_eq!(back.ssh_collections[0].parent, None);
        assert_eq!(
            back.ssh_host_notes.get("prod").map(String::as_str),
            Some("Primary database")
        );
        assert_eq!(back.ssh_active_collection.as_deref(), Some("Prod"));
        assert_eq!(back.command_history, vec![":q"]);

        // Missing fields fall back to defaults (forward/backward compatible).
        let partial: Session = serde_json::from_str("{\"active_tab\":4}").unwrap();
        assert_eq!(partial.active_tab, 4);
        assert!(partial.docker_container_id.is_none());
        assert!(!partial.docker_group_compose);
        assert!(partial.todo_collection.is_none());
        assert!(partial.todo_filter.is_none());
        assert!(partial.http_collapsed_folders.is_empty());
    }
}
