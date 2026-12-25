use super::*;
use crate::modules::http::workspace::HttpWorkspace;

const ENV_NAME_NONE: &str = "none";
const MSG_NAME_EMPTY: &str = "Request name cannot be empty";
const MSG_NO_COLLECTION: &str = "No opencollection.yml found";

impl HttpModule {
    pub fn new() -> Self {
        let root = std::env::current_dir()
            .ok()
            .and_then(|d| HttpWorkspace::resolve(&d))
            .unwrap_or_else(crate::config::http_work_dir);

        let data = HttpWorkspace::load(root.clone()).unwrap_or_else(|_| {
            crate::modules::http::workspace::WorkspaceData {
                workspace: HttpWorkspace::empty(root),
                requests: Vec::new(),
                folders: Vec::new(),
                environments: Vec::new(),
            }
        });
        let workspace = data.workspace;
        let collections = data.requests;
        let mut folders = data.folders;
        let environments = data.environments;

        for c in &collections {
            if let Some(f) = &c.folder {
                for anc in folder_ancestors(f) {
                    if !folders.contains(&anc) {
                        folders.push(anc);
                    }
                }
            }
        }
        let current = collections.first().cloned().unwrap_or_default();
        let sidebar_state = ListState::default();

        let history = load_history();
        let mut history_state = ListState::default();
        if !history.is_empty() {
            history_state.select(Some(0));
        }

        let active_env = if environments.is_empty() {
            None
        } else {
            Some(
                load_active_env()
                    .filter(|idx| *idx < environments.len())
                    .unwrap_or(0),
            )
        };

        let body_editor = Self::make_textarea(&current.body);

        let mut module = Self {
            focus: HttpFocus::UrlBar,
            sidebar_tab: SidebarTab::Collections,
            request_tab: RequestTab::Params,
            response_tab: ResponseTab::Body,
            input_mode: InputMode::Normal,
            collections,
            folders,
            collapsed: std::collections::HashSet::new(),
            sidebar_state,
            history,
            history_state,
            environments,
            active_env,
            workspace,
            current,
            param_idx: 0,
            header_idx: 0,
            form_idx: 0,
            body_editor,
            sidebar_search: String::new(),
            response: None,
            response_error: None,
            response_scroll: 0,
            response_search: String::new(),
            response_match_pos: None,
            is_sending: false,
            active_request_id: 0,
            pending_request_spec: None,
            cancel_token: None,
            pending_g: false,
            pending_ctrl_w: false,
            undo: None,
        };
        module.clamp_sidebar_selection();
        module
    }

    pub fn active_env_ref(&self) -> Option<&HttpEnvironment> {
        self.active_env.and_then(|i| self.environments.get(i))
    }

    pub fn active_env_name(&self) -> &str {
        self.active_env_ref()
            .map(|e| e.name.as_str())
            .unwrap_or(ENV_NAME_NONE)
    }

    /// Directory holding the currently selected request's `.yml` file.
    /// Falls back to `<collection>/<relative folder>` when the full path is
    /// too wide for the sidebar status line.
    pub fn current_working_dir(&self, max_chars: usize) -> String {
        let full = HttpWorkspace::display_dir(&self.current.folder, &self.workspace.root);
        if full.chars().count() <= max_chars {
            return full;
        }
        match &self.current.folder {
            Some(folder) if !folder.is_empty() => {
                if self.workspace.aggregated {
                    folder.clone()
                } else {
                    format!("{}/{}", self.workspace.collection_name, folder)
                }
            }
            _ => self.workspace.collection_name.clone(),
        }
    }

    pub(super) fn set_active_env(&mut self, idx: Option<usize>) {
        let valid = idx.filter(|i| *i < self.environments.len());
        self.active_env = valid;
        save_active_env(valid);
    }

