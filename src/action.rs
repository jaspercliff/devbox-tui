use crate::modules::{
    docker::client::{
        ContainerDetail, ContainerItem, ContainerStats, ImageDetail, ImageItem, NetworkItem,
        VolumeItem,
    },
    git::client::GitSnapshot,
    github::client::{
        GhContributionCalendar, GhError, GhIssue, GhIssueDetail, GhPr, GhPrDetail, GhRepo,
        GhRepoOverview, GhRun, GhRunDetail,
    },
    http::client::HttpResponseData,
    ssh::{PortForward, SshOutput, TransferEntry, TransferProgress, TransferSide},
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
    /// Native CLI command that is about to run (shown as a bottom-right preview).
    CliCommand {
        command: String,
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
    GitHub(GitHubAction),
    Todo(TodoAction),
    Utils(UtilsAction),
    Ssh(SshAction),
}

#[derive(Debug, Clone)]
pub enum SshAction {
    CommandFinished(Result<SshOutput, String>),
    ForwardStarted {
        forward: PortForward,
    },
    ForwardStartFailed {
        message: String,
    },
    ForwardEnded {
        id: u64,
        message: String,
    },
    /// Remote `pwd` resolved when opening the file transfer dialog.
    TransferOpened {
        alias: String,
        result: Result<String, String>,
    },
    /// Directory listing for one side of the file transfer dialog.
    TransferDirLoaded {
        seq: u64,
        side: TransferSide,
        result: Result<Vec<TransferEntry>, String>,
    },
    /// Streaming byte progress for an active upload/download.
    TransferProgress {
        transfer_id: u64,
        progress: TransferProgress,
    },
    /// Final status of an upload/download.
    TransferFinished {
        transfer_id: u64,
        result: Result<String, String>,
    },
    /// Raw PTY bytes from the embedded SSH terminal.
    TerminalOutput {
        session_id: u64,
        alias: String,
        bytes: Vec<u8>,
    },
    /// The embedded SSH process has exited.
    TerminalExited {
        session_id: u64,
        alias: String,
        message: String,
        is_error: bool,
    },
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
    /// Incremental AI output for the subtask-splitting viewer.
    AiChunk { seq: u64, chunk: String },
    /// Final AI result for the subtask-splitting viewer.
    AiFinished {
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
    RemoteOperationFinished(Result<String, String>),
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
    /// Incremental AI output chunk for the explain / review / PR viewer.
    AiTextChunk {
        seq: u64,
        chunk: String,
    },
    /// Result of removing a worktree (surfaced as a reason modal on failure).
    WorktreeRemoveFinished {
        path: String,
        result: Result<String, String>,
    },
    /// Result of deleting a local branch (translated error surface as a modal).
    BranchDeleteFinished {
        branch: String,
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
    /// Incremental AI output for the response analysis viewer.
    AiChunk { seq: u64, chunk: String },
    /// Final AI result for the response analysis viewer.
    AiFinished {
        seq: u64,
        result: Result<String, String>,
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
    LogLines {
        container_id: String,
        lines: Vec<String>,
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
    ComposeLogLines {
        project: String,
        lines: Vec<String>,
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
    /// Incremental AI output for the log summary viewer.
    AiChunk {
        seq: u64,
        chunk: String,
    },
    /// Final AI result for the log summary viewer.
    AiFinished {
        seq: u64,
        result: Result<String, String>,
    },
}

#[derive(Debug, Clone)]
pub enum GitHubAction {
    /// gh availability, auth state and repository resolution completed.
    BootstrapLoaded {
        seq: u64,
        result: Result<GhRepo, GhError>,
    },
    PullsLoaded {
        seq: u64,
        result: Result<Vec<GhPr>, GhError>,
    },
    IssuesLoaded {
        seq: u64,
        result: Result<Vec<GhIssue>, GhError>,
    },
    RunsLoaded {
        seq: u64,
        result: Result<Vec<GhRun>, GhError>,
    },
    ContributionsLoaded {
        seq: u64,
        year: i32,
        result: Result<GhContributionCalendar, GhError>,
    },
    RepoOverviewLoaded {
        seq: u64,
        result: Result<GhRepoOverview, GhError>,
    },
    PullDetailLoaded {
        seq: u64,
        number: u64,
        result: Result<GhPrDetail, GhError>,
    },
    IssueDetailLoaded {
        seq: u64,
        number: u64,
        result: Result<GhIssueDetail, GhError>,
    },
    RunDetailLoaded {
        seq: u64,
        run_id: u64,
        result: Result<GhRunDetail, GhError>,
    },
    RunLogsLoaded {
        seq: u64,
        run_id: u64,
        result: Result<String, GhError>,
    },
    OperationFinished {
        result: Result<String, GhError>,
        refresh: bool,
        refresh_git: bool,
    },
    /// Incremental AI output for the issue / PR summary viewer.
    AiChunk { seq: u64, chunk: String },
    /// Final AI result for the issue / PR summary viewer.
    AiFinished {
        seq: u64,
        result: Result<String, String>,
    },
}
