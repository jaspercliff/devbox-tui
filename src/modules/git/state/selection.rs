use super::*;

impl GitModule {
    /// Rebuild the visible Files rows after a snapshot/grouping/collapse change.
    pub(crate) fn rebuild_file_rows(&mut self) {
        self.file_rows =
            build_status_file_rows(&self.files, self.file_group_dirs, &self.collapsed_dirs);
    }

    /// Rebuild the grouped Branches rows after a snapshot/filter change,
    /// keeping the previously selected branch when it is still visible.
    pub(crate) fn rebuild_branch_rows(&mut self) {
        let selected_name = self.selected_branch().map(|b| b.name);
        self.branch_rows = build_branch_rows(&self.branches, &self.branch_filter);
        let target = selected_name.and_then(|name| self.branch_row_for(&name));
        match target.or_else(|| self.first_branch_row()) {
            Some(row) => self.branch_state.select(Some(row)),
            None => self.branch_state.select(None),
        }
    }

    pub(super) fn branch_row_for(&self, name: &str) -> Option<usize> {
        self.branch_rows.iter().position(|row| match row {
            BranchRow::Item(idx) => self.branches.get(*idx).is_some_and(|b| b.name == name),
            BranchRow::Section(..) => false,
        })
    }

    pub(super) fn first_branch_row(&self) -> Option<usize> {
        self.branch_rows
            .iter()
            .position(|row| matches!(row, BranchRow::Item(_)))
    }

    /// Select a branch row by name, falling back to the first selectable row.
    pub(crate) fn choose_branch(&mut self, name: &str) {
        let row = self
            .branch_row_for(name)
            .or_else(|| self.first_branch_row());
        self.branch_state.select(row);
    }

    /// Branch item under the Branches selection (section rows yield None).
    pub(crate) fn selected_branch(&self) -> Option<GitBranchItem> {
        let row = self.branch_state.selected()?;
        if self.branch_rows.is_empty() {
            return self.branches.get(row).cloned();
        }
        match self.branch_rows.get(row) {
            Some(BranchRow::Item(idx)) => self.branches.get(*idx).cloned(),
            _ => None,
        }
    }

    /// Bottom pane of the stacked sidebar: Log is always shown there except
    /// while Stashes / Worktrees temporarily replace it.
    pub(crate) fn sidebar_extra_tab(&self) -> GitSubTab {
        match self.sub_tab {
            GitSubTab::Stashes | GitSubTab::Worktrees => self.sub_tab,
            GitSubTab::Files | GitSubTab::Branches | GitSubTab::Log => GitSubTab::Log,
        }
    }

    /// Switch the active sub-tab and remember the secondary slot when relevant.
    pub(crate) fn set_sub_tab(&mut self, tab: GitSubTab) {
        self.sub_tab = tab;
        if tab.is_secondary() {
            self.extra_sub_tab = tab;
        }
    }

    /// Restore the directory view state from the persisted session.
    pub fn restore_tree(&mut self, grouped: bool, collapsed: Vec<String>) {
        self.file_group_dirs = grouped;
        self.collapsed_dirs = collapsed;
        self.rebuild_file_rows();
    }

    pub fn session_tree_snapshot(&self) -> (bool, Vec<String>) {
        (self.file_group_dirs, self.collapsed_dirs.clone())
    }

    /// Toggle between the flat list and the directory-grouped list.
    pub fn toggle_file_grouping(&mut self) -> bool {
        self.file_group_dirs = !self.file_group_dirs;
        let selected_file = self.selected_file_index();
        self.rebuild_file_rows();
        let row = selected_file
            .and_then(|idx| row_for_file(&self.file_rows, idx))
            .or_else(|| self.file_rows.iter().position(|r| r.file_index().is_some()));
        self.file_state.select(row);
        self.file_group_dirs
    }

