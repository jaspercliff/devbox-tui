use super::super::*;

impl TodoModule {
    pub fn new() -> Self {
        let (store, warning, read_only) = load_store_checked();
        let mut module = Self::with_store(store, store_path());
        module.load_warning = warning;
        module.read_only = read_only;
        if read_only {
            return module;
        }
        // Link the active Git repository to a dedicated Todo collection.
        module.ensure_repo_collection();
        module.refresh_current_branch();
        // Catch up on the weekly archive if Monday 00:00 passed while the app was closed.
        module.auto_archive_weekly(None);
        // Deliver reminders that came due while the app was closed.
        module.check_reminders(None);
        module
    }

    /// Restore sidebar collection, focus and board/list selection from a session.
    pub fn restore_session(
        &mut self,
        collection: Option<&str>,
        focus: Option<&str>,
        column: Option<&str>,
        list_selected: usize,
        board_selected: usize,
    ) {
        let entries = self.sidebar_entries();
        // Opening the app inside a Git worktree always defaults to that
        // repository's own collection; the saved entry is only used outside a
        // repository. Other repositories stay listed so they can be switched to.
        let repo_default = self.repo_collection.as_deref().and_then(|name| {
            entries
                .iter()
                .position(|e| matches!(e, SidebarEntry::RepoCollection(n) if n == name))
        });
        let restored = collection.and_then(|name| entries.iter().position(|e| e.key() == name));
        if let Some(pos) = repo_default.or(restored) {
            self.sidebar_selected = pos;
            self.sync_board_to_visible();
        }
        if let Some(col) = column.and_then(TodoColumn::from_key) {
            self.board_column = col;
        }
        self.list_selected = list_selected;
        self.board_selected = board_selected;
        self.focus = match focus {
            Some("sidebar") => TodoFocus::Sidebar,
            _ => TodoFocus::List,
        };
        self.clamp_selections();
    }

    /// Restore the persisted title / tag filters (filter state survives restarts).
    pub fn restore_filters(&mut self, filter: Option<&str>, tag_filter: Option<&str>) {
        self.filter = filter.unwrap_or_default().to_string();
        self.tag_filter = tag_filter.map(str::to_string);
    }

    pub fn filter_snapshot(&self) -> (Option<String>, Option<String>) {
        (
            (!self.filter.is_empty()).then(|| self.filter.clone()),
            self.tag_filter.clone(),
        )
    }

    pub fn session_snapshot(
        &self,
    ) -> (Option<String>, Option<String>, Option<String>, usize, usize) {
        (
            Some(self.current_entry().key()),
            Some(self.focus.key().to_string()),
            Some(self.board_column.key().to_string()),
            self.list_selected,
            self.board_selected,
        )
    }

    pub(crate) fn with_store(store: TodoStore, path: Option<PathBuf>) -> Self {
        let system_notify = path.is_some();
        let mut module = Self {
            store,
            path,
            focus: TodoFocus::List,
            sidebar_selected: 0,
            list_selected: 0,
            board_column: TodoColumn::Todo,
            board_selected: 0,
            board_sort: BoardSort::default(),
            selected_subtask: None,
            board_scroll_col: TodoColumn::Todo,
            board_scroll_offset: 0,
            pending_g: false,
            filter: String::new(),
            tag_filter: None,
            archive_time_filter: ArchiveTimeFilter::default(),
            archive_collection_filter: None,
            drag: None,
            last_area: Rect::default(),
            modal: TodoModal::None,
            sidebar_state: ListState::default(),
            list_state: ListState::default(),
            last_archive_check: Instant::now(),
            last_reminder_check: Instant::now(),
            system_notify,
            undo: Vec::new(),
            undo_sizes: Vec::new(),
            undo_bytes: 0,
            multi_selected: Vec::new(),
            multi_anchor: None,
            collapsed_todos: Vec::new(),
            collapsed_repos: Default::default(),
            subtask_drag: None,
            collection_drag: None,
            sidebar_hit_rows: Vec::new(),
            repo_collection: None,
            current_branch: None,
            last_branch_check: Instant::now(),
            load_warning: None,
            read_only: false,
            save_error: None,
            persist_dirty: false,
            persist_since: None,
            missed_reminders: Vec::new(),
            last_notified_ids: Vec::new(),
            ai_pending: false,
            ai_request_seq: 0,
        };
        module.sync_board_to_visible();
        module
    }
}
