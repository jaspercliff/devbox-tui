use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use crate::{
    click,
    click::Click,
    modules::{
        docker::client::ContainerItem,
        git::client::{GitBranchItem, GitStatusItem},
        http::client::{HttpHistoryEntry, HttpRequestSpec},
        ssh::SshHost,
        todo::TodoItem,
    },
    theme,
};

const CATEGORY_TAB: &str = "Tab";
const CATEGORY_HTTP: &str = "HTTP";
const CATEGORY_DOCKER: &str = "Docker";
const CATEGORY_GIT: &str = "Git";
const CATEGORY_UTILS: &str = "Utils";
const CATEGORY_TODO: &str = "Todo";
const CATEGORY_SSH: &str = "SSH";

const LABEL_BRANCH_PREFIX: &str = "branch: ";
const LABEL_FILE_PREFIX: &str = "file: ";
const LABEL_HISTORY_PREFIX: &str = "history: ";
const LABEL_HISTORY_STATUS_OPEN: &str = " [";
const LABEL_HISTORY_STATUS_CLOSE: &str = "]";
const LABEL_HISTORY_UNKNOWN: &str = "unknown";

const TAB_LABELS: [&str; 7] = [
    "1:todo", "2:docker", "3:http", "4:git", "5:github", "6:utils", "7:ssh",
];
const UTILS_TOOLS: [(&str, &str); 5] = [
    ("json", "JSON Formatter"),
    ("enc", "Base64 Encode/Decode"),
    ("diff", "Text Diff"),
    ("jwt", "JWT Decoder"),
    ("port", "KillPort"),
];

#[derive(Debug, Clone)]
pub enum TelescopeTarget {
    Tab(usize),
    HttpCollection(usize),
    HttpHistory(usize),
    DockerContainer(String),
    GitBranch(String),
    GitFile(String),
    UtilsTool(&'static str),
    TodoItem(u64),
    SshHost(String),
}

#[derive(Debug, Clone)]
pub struct TelescopeEntry {
    pub category: &'static str,
    pub label: String,
    pub target: TelescopeTarget,
}

/// Build the global picker entries from the current in-memory state of all modules.
pub fn collect_entries(
    http_collections: &[HttpRequestSpec],
    http_history: &[HttpHistoryEntry],
    docker_containers: &[ContainerItem],
    git_branches: &[GitBranchItem],
    git_files: &[GitStatusItem],
    todo_items: &[TodoItem],
    ssh_hosts: &[SshHost],
) -> Vec<TelescopeEntry> {
    let mut entries = Vec::new();

    for (idx, label) in TAB_LABELS.iter().enumerate() {
        entries.push(TelescopeEntry {
            category: CATEGORY_TAB,
            label: (*label).to_string(),
            target: TelescopeTarget::Tab(idx),
        });
    }
    for (cmd, label) in UTILS_TOOLS {
        entries.push(TelescopeEntry {
            category: CATEGORY_UTILS,
            label: label.to_string(),
            target: TelescopeTarget::UtilsTool(cmd),
        });
    }
    for (idx, req) in http_collections.iter().enumerate() {
        entries.push(TelescopeEntry {
            category: CATEGORY_HTTP,
            label: format!("{} {}", req.method.as_str(), req.name),
            target: TelescopeTarget::HttpCollection(idx),
        });
    }
    for (idx, entry) in http_history.iter().enumerate() {
        let status = match (&entry.status, &entry.error) {
            (Some(code), _) => code.to_string(),
            (None, Some(err)) => err.clone(),
            (None, None) => LABEL_HISTORY_UNKNOWN.to_string(),
        };
        entries.push(TelescopeEntry {
            category: CATEGORY_HTTP,
            label: format!(
                "{LABEL_HISTORY_PREFIX}{} {}{LABEL_HISTORY_STATUS_OPEN}{status}{LABEL_HISTORY_STATUS_CLOSE}",
                entry.spec.method.as_str(),
                entry.spec.url
            ),
            target: TelescopeTarget::HttpHistory(idx),
        });
    }
    for c in docker_containers {
        entries.push(TelescopeEntry {
            category: CATEGORY_DOCKER,
            label: format!("{} ({})", c.name, c.state),
            target: TelescopeTarget::DockerContainer(c.id.clone()),
        });
    }
    for b in git_branches {
        entries.push(TelescopeEntry {
            category: CATEGORY_GIT,
            label: format!("{LABEL_BRANCH_PREFIX}{}", b.name),
            target: TelescopeTarget::GitBranch(b.name.clone()),
        });
    }
    for f in git_files {
        entries.push(TelescopeEntry {
            category: CATEGORY_GIT,
            label: format!("{LABEL_FILE_PREFIX}{}", f.path),
            target: TelescopeTarget::GitFile(f.path.clone()),
        });
    }
    for item in todo_items.iter().filter(|i| !i.is_archived()) {
        entries.push(TelescopeEntry {
            category: CATEGORY_TODO,
            label: format!("{} {}", item.status.icon(), item.title),
            target: TelescopeTarget::TodoItem(item.id),
        });
    }

    for host in ssh_hosts {
        entries.push(TelescopeEntry {
            category: CATEGORY_SSH,
            label: format!("{} ({})", host.alias, host.display_target()),
            target: TelescopeTarget::SshHost(host.alias.clone()),
        });
    }

    entries
}

pub struct TelescopeState {
    pub active: bool,
    pub query: String,
    pub entries: Vec<TelescopeEntry>,
    pub list_state: ListState,
}

impl TelescopeState {
    pub fn new() -> Self {
        Self {
            active: false,
            query: String::new(),
            entries: Vec::new(),
            list_state: ListState::default(),
        }
    }