    /// Toggle a directory row's collapsed state, keeping selection stable.
    pub fn toggle_dir(&mut self, path: &str) {
        if let Some(pos) = self.collapsed_dirs.iter().position(|p| p == path) {
            self.collapsed_dirs.remove(pos);
        } else {
            self.collapsed_dirs.push(path.to_string());
        }
        let previous = self.selected_file_index();
        self.rebuild_file_rows();
        let row = previous
            .and_then(|idx| row_for_file(&self.file_rows, idx))
            .or_else(|| {
                self.file_rows.iter().position(|r| match r {
                    FileRow::Dir { path: p, .. } => p == path,
                    FileRow::File { .. } | FileRow::Section { .. } => false,
                })
            });
        self.file_state.select(row);
    }

    /// Index into `files` for the currently selected list row.
    pub(crate) fn selected_file_index(&self) -> Option<usize> {
        if self.file_rows.is_empty() {
            return self.file_state.selected();
        }
        self.file_state
            .selected()
            .and_then(|row| self.file_rows.get(row))
            .and_then(FileRow::file_index)
    }

    pub(crate) fn selected_file(&self) -> Option<GitStatusItem> {
        self.selected_file_index()
            .and_then(|idx| self.files.get(idx))
            .cloned()
    }

    /// Path of the selected directory row, if any.
    pub(crate) fn selected_dir(&self) -> Option<String> {
        match self
            .file_state
            .selected()
            .and_then(|r| self.file_rows.get(r))
        {
            Some(FileRow::Dir { path, .. }) => Some(path.clone()),
            _ => None,
        }
    }

    /// Whether the currently selected row lives under the Staged changes
    /// section (directory rows appear once per section).
    pub(crate) fn selected_row_in_staged_section(&self) -> bool {
        let Some(row) = self.file_state.selected() else {
            return false;
        };
        let end = row.min(self.file_rows.len().saturating_sub(1));
        self.file_rows[..=end].iter().rev().find_map(|r| match r {
            FileRow::Section { label } => Some(*label == LABEL_STAGED_CHANGES),
            _ => None,
        }) == Some(true)
    }

    /// Pattern for `i` (add to .gitignore): directory rows keep their trailing
    /// slash, file rows use the repository-relative path.
    pub(crate) fn selected_gitignore_path(&self) -> Option<String> {
        self.selected_dir()
            .or_else(|| self.selected_file().map(|f| f.path))
    }

    /// List row index for a given file index (used when restoring selection).
    pub(super) fn row_for(&self, file_index: usize) -> Option<usize> {
        if self.file_rows.is_empty() {
            return Some(file_index);
        }
        row_for_file(&self.file_rows, file_index)
    }

    pub fn next_detail_page(&mut self) {
        if self.detail_page + 1 < self.detail_pages {
            self.detail_page += 1;
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.invalidate_compare_cache();
        }
    }

    pub fn prev_detail_page(&mut self) {
        if self.detail_page > 0 {
            self.detail_page -= 1;
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.invalidate_compare_cache();
        }
    }

    pub fn scroll_detail_horizontal(&mut self, delta: isize) {
        let next = (self.detail_horizontal_scroll as isize)
            .saturating_add(delta)
            .max(0);
        self.detail_horizontal_scroll = next.min(u16::MAX as isize) as u16;
        self.clamp_detail_scrolls();
    }

    pub fn scroll_detail_vertical(&mut self, delta: isize) {
        let next = (self.detail_scroll as isize).saturating_add(delta).max(0);
        self.detail_scroll = next.min(u16::MAX as isize) as u16;
        self.clamp_detail_scrolls();
    }

    /// Focus the Files view and select the given changed file path (if present).
    pub fn select_file(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(pos) = self.files.iter().position(|f| f.path == path) else {
            return;
        };
        self.set_sub_tab(GitSubTab::Files);
        self.focus = GitFocus::List;
        let row = self.row_for(pos);
        self.file_state.select(row);
        self.load_selected_detail(tx);
    }

    /// Focus the Branches view and select the given branch (if present).
    pub fn select_branch(&mut self, name: &str) {
        if !self.branches.iter().any(|b| b.name == name) {
            return;
        }
        self.set_sub_tab(GitSubTab::Branches);
        self.focus = GitFocus::List;
        self.branch_rows = build_branch_rows(&self.branches, &self.branch_filter);
        self.choose_branch(name);
    }