    /// In an aggregated workspace, qualify a bare environment name with its
    /// collection prefix so it round-trips to the same collection on reload.
    pub(super) fn qualified_env_name(
        workspace: &HttpWorkspace,
        current_folder: Option<&str>,
        raw: &str,
        old_name: Option<&str>,
    ) -> String {
        use crate::modules::http::workspace::FOLDER_SEPARATOR;
        let raw = raw.trim();
        if !workspace.aggregated || raw.contains(FOLDER_SEPARATOR) {
            return raw.to_string();
        }
        let prefix = old_name
            .filter(|n| n.contains(FOLDER_SEPARATOR))
            .and_then(|n| n.split(FOLDER_SEPARATOR).next())
            .or_else(|| current_folder.and_then(|f| f.split(FOLDER_SEPARATOR).next()))
            .or(workspace.default_collection.as_deref());
        match prefix {
            Some(prefix) if !prefix.is_empty() => format!("{prefix}{FOLDER_SEPARATOR}{raw}"),
            _ => raw.to_string(),
        }
    }

    pub(super) fn persist_env(&self, env: &HttpEnvironment) {
        let _ = self.workspace.write_environment(env);
    }

    pub(super) fn persist_all_envs(&self) {
        for env in &self.environments {
            self.persist_env(env);
        }
    }

    pub fn response_content(&self) -> Option<&str> {
        self.response
            .as_ref()
            .map(|resp| resp.pretty_json.as_deref().unwrap_or(&resp.body))
    }

    /// Line indices (0-based) in the rendered response body that contain the
    /// current search query, case-insensitively.
    pub fn response_matches(&self) -> Vec<usize> {
        let q = self.response_search.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let Some(content) = self.response_content() else {
            return Vec::new();
        };
        content
            .lines()
            .enumerate()
            .filter_map(|(idx, line)| line.to_lowercase().contains(&q).then_some(idx))
            .collect()
    }