    pub fn open(&mut self, entries: Vec<TelescopeEntry>) {
        self.active = true;
        self.query.clear();
        self.entries = entries;
        self.list_state.select(if self.entries.is_empty() {
            None
        } else {
            Some(0)
        });
    }

    pub fn close(&mut self) {
        self.active = false;
        self.query.clear();
    }

    pub fn filtered(&self) -> Vec<&TelescopeEntry> {
        let tokens: Vec<String> = self
            .query
            .split_whitespace()
            .map(|t| t.to_lowercase())
            .collect();
        if tokens.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|e| {
                let hay = format!("{} {}", e.category, e.label).to_lowercase();
                tokens.iter().all(|t| hay.contains(t))
            })
            .collect()
    }

    pub fn move_selection(&mut self, delta: isize) {
        let len = self.filtered().len();
        if len == 0 {
            self.list_state.select(None);
            return;
        }
        let cur = self.list_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        self.list_state.select(Some(next));
    }

    pub fn selected_target(&self) -> Option<TelescopeTarget> {
        let idx = self.list_state.selected()?;
        self.filtered().get(idx).map(|e| e.target.clone())
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        let modal_area = theme::centered_rect(area, 72, 22);
        frame.render_widget(Clear, modal_area);
        click::add(modal_area, Click::ModalOverlay);

        let key_label = crate::config::get().keymap.telescope.label();
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::magenta()))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                format!(" 🔭 Telescope ({key_label}) "),
                Style::default()
                    .fg(theme::magenta())
                    .add_modifier(Modifier::BOLD),
            ));

        let inner = block.inner(modal_area);
        frame.render_widget(block, modal_area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Min(4),
                Constraint::Length(1),
            ])
            .split(inner);

        let prompt = Paragraph::new(Line::from(vec![
            Span::styled(
                " › ",
                Style::default()
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{}▏", self.query), Style::default().fg(theme::fg())),
        ]));
        frame.render_widget(prompt, chunks[0]);

        let filtered = self.filtered();
        let items: Vec<ListItem> = filtered
            .iter()
            .map(|e| {
                let cat_color = match e.category {
                    CATEGORY_TAB => theme::blue(),
                    CATEGORY_HTTP => theme::yellow(),
                    CATEGORY_DOCKER => theme::cyan(),
                    CATEGORY_GIT => theme::green(),
                    CATEGORY_UTILS => theme::magenta(),
                    CATEGORY_TODO => theme::orange(),
                    CATEGORY_SSH => theme::cyan(),
                    _ => theme::fg_muted(),
                };
                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!(" [{:<6}] ", e.category),
                        Style::default().fg(cat_color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(e.label.clone(), Style::default().fg(theme::fg())),
                ]))
            })
            .collect();

        let list = List::new(items)
            .style(Style::default().bg(theme::bg_float()))
            .highlight_style(theme::highlight_row_style());
        frame.render_stateful_widget(list, chunks[1], &mut self.list_state);

        let footer = Line::from(vec![
            Span::styled(" ↑/↓ / C-j/k", Style::default().fg(theme::cyan())),
            Span::styled(":Move  ", Style::default().fg(theme::fg_muted())),
            Span::styled("Enter", Style::default().fg(theme::green())),
            Span::styled(":Jump  ", Style::default().fg(theme::fg_muted())),
            Span::styled("Esc", Style::default().fg(theme::red())),
            Span::styled(":Close", Style::default().fg(theme::fg_muted())),
        ]);
        frame.render_widget(Paragraph::new(footer), chunks[2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::{
        docker::client::ContainerItem,
        git::client::{GitBranchItem, GitStatusItem},
        http::client::{HttpMethod, HttpRequestSpec},
        todo::{TodoItem, TodoStatus},
    };

    #[test]
    fn test_collect_entries_includes_new_sources() {
        let req = HttpRequestSpec {
            name: "Get user".to_string(),
            method: HttpMethod::Get,
            ..Default::default()
        };
        let mut history_entry = crate::modules::http::client::HttpHistoryEntry {
            timestamp: "2026-01-01 00:00".to_string(),
            status: Some(200),
            duration_ms: Some(10),
            error: None,
            workspace: None,
            collection: None,
            spec: req.clone(),
        };
        let entries = collect_entries(
            &[req],
            &[history_entry.clone()],
            &[ContainerItem {
                id: "cid".to_string(),
                short_id: "c".to_string(),
                name: "web".to_string(),
                image: "nginx".to_string(),
                state: "running".to_string(),
                status: "Up".to_string(),
                ports: String::new(),
                compose_project: None,
                compose_service: None,
                compose_working_dir: None,
                compose_config_files: None,
            }],
            &[GitBranchItem {
                name: "main".to_string(),
                is_current: true,
                kind: crate::modules::git::client::BranchKind::Local,
                upstream: String::new(),
                ahead: 0,
                behind: 0,
                gone: false,
            }],
            &[GitStatusItem {
                path: "src/main.rs".to_string(),
                index_status: ' ',
                worktree_status: 'M',
            }],
            &[TodoItem {
                id: 7,
                title: "Fix telescope".to_string(),
                status: TodoStatus::InProgress,
                tags: Vec::new(),
                created_at: String::new(),
                completed_at: None,
                archived_at: None,
                collection: None,
                remind_at: None,
                remind_fired: false,
                remind_repeat: None,
                priority: None,
                due_at: None,
                notes: None,
                subtasks: Vec::new(),
                branch: None,
                task_repeat: None,
                repeat_until: None,
                repeat_times: None,
                remind_anchor_day: None,
                due_anchor_day: None,
            }],
            &[],
        );

        assert!(entries.iter().any(|e| matches!(
            e.target,
            TelescopeTarget::GitFile(ref p) if p == "src/main.rs"
        )));
        assert!(
            entries
                .iter()
                .any(|e| matches!(e.target, TelescopeTarget::HttpHistory(0)))
        );
        assert!(
            entries
                .iter()
                .any(|e| matches!(e.target, TelescopeTarget::TodoItem(7)))
        );
        assert!(
            entries
                .iter()
                .find(|e| matches!(e.target, TelescopeTarget::HttpHistory(0)))
                .unwrap()
                .label
                .contains("200")
        );

        history_entry.status = None;
        history_entry.error = Some("timeout".to_string());
        let only_history = collect_entries(&[], &[history_entry], &[], &[], &[], &[], &[]);
        assert!(
            only_history
                .iter()
                .find(|e| matches!(e.target, TelescopeTarget::HttpHistory(0)))
                .unwrap()
                .label
                .contains("timeout")
        );
    }

    #[test]
    fn test_collect_ssh_host_entries() {
        let host = SshHost {
            alias: "dev".to_string(),
            hostname: "10.0.0.1".to_string(),
            user: Some("alice".to_string()),
            port: None,
            identity_file: None,
            proxy_jump: None,
            source: crate::modules::ssh::SshHostSource::SshConfig,
        };
        let entries = collect_entries(&[], &[], &[], &[], &[], &[], &[host]);
        assert!(entries.iter().any(|e| matches!(
            e.target,
            TelescopeTarget::SshHost(ref alias) if alias == "dev"
        )));
    }

    #[test]
    fn test_filter_and_selection() {
        let mut state = TelescopeState::new();
        state.open(vec![
            TelescopeEntry {
                category: CATEGORY_GIT,
                label: "file: src/main.rs".to_string(),
                target: TelescopeTarget::GitFile("src/main.rs".to_string()),
            },
            TelescopeEntry {
                category: CATEGORY_TODO,
                label: "◐ Fix telescope".to_string(),
                target: TelescopeTarget::TodoItem(1),
            },
        ]);
        state.query = "todo fix".to_string();
        assert_eq!(state.filtered().len(), 1);
        assert!(matches!(
            state.selected_target(),
            Some(TelescopeTarget::TodoItem(1))
        ));
    }
}