    pub fn restore_session(&mut self, sub_tab: Option<&str>, focus: Option<&str>) {
        if sub_tab == Some(LEGACY_TAB_KEY_GRAPH) {
            self.sub_tab = GitSubTab::Log;
            self.log_mode = GitLogMode::Graph;
            self.extra_sub_tab = GitSubTab::Log;
        } else if let Some(tab) = sub_tab.and_then(GitSubTab::from_key) {
            self.sub_tab = tab;
            if tab.is_secondary() {
                self.extra_sub_tab = tab;
            }
        }
        // The inline commit box is intentionally not restored as the active
        // focus: an empty editor capturing keys on startup would trap input.
        self.focus = match focus {
            Some(FOCUS_KEY_DETAIL) => GitFocus::Detail,
            _ => GitFocus::List,
        };
    }

    pub fn restore_session_snapshot(&mut self, snapshot: &GitSessionSnapshot) {
        let legacy_graph = snapshot.sub_tab == LEGACY_TAB_KEY_GRAPH
            || snapshot.extra_sub_tab == LEGACY_TAB_KEY_GRAPH;
        self.restore_session(
            (!snapshot.sub_tab.is_empty()).then_some(snapshot.sub_tab.as_str()),
            (!snapshot.focus.is_empty()).then_some(snapshot.focus.as_str()),
        );
        self.restore_session_extras(snapshot);
        self.log_mode = if legacy_graph || snapshot.log_graph {
            GitLogMode::Graph
        } else {
            GitLogMode::List
        };
    }

    /// Restore sidebar selections and detail scroll offsets from the session.
    pub fn restore_session_extras(&mut self, snapshot: &GitSessionSnapshot) {
        if snapshot.extra_sub_tab == LEGACY_TAB_KEY_GRAPH {
            self.extra_sub_tab = GitSubTab::Log;
        } else if let Some(tab) = GitSubTab::from_key(&snapshot.extra_sub_tab)
            && tab.is_secondary()
        {
            self.extra_sub_tab = tab;
        }
        // Sessions saved before Log/Graph merged stored six selections; drop
        // the standalone Graph slot so Stashes/Worktrees realign.
        let mut selections: Vec<usize> = snapshot.selections.clone();
        if selections.len() == LEGACY_GIT_SELECTIONS_LEN {
            selections.remove(LEGACY_GIT_SELECTIONS_LOG_GRAPH_INDEX);
        }
        let states: [&mut ListState; 5] = [
            &mut self.file_state,
            &mut self.branch_state,
            &mut self.commit_state,
            &mut self.stash_state,
            &mut self.worktree_state,
        ];
        for (state, &selected) in states.into_iter().zip(selections.iter()) {
            state.select(Some(selected));
        }
        self.detail_scroll = snapshot.detail_scroll;
        self.detail_horizontal_scroll = snapshot.detail_horizontal_scroll;
        self.detail_page = snapshot.detail_page;
    }

    pub fn session_snapshot(&self) -> GitSessionSnapshot {
        let states: [&ListState; 5] = [
            &self.file_state,
            &self.branch_state,
            &self.commit_state,
            &self.stash_state,
            &self.worktree_state,
        ];
        GitSessionSnapshot {
            sub_tab: self.sub_tab.key().to_string(),
            focus: self.focus.key().to_string(),
            extra_sub_tab: self.extra_sub_tab.key().to_string(),
            log_graph: self.log_mode.is_graph(),
            selections: states.iter().map(|s| s.selected().unwrap_or(0)).collect(),
            detail_scroll: self.detail_scroll,
            detail_horizontal_scroll: self.detail_horizontal_scroll,
            detail_page: self.detail_page,
        }
    }

    pub fn restore_repos(&mut self, repos: Vec<String>) {
        self.registered_repos = repos;
    }

    pub fn register_repo(&mut self, path: String) {
        if !path.is_empty() && !self.registered_repos.contains(&path) {
            self.registered_repos.push(path);
        }
    }

