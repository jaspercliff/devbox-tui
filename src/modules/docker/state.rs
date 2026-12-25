use super::*;

pub(super) const MAX_LOG_LINES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockerSubTab {
    Containers,
    Images,
    Networks,
    Volumes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Logs,
    Inspect,
    Stats,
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
    /// Copy a file out of a container: input is the path inside the container.
    CopyFile {
        buffer: String,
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
    PruneContainers,
    PruneImages,
    PruneVolumes,
    PruneNetworks,
}

pub struct DockerModule {
    pub(super) client: Option<DockerClient>,
    pub connected: bool,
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

    /// Group the container list by compose project (sorted) and show a Project column.
    pub group_by_compose: bool,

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

    pub modal: DockerModal,
    pub(super) pending_exec: Option<(String, String)>,

    pub confirm_modal: Option<ConfirmTarget>,
    pub(super) pending_g: bool,
    pub(super) pending_ctrl_w: bool,
    pub(super) pending_toggle: Option<String>,
    /// Container id to select once the first container list arrives (session restore).
    pub(super) restore_container_id: Option<String>,
}
