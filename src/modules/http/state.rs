use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Collections,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpFocus {
    Sidebar,
    UrlBar,
    Request,
    Response,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestTab {
    Params,
    Headers,
    Body,
    Auth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseTab {
    Body,
    Headers,
}

/// One visible line in the Collections sidebar tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectionRow {
    Folder {
        path: String,
        depth: usize,
        count: usize,
        collapsed: bool,
    },
    Request {
        index: usize,
        depth: usize,
    },
}

pub(super) fn folder_ancestors(path: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut acc = String::new();
    for seg in path.split('/').filter(|s| !s.is_empty()) {
        if !acc.is_empty() {
            acc.push('/');
        }
        acc.push_str(seg);
        out.push(acc.clone());
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    EditingUrl,
    EditingBody,
    /// Editing the `doc` text of the current request.
    EditingDoc,
    EditingKv {
        is_params: bool,
        index: usize,
        editing_value: bool,
        buffer: String,
    },
    EditingFormField {
        index: usize,
        editing_value: bool,
        buffer: String,
    },
    EditingAuth {
        field_idx: usize, // 0 = token/username, 1 = password
        buffer: String,
    },
    NamingSave {
        buffer: String,
    },
    RenamingRequest {
        target_idx: Option<usize>,
        buffer: String,
    },
    NewFolder {
        buffer: String,
    },
    SearchingSidebar {
        buffer: String,
        original: String,
    },
    SearchingResponse,
    SaveResponse {
        buffer: String,
    },
    /// Paste / type a `curl` command to import into the current request.
    ImportCurl {
        buffer: String,
    },
    EnvModal {
        var_idx: usize,
        editing_kv: Option<(bool, String)>, // (editing_value, buffer)
    },
    EnvNamePrompt {
        is_new: bool,
        buffer: String,
    },
    /// Confirm deleting a folder or a saved request.
    ConfirmDelete {
        target: DeleteTarget,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteTarget {
    Folder {
        path: String,
        requests: usize,
        folders: usize,
    },
    Request {
        index: usize,
        name: String,
    },
}

/// In-memory snapshot of the most recent collection deletion for `u` undo.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum HttpUndo {
    DeleteRequest {
        index: usize,
        spec: HttpRequestSpec,
    },
    DeleteFolder {
        path: String,
        requests: Vec<HttpRequestSpec>,
        folders: Vec<String>,
    },
}

pub struct HttpModule {
    pub focus: HttpFocus,
    pub sidebar_tab: SidebarTab,
    pub request_tab: RequestTab,
    pub response_tab: ResponseTab,
    pub input_mode: InputMode,

    pub collections: Vec<HttpRequestSpec>,
    /// Ordered folder paths (parents before children), e.g. `["My API", "My API/Auth"]`.
    pub folders: Vec<String>,
    /// Folder paths that are collapsed in the sidebar tree.
    pub collapsed: std::collections::HashSet<String>,
    pub sidebar_state: ListState,

    pub history: Vec<HttpHistoryEntry>,
    pub history_state: ListState,

    pub environments: Vec<HttpEnvironment>,
    pub active_env: Option<usize>,
    pub workspace: crate::modules::http::workspace::HttpWorkspace,

    pub current: HttpRequestSpec,
    /// fzf-lua style source picker opened by `gl`.
    pub code_picker: CodePickerState,
    /// Favorite / recent workspace picker (also shown on startup when no
    /// workspace is discovered in the current directory).
    pub workspace_picker: WorkspacePickerState,
    /// True only when startup fell back to the scratch directory (no configured
    /// `http_work_dir` and no discoverable collection in cwd / ancestors).
    pub startup_fell_back: bool,
    /// Workspace from the last session, promoted to the top of the picker.
    pub(super) session_workspace: Option<String>,
    pub param_idx: usize,
    pub header_idx: usize,
    pub form_idx: usize,
    pub body_editor: TextArea<'static>,
    pub doc_editor: TextArea<'static>,

    /// Case-insensitive filter applied to Collections / History sidebar items.
    pub sidebar_search: String,

    /// Streaming AI analysis viewer (`Space i` / `:ai`).
    pub ai_viewer: Option<crate::modules::ai::AiViewer>,
    /// Monotonic AI request id; older chunks are discarded.
    pub ai_seq: u64,

    pub response: Option<HttpResponseData>,
    pub response_error: Option<String>,
    pub response_scroll: u16,
    pub response_search: String,
    pub response_match_pos: Option<usize>,

    pub is_sending: bool,
    pub active_request_id: u64,
    pub(super) pending_request_spec: Option<HttpRequestSpec>,
    pub(super) cancel_token: Option<CancellationToken>,
    pub(super) pending_g: bool,
    /// `d` operator armed: `dd` deletes the selected sidebar item / environment.
    pub(super) pending_d: bool,
    /// `Space` leader armed for HTTP operations.
    pub(super) space_pending: bool,
    pub(super) pending_ctrl_w: bool,
    pub(super) undo: Option<HttpUndo>,
    /// Active external-editor session (body / doc / request yml) watched for saves.
    pub(super) external_edit: Option<super::external_edit::ExternalEditSession>,
    /// True while a background `:api sync` generation is running.
    pub api_syncing: bool,
}
