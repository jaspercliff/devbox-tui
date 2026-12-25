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
    },
    Docker(DockerAction),
    Http(HttpAction),
    Git(GitAction),
    Utils(UtilsAction),
}

#[derive(Debug, Clone)]
pub enum UtilsAction {
    PortsLoaded(Result<Vec<PortProcess>, String>),
    KillFinished(Result<String, String>),
}

#[derive(Debug, Clone)]
pub enum GitAction {
    SnapshotLoaded(Result<GitSnapshot, String>),
    DetailLoaded(Result<String, String>),
    OperationFinished(Result<String, String>),
}

#[derive(Debug, Clone)]
pub enum HttpAction {
    ResponseReceived {
        request_id: u64,
        result: Result<HttpResponseData, String>,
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
}
