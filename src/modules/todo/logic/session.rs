use super::super::*;

impl TodoModule {
    pub fn new() -> Self {
        let mut module = Self::with_store(load_store(), store_path());
        // Archive anything that finished more than a week ago while the app was closed.
        module.auto_archive_stale(None);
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
        if let Some(name) = collection {
            let entries = self.sidebar_entries();
            if let Some(pos) = entries.iter().position(|e| e.key() == name) {
                self.sidebar_selected = pos;
                self.sync_board_to_visible();
            }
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
            space_pending: false,
            filter: String::new(),
            tag_filter: None,
            drag: None,
            last_area: Rect::default(),
            modal: TodoModal::None,
            sidebar_state: ListState::default(),
            list_state: ListState::default(),
            last_archive_check: Instant::now(),
            last_reminder_check: Instant::now(),
            system_notify,
            undo: None,
        };
        module.sync_board_to_visible();
        module
    }
}