    pub(crate) fn refresh(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let snap_tx = tx.clone();
        tokio::spawn(async move {
            let res = load_snapshot().await;
            let _ = snap_tx.send(Action::Git(GitAction::SnapshotLoaded(res)));
        });
        let helpers_tx = tx.clone();
        tokio::spawn(async move {
            let messages = load_commit_history(COMMIT_HISTORY_LIMIT).await;
            let template = load_commit_template().await;
            let _ = helpers_tx.send(Action::Git(GitAction::CommitHelpersLoaded {
                messages,
                template,
            }));
        });
        self.spawn_repo_statuses(tx);
    }

    /// Load branch / ahead-behind / dirty status of every registered repo.
    pub(crate) fn spawn_repo_statuses(&self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let repos = self.registered_repos.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let statuses = load_repo_statuses(&repos).await;
            let _ = tx.send(Action::Git(GitAction::RepoStatusesLoaded(statuses)));
        });
    }

    pub(crate) fn diff_options(&self) -> DiffOptions {
        DiffOptions {
            ignore_ws: self.ignore_ws,
            context: if self.expanded_context {
                DIFF_CONTEXT_EXPANDED
            } else {
                DIFF_CONTEXT_DEFAULT
            },
        }
    }

    pub(crate) fn selected_stash(&self) -> Option<GitStashItem> {
        self.stash_state
            .selected()
            .and_then(|idx| self.stashes.get(idx))
            .cloned()
    }

    pub(crate) fn reset_stash_files(&mut self, index: usize) {
        self.stash_files.clear();
        self.stash_file_state = ListState::default();
        self.stash_files_index = Some(index);
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.set_detail_text(MSG_STASH_FILES_LOADING.to_string());
    }

    pub(crate) fn apply_stash_files(
        &mut self,
        index: usize,
        files: Vec<CommitFileItem>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.sub_tab != GitSubTab::Stashes
            || self.selected_stash().map(|s| s.index) != Some(index)
        {
            return;
        }
        let empty = files.is_empty();
        self.stash_files = files;
        self.stash_files_index = Some(index);
        self.stash_file_state = ListState::default();
        if empty {
            let tx = tx.clone();
            tokio::spawn(async move {
                let res = stash_show(index).await;
                let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
            });
            return;
        }
        self.stash_file_state.select(Some(0));
        self.select_stash_file(0);
    }

    /// Show the patch of one changed file inside the selected stash.
    pub(crate) fn select_stash_file(&mut self, idx: usize) {
        let Some(file) = self.stash_files.get(idx) else {
            return;
        };
        self.stash_file_state.select(Some(idx));
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.set_detail_text(file.patch.clone());
    }

    pub(crate) fn move_stash_file(&mut self, delta: isize) {
        if self.stash_files.is_empty() {
            return;
        }
        let cur = self.stash_file_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, self.stash_files.len() as isize - 1) as usize;
        if next as isize != cur {
            self.select_stash_file(next);
        }
    }

    /// Selected changed-file path of the selected stash.
    pub(crate) fn selected_stash_file(&self) -> Option<String> {
        self.stash_file_state
            .selected()
            .and_then(|idx| self.stash_files.get(idx))
            .map(|f| f.path.clone())
    }

    /// Load blame for the current file when inline blame is enabled.
    pub(crate) fn load_inline_blame(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let changed = self.inline_blame_path != path;
        self.inline_blame_path = path.to_string();
        if changed {
            self.inline_blame_lines.clear();
        }
        if !self.inline_blame || tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let path = path.to_string();
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = crate::modules::git::client::load_blame(&path).await;
            let _ = tx.send(Action::Git(GitAction::InlineBlameLoaded {
                path,
                result: res,
            }));
        });
    }

    /// Line number (new side when possible) under the diff scroll position.
    pub(crate) fn inline_blame_line_no(&self) -> Option<usize> {
        if !self.inline_blame {
            return None;
        }
        let page_start = if self.detail_pages > 1 {
            self.detail_page * self.detail_page_size as usize
        } else {
            0
        };
        let row = page_start + self.detail_scroll as usize;
        if !self.compare_rows.is_empty() {
            let row = self.compare_rows.get(row)?;
            row.new_no.or(row.old_no)
        } else {
            None
        }
    }
}