    pub(super) fn make_textarea(content: &str) -> TextArea<'static> {
        let lines: Vec<String> = if content.is_empty() {
            vec![String::new()]
        } else {
            content.lines().map(String::from).collect()
        };
        TextArea::new(lines)
    }

    pub(super) fn sync_body_from_editor(&mut self) {
        self.current.body = self.body_editor.lines().join("\n");
    }

    pub(super) fn rename_request(
        &mut self,
        target_idx: Option<usize>,
        new_name: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            let _ = tx.send(Action::Notify {
                message: MSG_NAME_EMPTY.to_string(),
                is_error: true,
            });
            return;
        }
        let new_name = trimmed.to_string();
        if let Some(idx) = target_idx {
            if let Some(req) = self.collections.get_mut(idx) {
                let old_name = req.name.clone();
                let old_folder = req.folder.clone();
                req.name = new_name.clone();
                if self.current.name == old_name && self.current.folder == old_folder {
                    self.current.name = new_name.clone();
                }
                let updated = req.clone();
                let _ = self
                    .workspace
                    .rename_request(&old_folder, &old_name, &updated);
            }
        } else {
            let old_name = self.current.name.clone();
            let old_folder = self.current.folder.clone();
            self.current.name = new_name.clone();
            if let Some(req) = self
                .collections
                .iter_mut()
                .find(|c| c.name == old_name && c.folder == old_folder)
            {
                req.name = new_name.clone();
                let updated = req.clone();
                let _ = self
                    .workspace
                    .rename_request(&old_folder, &old_name, &updated);
            }
        }
        let _ = tx.send(Action::Notify {
            message: format!("Renamed to '{new_name}'"),
            is_error: false,
        });
    }

    pub(super) fn open_workspace(&mut self, dir: &str, tx: &mpsc::UnboundedSender<Action>) {
        let path = crate::modules::http::workspace::expand_work_dir(dir);
        let Some(root) = HttpWorkspace::resolve(&path) else {
            let _ = tx.send(Action::Notify {
                message: format!("{MSG_NO_COLLECTION} in '{}'", path.display()),
                is_error: true,
            });
            return;
        };

        match HttpWorkspace::load(root) {
            Ok(data) => {
                let count = data.requests.len();
                let ws_name = data.workspace.collection_name.clone();
                self.workspace = data.workspace;
                self.collections = data.requests;
                self.folders = data.folders;
                self.collapsed.clear();
                if data.environments.is_empty() {
                    self.environments.clear();
                    self.active_env = None;
                } else {
                    self.environments = data.environments;
                    self.active_env = Some(0);
                }
                if let Some(first) = self.collections.first().cloned() {
                    self.load_request(first);
                }
                self.clamp_sidebar_selection();
                let _ = tx.send(Action::Notify {
                    message: format!("Opened '{ws_name}' ({count} requests)"),
                    is_error: false,
                });
            }
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
            }
        }
    }

    pub(super) fn reload_workspace(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let root = self.workspace.root.clone();
        match HttpWorkspace::load(root) {
            Ok(data) => {
                let count = data.requests.len();
                self.workspace = data.workspace;
                self.collections = data.requests;
                self.folders = data.folders;
                if !data.environments.is_empty() {
                    self.environments = data.environments;
                }
                self.clamp_sidebar_selection();
                let _ = tx.send(Action::Notify {
                    message: format!("Reloaded {count} requests from disk"),
                    is_error: false,
                });
            }
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
            }
        }
    }

    pub fn select_collection_index(&mut self, idx: usize) {
        if let Some(spec) = self.collections.get(idx).cloned() {
            self.load_request(spec);
        }
    }

    pub(super) fn load_request(&mut self, spec: HttpRequestSpec) {
        self.current = spec;
        self.body_editor = Self::make_textarea(&self.current.body);
        self.param_idx = 0;
        self.header_idx = 0;
        self.form_idx = 0;
    }

    /// Add a folder path (and its ancestors) to the persisted folder list.
    pub(super) fn ensure_folder(&mut self, path: &str) {
        let Some(normalized) = normalize_folder(path) else {
            return;
        };
        for anc in folder_ancestors(&normalized) {
            if !self.folders.iter().any(|f| f == &anc) {
                self.folders.push(anc);
            }
        }
    }

    /// All known folder paths, including ancestors and folders referenced only
    /// by requests, in parent-before-child order.
    pub fn all_folder_paths(&self) -> Vec<String> {
        let mut ordered: Vec<String> = Vec::new();
        let push = |path: &str, ordered: &mut Vec<String>| {
            for anc in folder_ancestors(path) {
                if !ordered.iter().any(|f| f == &anc) {
                    ordered.push(anc);
                }
            }
        };
        for f in &self.folders {
            push(f, &mut ordered);
        }
        for c in &self.collections {
            if let Some(f) = &c.folder {
                push(f, &mut ordered);
            }
        }
        ordered
    }

    /// True when a collection request matches the current sidebar search query.
    pub(super) fn matches_collection_search(&self, spec: &HttpRequestSpec) -> bool {
        let q = self.sidebar_search.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        spec.name.to_lowercase().contains(&q)
            || spec.url.to_lowercase().contains(&q)
            || spec.method.as_str().to_lowercase().contains(&q)
            || spec
                .folder
                .as_deref()
                .is_some_and(|f| f.to_lowercase().contains(&q))
    }

    /// Flatten the collection tree into visible sidebar rows, narrowed by the
    /// active sidebar search query (folders stay visible while any descendant
    /// folder or request matches).
    pub fn collection_rows(&self) -> Vec<CollectionRow> {
        let folders = self.all_folder_paths();
        let q = self.sidebar_search.trim().to_lowercase();
        let visible_requests: HashSet<usize> = self
            .collections
            .iter()
            .enumerate()
            .filter(|(_, c)| self.matches_collection_search(c))
            .map(|(i, _)| i)
            .collect();
        let mut visible_folders: HashSet<String> = HashSet::new();
        if q.is_empty() {
            for f in &folders {
                visible_folders.insert(f.clone());
            }
        } else {
            for f in &folders {
                if f.to_lowercase().contains(&q)
                    || f.rsplit('/')
                        .next()
                        .is_some_and(|seg| seg.to_lowercase().contains(&q))
                {
                    visible_folders.insert(f.clone());
                }
            }
            for c in &self.collections {
                if self.matches_collection_search(c)
                    && let Some(folder) = &c.folder
                {
                    for seg in folder_ancestors(folder) {
                        visible_folders.insert(seg);
                    }
                }
            }
            // Keep ancestors of matching folders.
            for f in visible_folders.clone() {
                for seg in folder_ancestors(&f) {
                    visible_folders.insert(seg);
                }
            }
        }

        let mut rows = Vec::new();
        for f in &folders {
            if !f.contains('/') && visible_folders.contains(f) {
                Self::push_folder_rows(
                    f,
                    0,
                    &folders,
                    &self.collections,
                    &self.collapsed,
                    &visible_folders,
                    &visible_requests,
                    &mut rows,
                );
            }
        }
        for (i, c) in self.collections.iter().enumerate() {
            if c.folder.is_none() && visible_requests.contains(&i) {
                rows.push(CollectionRow::Request { index: i, depth: 0 });
            }
        }
        rows
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn push_folder_rows(
        path: &str,
        depth: usize,
        folders: &[String],
        collections: &[HttpRequestSpec],
        collapsed: &std::collections::HashSet<String>,
        visible_folders: &HashSet<String>,
        visible_requests: &HashSet<usize>,
        rows: &mut Vec<CollectionRow>,
    ) {
        let prefix = format!("{path}/");
        let count = collections
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                visible_requests.contains(i)
                    && c.folder
                        .as_deref()
                        .is_some_and(|f| f == path || f.starts_with(&prefix))
            })
            .count();
        let is_collapsed = collapsed.contains(path);
        rows.push(CollectionRow::Folder {
            path: path.to_string(),
            depth,
            count,
            collapsed: is_collapsed,
        });
        if is_collapsed {
            return;
        }
        for child in folders {
            if visible_folders.contains(child)
                && let Some(rest) = child.strip_prefix(&prefix)
                && !rest.contains('/')
            {
                Self::push_folder_rows(
                    child,
                    depth + 1,
                    folders,
                    collections,
                    collapsed,
                    visible_folders,
                    visible_requests,
                    rows,
                );
            }
        }
        for (i, c) in collections.iter().enumerate() {
            if visible_requests.contains(&i) && c.folder.as_deref() == Some(path) {
                rows.push(CollectionRow::Request {
                    index: i,
                    depth: depth + 1,
                });
            }
        }
    }

    /// Map the selected history row to its index in `self.history`.
    pub(super) fn selected_history_index(&self) -> Option<usize> {
        let visible = self.history_state.selected()?;
        self.filtered_history_indices().get(visible).copied()
    }

    /// History indices matching the current sidebar search query.
    pub fn filtered_history_indices(&self) -> Vec<usize> {
        let q = self.sidebar_search.trim().to_lowercase();
        self.history
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                if q.is_empty() {
                    return true;
                }
                h.spec.method.as_str().to_lowercase().contains(&q)
                    || h.spec.url.to_lowercase().contains(&q)
                    || h.spec.name.to_lowercase().contains(&q)
                    || h.timestamp.contains(&q)
                    || h.status.is_some_and(|s| s.to_string().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub(super) fn open_sidebar_search(&mut self) {
        let original = self.sidebar_search.clone();
        self.input_mode = InputMode::SearchingSidebar {
            buffer: original.clone(),
            original,
        };
    }

    pub(super) fn apply_sidebar_search(&mut self, query: String) {
        self.sidebar_search = query;
        self.clamp_sidebar_selection();
        if self.sidebar_tab == SidebarTab::History {
            let len = self.filtered_history_indices().len();
            if len == 0 {
                self.history_state.select(None);
            } else {
                let cur = self.history_state.selected().unwrap_or(0).min(len - 1);
                self.history_state.select(Some(cur));
            }
        }
    }

    pub(super) fn clamp_sidebar_selection(&mut self) {
        match self.sidebar_tab {
            SidebarTab::Collections => {
                let len = self.collection_rows().len();
                if len == 0 {
                    self.sidebar_state.select(None);
                } else {
                    let cur = self.sidebar_state.selected().unwrap_or(0).min(len - 1);
                    self.sidebar_state.select(Some(cur));
                }
            }
            SidebarTab::History => {
                let len = self.filtered_history_indices().len();
                if len == 0 {
                    self.history_state.select(None);
                } else {
                    let cur = self.history_state.selected().unwrap_or(0).min(len - 1);
                    self.history_state.select(Some(cur));
                }
            }
        }
    }

    pub(super) fn selected_row(&self) -> Option<CollectionRow> {
        let idx = self.sidebar_state.selected()?;
        self.collection_rows().into_iter().nth(idx)
    }

    /// Folder that new requests / imports should land in: the selected folder,
    /// or the folder containing the selected request.
    pub(super) fn selected_folder(&self) -> Option<String> {
        let folder = match self.selected_row()? {
            CollectionRow::Folder { path, .. } => Some(path),
            CollectionRow::Request { index, .. } => {
                self.collections.get(index).and_then(|c| c.folder.clone())
            }
        };
        folder.or_else(|| self.workspace.default_collection.clone())
    }

    pub(super) fn expand_folder(&mut self, folder: &str) {
        for anc in folder_ancestors(folder) {
            self.collapsed.remove(&anc);
        }
    }

    pub(super) fn select_collection_item(&mut self, item_idx: usize) {
        if let Some(folder) = self
            .collections
            .get(item_idx)
            .and_then(|c| c.folder.clone())
        {
            self.expand_folder(&folder);
        }
        let rows = self.collection_rows();
        if let Some(row_idx) = rows
            .iter()
            .position(|r| matches!(r, CollectionRow::Request { index, .. } if *index == item_idx))
        {
            self.sidebar_state.select(Some(row_idx));
        }
    }

    pub(super) fn create_folder(&mut self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(path) = normalize_folder(raw) else {
            let _ = tx.send(Action::Notify {
                message: "Folder name cannot be empty".to_string(),
                is_error: true,
            });
            return;
        };
        if let Err(err) = self.workspace.ensure_folder_dir(&path) {
            let _ = tx.send(Action::Notify {
                message: err,
                is_error: true,
            });
            return;
        }
        self.ensure_folder(&path);
        self.expand_folder(&path);
        let rows = self.collection_rows();
        if let Some(row_idx) = rows
            .iter()
            .position(|r| matches!(r, CollectionRow::Folder { path: p, .. } if p == &path))
        {
            self.sidebar_state.select(Some(row_idx));
        }
        let _ = tx.send(Action::Notify {
            message: format!("Created folder '{path}'"),
            is_error: false,
        });
    }

    pub(super) fn delete_folder(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let prefix = format!("{path}/");
        let removed_requests: Vec<HttpRequestSpec> = self
            .collections
            .iter()
            .filter(|c| {
                c.folder
                    .as_deref()
                    .is_some_and(|f| f == path || f.starts_with(&prefix))
            })
            .cloned()
            .collect();
        let removed_folders: Vec<String> = self
            .folders
            .iter()
            .filter(|f| f.as_str() == path || f.starts_with(&prefix))
            .cloned()
            .collect();
        let removed_reqs = removed_requests.len();
        self.collections.retain(|c| {
            !c.folder
                .as_deref()
                .is_some_and(|f| f == path || f.starts_with(&prefix))
        });
        self.folders
            .retain(|f| f != path && !f.starts_with(&prefix));
        self.collapsed
            .retain(|f| f != path && !f.starts_with(&prefix));
        self.undo = Some(HttpUndo::DeleteFolder {
            path: path.to_string(),
            requests: removed_requests,
            folders: removed_folders,
        });
        let _ = self.workspace.delete_folder(path);
        self.clamp_sidebar_selection();
        let _ = tx.send(Action::Notify {
            message: format!("Deleted folder '{path}' ({removed_reqs} request(s), Ctrl+Z undo)"),
            is_error: false,
        });
    }

    pub(super) fn delete_request(&mut self, index: usize, tx: &mpsc::UnboundedSender<Action>) {
        let Some(removed) = self.collections.get(index).cloned() else {
            return;
        };
        self.collections.remove(index);
        self.undo = Some(HttpUndo::DeleteRequest {
            index,
            spec: removed.clone(),
        });
        let _ = self
            .workspace
            .delete_request(&removed.folder, &removed.name);
        self.clamp_sidebar_selection();
        let _ = tx.send(Action::Notify {
            message: format!("Deleted '{}' (Ctrl+Z undo)", removed.name),
            is_error: false,
        });
    }

    /// Restore the most recent collection/folder deletion (Ctrl+Z).
    pub(super) fn undo_last(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(op) = self.undo.take() else {
            let _ = tx.send(Action::Notify {
                message: "Nothing to undo".to_string(),
                is_error: true,
            });
            return;
        };
        match op {
            HttpUndo::DeleteRequest { index, spec } => {
                let pos = index.min(self.collections.len());
                self.collections.insert(pos, spec.clone());
                let _ = self.workspace.write_request(&spec);
                self.select_collection_item(pos);
                let _ = tx.send(Action::Notify {
                    message: format!("Restored '{}'", spec.name),
                    is_error: false,
                });
            }
            HttpUndo::DeleteFolder {
                path,
                requests,
                folders,
            } => {
                for folder in folders {
                    if !self.folders.contains(&folder) {
                        self.folders.push(folder);
                    }
                }
                self.folders.sort();
                for spec in requests {
                    if !self
                        .collections
                        .iter()
                        .any(|c| c.name == spec.name && c.folder == spec.folder)
                    {
                        self.collections.push(spec);
                    }
                }
                if let Err(err) = self.workspace.ensure_folder_dir(&path) {
                    let _ = tx.send(Action::Notify {
                        message: err,
                        is_error: true,
                    });
                    return;
                }
                for spec in &self.collections {
                    if spec
                        .folder
                        .as_deref()
                        .is_some_and(|f| f == path || f.starts_with(&format!("{path}/")))
                    {
                        let _ = self.workspace.write_request(spec);
                    }
                }
                self.clamp_sidebar_selection();
                let _ = tx.send(Action::Notify {
                    message: format!("Restored folder '{path}'"),
                    is_error: false,
                });
            }
        }
    }

    /// Restore the persisted UI session: selected collection request and the
    /// last edited method/url.
    pub fn restore_session(
        &mut self,
        collection: Option<&str>,
        method: &str,
        url: &str,
        sidebar_focus: Option<&str>,
        collapsed: &[String],
    ) {
        self.sidebar_tab = match sidebar_focus {
            Some("history") => SidebarTab::History,
            _ => SidebarTab::Collections,
        };
        self.collapsed = collapsed.iter().cloned().collect();
        let mut restored_idx = None;
        if let Some(name) = collection
            && let Some(idx) = self.collections.iter().position(|r| r.name == name)
        {
            restored_idx = Some(idx);
            self.select_collection_item(idx);
        }
        if !url.trim().is_empty() {
            if let Some(m) = HttpMethod::parse(method) {
                self.current.method = m;
            }
            self.current.url = url.to_string();
        } else if let Some(idx) = restored_idx {
            let spec = self.collections[idx].clone();
            self.load_request(spec);
        }
    }

    /// Snapshot the session-relevant HTTP state: (selected collection name,
    /// method, url, sidebar focus, collapsed folders).
    pub fn session_snapshot(
        &self,
    ) -> (Option<String>, String, String, Option<String>, Vec<String>) {
        let collection = if self.sidebar_tab == SidebarTab::Collections {
            match self.selected_row() {
                Some(CollectionRow::Request { index, .. }) => {
                    self.collections.get(index).map(|r| r.name.clone())
                }
                _ => None,
            }
        } else {
            None
        };
        let mut collapsed: Vec<String> = self.collapsed.iter().cloned().collect();
        collapsed.sort();
        (
            collection,
            self.current.method.as_str().to_string(),
            self.current.url.clone(),
            Some(
                match self.sidebar_tab {
                    SidebarTab::Collections => "collections",
                    SidebarTab::History => "history",
                }
                .to_string(),
            ),
            collapsed,
        )
    }

    pub(super) fn send_request(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let Some(cancel) = self.cancel_token.take() {
            cancel.cancel();
        }
        self.sync_body_from_editor();

        self.active_request_id = self.active_request_id.wrapping_add(1);
        let req_id = self.active_request_id;
        self.is_sending = true;
        self.response_error = None;
        self.response_scroll = 0;
        self.response_match_pos = None;

        let cancel = CancellationToken::new();
        self.cancel_token = Some(cancel.clone());

        self.pending_request_spec = Some(self.current.clone());
        let resolved_spec = resolve_spec(&self.current, self.active_env_ref());
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = execute_request(resolved_spec, cancel).await;
            let _ = tx.send(Action::Http(HttpAction::ResponseReceived {
                request_id: req_id,
                result,
            }));
        });
    }

    pub(super) fn jump_response_match(&mut self, forward: bool) {
        let matches = self.response_matches();
        if matches.is_empty() {
            self.response_match_pos = None;
            return;
        }
        let next_pos = if forward {
            match self.response_match_pos {
                Some(pos) if pos < matches.len() => (pos + 1) % matches.len(),
                _ => matches
                    .iter()
                    .position(|&ln| ln as u16 >= self.response_scroll)
                    .unwrap_or(0),
            }
        } else {
            match self.response_match_pos {
                Some(pos) if pos < matches.len() => (pos + matches.len() - 1) % matches.len(),
                _ => matches
                    .iter()
                    .rposition(|&ln| ln as u16 <= self.response_scroll)
                    .unwrap_or(matches.len() - 1),
            }
        };
        self.response_match_pos = Some(next_pos);
        self.response_scroll = matches[next_pos] as u16;
    }

    pub(super) fn reset_response_search(&mut self) {
        self.response_search.clear();
        self.response_match_pos = None;
    }

    pub(super) fn suggested_response_filename(&self) -> String {
        let name: String = self
            .current
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let base = name.trim_matches('_');
        let base = if base.is_empty() { "response" } else { base };
        let content_type = self
            .response
            .as_ref()
            .and_then(|r| {
                r.headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            })
            .map(|(_, v)| v.to_lowercase())
            .unwrap_or_default();
        let ext = if content_type.contains("json") {
            "json"
        } else if content_type.contains("xml") {
            "xml"
        } else if content_type.contains("html") {
            "html"
        } else if content_type.contains("image/png") {
            "png"
        } else if content_type.contains("image/jpeg") {
            "jpg"
        } else {
            "txt"
        };
        format!("{base}.{ext}")
    }

    pub(super) fn save_response_to_file(&self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(resp) = &self.response else {
            let _ = tx.send(Action::Notify {
                message: "No response to save".to_string(),
                is_error: true,
            });
            return;
        };
        let path = raw.trim();
        if path.is_empty() {
            return;
        }
        let expanded = crate::modules::http::workspace::expand_work_dir(path);
        match std::fs::write(&expanded, &resp.raw_bytes) {
            Ok(()) => {
                let _ = tx.send(Action::Notify {
                    message: format!(
                        "Saved response to {} ({} bytes)",
                        expanded.display(),
                        resp.size_bytes
                    ),
                    is_error: false,
                });
            }
            Err(e) => {
                let _ = tx.send(Action::Notify {
                    message: format!("Write failed: {e}"),
                    is_error: true,
                });
            }
        }
    }

    pub(super) fn save_current_to_collection(
        &mut self,
        name: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.sync_body_from_editor();
        if !name.trim().is_empty() {
            self.current.name = name.trim().to_string();
        } else if self.current.name.trim().is_empty() {
            self.current.name = format!("{} {}", self.current.method.as_str(), self.current.url);
        }

        let target_folder = self.selected_folder();
        self.current.folder = target_folder.clone();
        let saved_idx = if let Some(idx) = self
            .collections
            .iter()
            .position(|c| c.name == self.current.name && c.folder == target_folder)
        {
            self.collections[idx] = self.current.clone();
            idx
        } else {
            self.collections.push(self.current.clone());
            self.collections.len() - 1
        };

        if let Err(err) = self.workspace.write_request(&self.current) {
            let _ = tx.send(Action::Notify {
                message: err,
                is_error: true,
            });
            return;
        }
        self.select_collection_item(saved_idx);
        let _ = tx.send(Action::Notify {
            message: format!("Saved '{}'", self.current.name),
            is_error: false,
        });
    }
}
