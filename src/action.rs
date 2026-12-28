use crate::modules::{
    docker::client::{
        ContainerDetail, ContainerItem, ContainerStats, ImageDetail, ImageItem, NetworkItem,
        VolumeItem,
    },
    git::client::GitSnapshot,
    http::client::HttpResponseData,
    utils::tools::PortProcess,
};

#[derive(Debug, Clone)]
pub enum Action {
    Quit,
    Tick,
    SwitchTab(usize),
    Notify {
        message: String,
        is_error: bool,
    },
    ExecShell {
        container_id: String,
        container_name: String,
        cli: String,
        env: Vec<(String, String)>,
    },
    /// Open a source file in the external editor (`gd`, Git `e`).
    OpenCode {
        file: String,
        line: Option<u32>,
        symbol: Option<String>,
        /// Trigger a Git snapshot refresh once the editor command returns.
        reload_git: bool,
    },
    Docker(DockerAction),
    Http(HttpAction),
    Git(GitAction),
    Todo(TodoAction),
    Utils(UtilsAction),
}

#[derive(Debug, Clone)]
pub enum UtilsAction {
    PortsLoaded(Result<Vec<PortProcess>, String>),
    KillFinished(Result<String, String>),
}

#[derive(Debug, Clone)]
pub enum TodoAction {
    BranchNameGenerated {
        id: u64,
        seq: u64,
        result: Result<String, String>,
    },
}

#[derive(Debug, Clone)]
pub enum GitAction {
    SnapshotLoaded(Result<GitSnapshot, String>),
    DetailLoaded(Result<String, String>),
    CommitDetailLoaded {
        hash: String,
        result: Result<crate::modules::git::client::CommitDetail, String>,
    },
    OperationFinished(Result<String, String>),
    HunkDiffLoaded {
        path: String,
        staged: bool,
        result: Result<Vec<crate::modules::git::hunk::DiffFile>, String>,
    },
    BlameLoaded {
        path: String,
        result: Result<Vec<crate::modules::git::blame::BlameLine>, String>,
    },
    ConflictSidesLoaded {
        path: String,
        result: Result<crate::modules::git::compare::ConflictSides, String>,
    },
    RebaseTodoLoaded(
        Result<
            (
                Option<String>,
                Vec<crate::modules::git::rebase::RebaseTodoItem>,
            ),
            String,
        >,
    ),
    CommitMessageGenerated {
        seq: u64,
        result: Result<String, String>,
    },
    BranchNameGenerated {
        seq: u64,
        result: Result<String, String>,
    },
    /// Scoped Log reload result (filter / branch / author / reflog / file history).
    LogLoaded {
        seq: u64,
        result: Result<crate::modules::git::client::LogData, String>,
    },
    /// Changed files of the selected stash.
    StashFilesLoaded {
        index: usize,
        result: Result<Vec<crate::modules::git::client::CommitFileItem>, String>,
    },
    /// Commit message history plus `.gitmessage` / `commit.template` content.
    CommitHelpersLoaded {
        messages: Vec<String>,
        template: Option<String>,
    },
    /// Status of every registered repository for the Worktrees view.
    RepoStatusesLoaded(Vec<crate::modules::git::client::RepoStatus>),
    /// Plain-text AI result for the explain / review / PR viewer.
    AiTextGenerated {
        seq: u64,
        result: Result<String, String>,
    },
    /// Blame info for the inline blame bar in the Files diff view.
    InlineBlameLoaded {
        path: String,
        result: Result<Vec<crate::modules::git::blame::BlameLine>, String>,
    },
    /// Diff loaded for the scrollable Viewer modal (working tree / branch compare).
    DiffViewerLoaded {
        title: String,
        result: Result<String, String>,
    },
    /// Refresh the snapshot after an external editor session touched files.
    RefreshRequested,
}

#[derive(Debug, Clone)]
pub enum HttpAction {
    ResponseReceived {
        request_id: u64,
        result: Result<HttpResponseData, String>,
    },
    /// Background `:api sync` finished (programmatic OpenAPI → OpenCollection).
    ApiSyncFinished {
        result: Result<crate::ocgen::SyncOutcome, String>,
    },
}

#[derive(Debug, Clone)]
pub enum DockerAction {
    Connected(bool),
    ContainersLoaded(Result<Vec<ContainerItem>, String>),
    ImagesLoaded(Result<Vec<ImageItem>, String>),
    NetworksLoaded(Result<Vec<NetworkItem>, String>),
    VolumesLoaded(Result<Vec<VolumeItem>, String>),
    DetailLoaded {
        container_id: String,
        result: Result<ContainerDetail, String>,
    },
    LogLine {
        container_id: String,
        line: String,
    },
    LogStreamEnded {
        container_id: String,
        error: Option<String>,
    },
    OperationFinished {
        message: String,
        is_error: bool,
    },
    StatsUpdated {
        container_id: String,
        result: Result<ContainerStats, String>,
    },
    ImageDetailLoaded {
        image_id: String,
        result: Result<ImageDetail, String>,
    },
    PullProgress {
        image: String,
        status: String,
    },
    PullFinished {
        image: String,
        result: Result<(), String>,
    },
    ExecFinished {
        container_id: String,
        command: String,
        result: Result<String, String>,
    },
    /// Container file browser directory listing result.
    FileListLoaded {
        request_id: u64,
        result: Result<Vec<crate::modules::docker::client::ContainerFileEntry>, String>,
    },
    /// Compose project log line.
    ComposeLogLine {
        project: String,
        line: String,
    },
    ComposeLogEnded {
        project: String,
        error: Option<String>,
    },
    ComposeOperationFinished {
        project: String,
        action: crate::modules::docker::client::ComposeAction,
        result: Result<String, String>,
    },
    /// Active connection switched.
    ConnectionChanged {
        name: String,
        result: Result<crate::modules::docker::client::DockerClient, String>,
    },
}
