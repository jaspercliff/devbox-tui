use std::collections::HashSet;

use super::*;

pub(super) const MAX_LOG_LINES: usize = 2000;
pub(super) const MAX_COMPOSE_LOG_LINES: usize = 2000;
/// Tick interval for automatic container-state polling (tick_ms defaults to 250ms).
pub(super) const AUTO_REFRESH_TICKS: u32 = 12;
pub(super) const TREE_GROUP_EXPANDED: &str = "▾";
pub(super) const TREE_GROUP_COLLAPSED: &str = "▸";
pub(super) const TREE_CHILD_PREFIX: &str = "  └ ";
pub(super) const TREE_ROOT_PREFIX: &str = "";
pub(super) const TREE_GROUP_TITLE: &str = "by compose tree";
pub(super) const TREE_STATE_FULL: &str = "●";
pub(super) const TREE_STATE_PARTIAL: &str = "◐";
pub(super) const TREE_STATE_NONE: &str = "○";
pub(super) const TREE_STATE_RESTARTING: &str = "↻";
pub(super) const CONTAINER_STATE_PAUSED: &str = "paused";
pub(super) const CONTAINER_STATE_RESTARTING: &str = "restarting";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockerSubTab {
    Containers,
    Images,
    Networks,
    Volumes,
    Compose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Logs,
    Inspect,
    Stats,
}

/// One visible row when the container list is rendered as a compose-project tree.
/// `Container(index)` points into `DockerModule::filtered_containers()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerTreeRow {
    Group {
        name: String,
        running: usize,
        total: usize,
        collapsed: bool,
    },
    Container(usize),
}

impl ContainerTreeRow {
    pub fn group_name(&self) -> Option<&str> {
        match self {
            Self::Group { name, .. } => Some(name),
            Self::Container(_) => None,
        }
    }
}

/// Stable identity of a selected row, used to restore selection after refresh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ContainerSelectionKey {
    Group(String),
    Container(String),
}

#[derive(Debug, Clone)]
pub struct FileBrowserState {
    pub container_id: String,
    pub container_name: String,
    pub current_dir: String,
    pub entries: Vec<ContainerFileEntry>,
    pub selected: usize,
    pub marked: HashSet<String>,
    pub status: Option<String>,
    pub loading: bool,
    pub dest_dir: PathBuf,
    pub request_id: u64,
}

impl FileBrowserState {
    pub fn selected_entry(&self) -> Option<&ContainerFileEntry> {
        self.entries.get(self.selected)
    }

