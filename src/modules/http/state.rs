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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolution {
    Overwrite,
    KeepBoth,
    Skip,
}

#[derive(Debug, Clone)]
pub struct ImportConflictEntry {
    pub existing_idx: usize,
    pub incoming_idx: usize,
    pub resolution: Option<ConflictResolution>,
}

#[derive(Debug, Clone)]
pub struct PendingImport {
    pub bundle: ImportBundle,
    pub conflicts: Vec<ImportConflictEntry>,
    pub selected: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    EditingUrl,
    EditingBody,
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
    NewFolder {
        buffer: String,
    },
    ExportModal {
        format: ExportFormat,
        scroll: u16,
    },
    ImportPrompt {
        buffer: String,
    },
    ImportConflict,
    SearchingSidebar {
        buffer: String,
        original: String,
    },
    SearchingResponse,
    SaveResponse {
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

/// In-memory snapshot of the most recent collection deletion for Ctrl+Z undo.
#[derive(Debug, Clone)]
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

    pub current: HttpRequestSpec,
    pub param_idx: usize,
    pub header_idx: usize,
    pub form_idx: usize,
    pub body_editor: TextArea<'static>,

    /// Case-insensitive filter applied to Collections / History sidebar items.
    pub sidebar_search: String,
    pub(super) pending_import: Option<PendingImport>,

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
    pub(super) pending_ctrl_w: bool,
    pub(super) undo: Option<HttpUndo>,
}