    pub fn copy_targets(&self) -> Vec<String> {
        if !self.marked.is_empty() {
            let mut targets: Vec<String> = self.marked.iter().cloned().collect();
            targets.sort();
            // Drop descendants of already-marked directories.
            targets
                .into_iter()
                .filter(|path| {
                    !self.marked.iter().any(|other| {
                        other != path
                            && (other == CONTAINER_ROOT
                                || path.starts_with(&format!(
                                    "{}/",
                                    other.trim_end_matches(CONTAINER_ROOT)
                                )))
                    })
                })
                .collect()
        } else {
            self.selected_entry()
                .map(|e| vec![e.path.clone()])
                .unwrap_or_default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DockerModal {
    None,
    Pull {
        buffer: String,
    },
    Exec {
        buffer: String,
    },
    ExecOutput {
        container: String,
        command: String,
        output: String,
        scroll: u16,
        is_error: bool,
        running: bool,
    },
    /// Interactive file browser inside the selected container.
    FileBrowser,
    /// Path jump prompt while the file browser is open.
    FileBrowserPath {
        buffer: String,
    },
    /// Save current container or Compose project logs to a file.
    SaveLogs {
        buffer: String,
    },
    /// Output of a compose project operation (up / down / restart).
    ComposeOutput {
        project: String,
        action: ComposeAction,
        output: String,
        scroll: u16,
        is_error: bool,
        running: bool,
    },
    /// Connection/context picker (Docker contexts, Podman, remote hosts).
    BackendSelector {
        selected: usize,
    },
    /// Create & run container form: [image, name, ports, env, cmd]
    Run {
        focus: usize,
        fields: [String; 5],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    List,
    Detail,
}

#[derive(Debug, Clone)]
pub enum ConfirmTarget {
    Container { id: String, name: String },
    Image { id: String, name: String },
    Network { id: String, name: String },
    Volume { name: String },
    ComposeDown { project: ComposeProject },
    PruneContainers,
    PruneImages,
    PruneVolumes,
    PruneNetworks,
}

pub struct DockerModule {
    pub(super) client: Option<DockerClient>,
    pub connected: bool,
    pub connections: Vec<ConnectionSpec>,
    pub active_connection: String,
    /// Connections that failed to ping since the last successful connect, so
    /// fallback does not bounce between dead backends forever.
    pub(super) failed_connections: HashSet<String>,
    pub sub_tab: DockerSubTab,
    pub detail_tab: DetailTab,
    pub focus: FocusPane,

    pub containers: Vec<ContainerItem>,
    pub container_table_state: TableState,

    pub images: Vec<ImageItem>,
    pub image_table_state: TableState,

    pub networks: Vec<NetworkItem>,
    pub network_table_state: TableState,

    pub volumes: Vec<VolumeItem>,
    pub volume_table_state: TableState,

    pub compose_table_state: TableState,
    pub compose_logs: VecDeque<String>,
    pub compose_log_scroll: u16,
    pub compose_log_follow: bool,
    pub active_compose_project: Option<String>,
    pub(super) compose_log_cancel: Option<CancellationToken>,

    /// Render the container list as a collapsible compose-project directory tree.
    pub group_by_compose: bool,
    /// Names of collapsed project directories (persisted in the UI session).
    pub(super) collapsed_compose_projects: HashSet<String>,
    /// Projects seen since startup so directory rows survive container removal.
    pub(super) known_compose_projects: HashSet<String>,
    pub(super) auto_refresh_ticks: u32,

    pub filter_mode: bool,
    pub filter_text: String,

    pub logs: VecDeque<String>,
    pub log_scroll: u16,
    pub auto_follow: bool,
    pub active_log_container: Option<String>,
    pub(super) log_cancel: Option<CancellationToken>,

    pub inspect_detail: Option<ContainerDetail>,
    pub inspect_scroll: u16,

    pub stats: Option<ContainerStats>,
    pub stats_error: Option<String>,
    pub cpu_history: Vec<u64>,
    pub mem_history: Vec<u64>,
    pub(super) stats_cancel: Option<CancellationToken>,

    pub image_detail: Option<ImageDetail>,
    pub image_detail_error: Option<String>,
    pub(super) active_image_id: Option<String>,

    pub pull_status: Option<String>,
    pub(super) pull_image: Option<String>,
    pub(super) pull_cancel: Option<CancellationToken>,

    pub log_search: String,
    pub log_search_mode: bool,
    pub log_match_pos: Option<usize>,

    pub file_browser: Option<FileBrowserState>,
    pub(super) file_browser_request: u64,

    pub modal: DockerModal,
    /// Streaming AI log summary viewer (`a` / `:ai`).
    pub ai_viewer: Option<crate::modules::ai::AiViewer>,
    /// Monotonic AI request id; older chunks are discarded.
    pub ai_seq: u64,
    pub(super) pending_exec: Option<(String, String)>,

    pub confirm_modal: Option<ConfirmTarget>,
    pub(super) pending_g: bool,
    /// `d` operator armed: `dd` removes the selected resource.
    pub(super) pending_d: bool,
    pub(super) pending_ctrl_w: bool,
    pub(super) pending_toggle: Option<String>,
    /// Container id to select once the first container list arrives (session restore).
    pub(super) restore_container_id: Option<String>,
    /// Connection name to restore on startup.
    pub(super) restore_connection: Option<String>,
}
