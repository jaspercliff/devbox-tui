use super::*;

impl GitModule {
    pub(crate) fn load_selected_detail(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        // Reloading the conflict view that is already on screen (snapshot
        // refresh, `:refresh`, `r`) must not drop the user's in-progress Final
        // Result edits or flip the pane to the plain diff comparison.
        let keep_conflict = self.sub_tab == GitSubTab::Files
            && self
                .selected_file()
                .filter(|item| item.is_conflicted())
                .is_some_and(|item| self.conflict_view_for(&item.path));
        if !keep_conflict {
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.detail_page = 0;
            self.clear_conflict_sides();
        }
        match self.sub_tab {
            GitSubTab::Files => {
                let Some(item) = self.selected_file() else {
                    self.set_detail_text(if self.selected_dir().is_some() {
                        LABEL_DIR_DETAIL_HINT.to_string()
                    } else {
                        MSG_CLEAN_TREE.to_string()
                    });
                    self.file_view = GitFileView::Diff;
                    return;
                };
                self.file_view = GitFileView::Diff;
                let path = item.path.clone();
                self.load_inline_blame(&path, tx);
                if item.is_conflicted() {
                    let conflict_tx = tx.clone();
                    tokio::spawn(async move {
                        let res = load_conflict_sides(&path).await;
                        let _ = conflict_tx.send(Action::Git(GitAction::ConflictSidesLoaded {
                            path,
                            result: res,
                        }));
                    });
                }
                let opts = self.diff_options();
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res =
                        load_file_diff(&item.path, item.is_staged(), item.is_untracked(), &opts)
                            .await;
                    let _ = tx.send(Action::Git(GitAction::DetailLoaded(res)));
                });
            }
            GitSubTab::Branches => {
                if let Some(b) = self.selected_branch() {
                    let mut info = format!(
                        "{LABEL_BRANCH_NAME}{}\n{LABEL_BRANCH_CURRENT}{}",
                        b.name, b.is_current
                    );
                    if !b.upstream.is_empty() {
                        info.push_str(&format!(
                            "\nUpstream: {} {}{} {}{}",
                            b.upstream, BRANCH_AHEAD_MARK, b.ahead, BRANCH_BEHIND_MARK, b.behind
                        ));
                        if b.gone {
                            info.push_str(&format!(" ({BRANCH_GONE_LABEL})"));
                        }
                    }
                    if b.kind == BranchKind::Remote
                        && let Some(remote) = remote_for_branch(&self.remotes, &b.name)
                    {
                        info.push_str(&format!(
                            "\n{LABEL_BRANCH_REMOTE}{}\n{LABEL_BRANCH_URL}{}\n{LABEL_BRANCH_PROTOCOL}{}",
                            remote.name,
                            remote.url,
                            remote_protocol_label(&remote.url)
                        ));
                        if let Some(push_url) = &remote.push_url {
                            info.push_str(&format!("\n{LABEL_BRANCH_PUSH_URL}{push_url}"));
                        }
                    }
                    info.push_str("\n\n");
                    info.push_str(HINT_BRANCH_CHECKOUT);
                    self.set_detail_text(info);
                } else if self.branches.is_empty() {
                    self.set_detail_text(String::new());
                }
            }
            GitSubTab::Log => {
                let Some(hash) = self.selected_commit_hash() else {
                    self.reset_commit_detail();
                    return;
                };
                if self.commit_detail_hash.as_deref() != Some(hash.as_str()) {
                    // New commit: drop the previous commit's files while loading.
                    self.reset_commit_detail();
                }
                self.commit_loading = true;
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = load_commit_show(&hash).await;
                    let _ = tx.send(Action::Git(GitAction::CommitDetailLoaded {
                        hash,
                        result: res,
                    }));
                });
            }
            GitSubTab::Stashes => {
                let Some(s) = self.selected_stash() else {
                    self.stash_files.clear();
                    self.stash_files_index = None;
                    self.set_detail_text(MSG_NO_STASHES.to_string());
                    return;
                };
                if self.stash_files_index == Some(s.index) && !self.stash_files.is_empty() {
                    let idx = self.stash_file_state.selected().unwrap_or(0);
                    self.select_stash_file(idx);
                    return;
                }
                self.reset_stash_files(s.index);
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = load_stash_files(s.index).await;
                    let _ = tx.send(Action::Git(GitAction::StashFilesLoaded {
                        index: s.index,
                        result: res,
                    }));
                });
            }
            GitSubTab::Worktrees => {
                if let Some(idx) = self.worktree_state.selected()
                    && let Some(w) = self.worktrees.get(idx)
                {
                    self.set_detail_text(
                        INFO_WORKTREE
                            .replace(PH_PATH, &w.path)
                            .replace(PH_BRANCH, &w.branch)
                            .replace(PH_HEAD, &w.head),
                    );
                } else {
                    self.set_detail_text(MSG_NO_WORKTREES.to_string());
                }
            }
        }
    }

    pub(crate) fn selected_commit_hash(&self) -> Option<String> {
        if self.sub_tab != GitSubTab::Log {
            return None;
        }
        match self.log_mode {
            GitLogMode::List => self
                .commit_state
                .selected()
                .and_then(|i| self.commits.get(i))
                .map(|c| c.hash.clone()),
            GitLogMode::Graph => self
                .graph_state
                .selected()
                .and_then(|i| self.graph.get(i))
                .map(|r| r.hash.clone()),
        }
    }

    pub(crate) fn current_list_len(&self) -> usize {
        match self.sub_tab {
            GitSubTab::Files => {
                if self.file_rows.is_empty() {
                    self.files.len()
                } else {
                    self.file_rows.len()
                }
            }
            GitSubTab::Branches => self.branch_rows.len(),
            GitSubTab::Log => match self.log_mode {
                GitLogMode::List => self.commits.len(),
                GitLogMode::Graph => self.graph.len(),
            },
            GitSubTab::Stashes => self.stashes.len(),
            GitSubTab::Worktrees => self.worktrees.len(),
        }
    }

    pub(crate) fn current_list_state_mut(&mut self) -> &mut ListState {
        match self.sub_tab {
            GitSubTab::Files => &mut self.file_state,
            GitSubTab::Branches => &mut self.branch_state,
            GitSubTab::Log => match self.log_mode {
                GitLogMode::List => &mut self.commit_state,
                GitLogMode::Graph => &mut self.graph_state,
            },
            GitSubTab::Stashes => &mut self.stash_state,
            GitSubTab::Worktrees => &mut self.worktree_state,
        }
    }

    /// Clear the commit changed-files state and detail text.
    pub(crate) fn reset_commit_detail(&mut self) {
        self.commit_files.clear();
        self.commit_file_state = ListState::default();
        self.commit_files_hscroll = 0;
        self.commit_detail_hash = None;
        self.commit_meta = None;
        self.commit_loading = false;
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.set_detail_text(String::new());
    }

    /// Apply a loaded `git show` result for the still-selected Log commit,
    /// preserving the selected changed file across refreshes when possible.
    pub(crate) fn apply_commit_detail(&mut self, hash: String, detail: CommitDetail) {
        let same_commit = self.commit_detail_hash.as_deref() == Some(hash.as_str());
        let previous_path = if same_commit {
            self.commit_file_state
                .selected()
                .and_then(|idx| self.commit_files.get(idx))
                .map(|f| f.path.clone())
        } else {
            None
        };
        self.commit_detail_hash = Some(hash);
        self.commit_loading = false;
        self.commit_meta = (!detail.meta.hash.is_empty()).then_some(detail.meta);
        self.commit_files = detail.files;
        self.commit_file_state = ListState::default();
        if !same_commit {
            self.commit_files_hscroll = 0;
        }
        if self.commit_files.is_empty() {
            self.set_detail_text(String::new());
            return;
        }
        let selected = previous_path
            .and_then(|path| self.commit_files.iter().position(|f| f.path == path))
            .unwrap_or(0);
        self.commit_file_state.select(Some(selected));
        let patch = self.commit_files[selected].patch.clone();
        if !same_commit {
            self.detail_scroll = 0;
            self.detail_horizontal_scroll = 0;
            self.detail_page = 0;
            self.commit_files_hscroll = 0;
        }
        self.set_detail_text(patch);
    }

    /// Select a changed file of the current commit and show its diff.
    pub(crate) fn select_commit_file(&mut self, idx: usize) {
        if idx >= self.commit_files.len() {
            return;
        }
        let changed = self.commit_file_state.selected() != Some(idx);
        self.commit_file_state.select(Some(idx));
        if !changed && !self.detail_text.is_empty() {
            return;
        }
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        let patch = self.commit_files[idx].patch.clone();
        self.set_detail_text(patch);
    }

    /// Move the changed-file selection in the Log detail pane.
    pub(crate) fn move_commit_file(&mut self, delta: isize) {
        if self.commit_files.is_empty() {
            return;
        }
        let cur = self.commit_file_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, self.commit_files.len() as isize - 1) as usize;
        if next as isize != cur {
            self.select_commit_file(next);
        }
    }

    /// Toggle the merged Log view between flat commit list and graph layout,
    /// keeping the same commit selected when it exists in both lists.
    pub(crate) fn toggle_log_mode(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab != GitSubTab::Log {
            return;
        }
        let current_hash = self.selected_commit_hash();
        self.log_mode = self.log_mode.toggled();
        let len = self.current_list_len();
        let index = current_hash
            .as_ref()
            .and_then(|hash| self.commit_index_for_hash(hash))
            .unwrap_or(0)
            .min(len.saturating_sub(1));
        if len == 0 {
            self.current_list_state_mut().select(None);
        } else {
            self.current_list_state_mut().select(Some(index));
        }
        if self.selected_commit_hash() != current_hash || self.commit_detail_hash.is_none() {
            self.load_selected_detail(tx);
        }
        let _ = tx.send(Action::Notify {
            message: if self.log_mode.is_graph() {
                MSG_LOG_MODE_GRAPH.to_string()
            } else {
                MSG_LOG_MODE_LIST.to_string()
            },
            is_error: false,
        });
    }

    pub(super) fn commit_index_for_hash(&self, hash: &str) -> Option<usize> {
        match self.log_mode {
            GitLogMode::List => self.commits.iter().position(|c| c.hash == hash),
            GitLogMode::Graph => self.graph.iter().position(|r| r.hash == hash),
        }
    }

    /// Whether the row at `index` can hold the list selection (Files / Branches
    /// section headers are skipped by j/k and gg/G navigation).
    pub(crate) fn row_selectable(&self, index: usize) -> bool {
        match self.sub_tab {
            GitSubTab::Files if !self.file_rows.is_empty() => {
                self.file_rows.get(index).is_none_or(FileRow::is_selectable)
            }
            GitSubTab::Branches if !self.branch_rows.is_empty() => {
                matches!(self.branch_rows.get(index), Some(BranchRow::Item(_)))
            }
            _ => true,
        }
    }

    pub(super) fn step_selectable(&self, start: usize, delta: isize) -> usize {
        let len = self.current_list_len();
        if len == 0 {
            return 0;
        }
        let start = start.min(len - 1);
        if delta == 0 {
            return start;
        }
        let dir = delta.signum();
        let target = (start as isize + delta).clamp(0, len as isize - 1) as usize;
        if self.row_selectable(target) {
            return target;
        }
        // The clamped target is a section header: continue past it in the
        // movement direction, then fall back toward the start (gg / G at a
        // leading or trailing header).
        let mut idx = target as isize + dir;
        while idx >= 0 && idx < len as isize {
            if self.row_selectable(idx as usize) {
                return idx as usize;
            }
            idx += dir;
        }
        let mut idx = target as isize - dir;
        while idx >= 0 && idx < len as isize {
            if self.row_selectable(idx as usize) {
                return idx as usize;
            }
            if idx == start as isize {
                break;
            }
            idx -= dir;
        }
        if self.row_selectable(start) {
            return start;
        }
        (0..len)
            .find(|&index| self.row_selectable(index))
            .unwrap_or(start)
    }

    pub(crate) fn move_selection(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        let len = self.current_list_len();
        if len == 0 {
            self.current_list_state_mut().select(None);
            return;
        }
        let cur = self.current_list_state_mut().selected().unwrap_or(0);
        let next = self.step_selectable(cur, delta);
        self.current_list_state_mut().select(Some(next));
        self.load_selected_detail(tx);
        self.maybe_load_more_log(tx);
    }

    /// Grow the Log window when the last loaded commit becomes selected.
    pub(crate) fn maybe_load_more_log(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.sub_tab != GitSubTab::Log
            || self.log_loading
            || self.log_limit >= LOG_LIMIT_MAX
            || tokio::runtime::Handle::try_current().is_err()
        {
            return;
        }
        let len = self.current_list_len();
        let selected = self.current_list_state_mut().selected();
        if len == 0 || selected != Some(len - 1) || len < self.log_limit {
            return;
        }
        self.log_limit = (self.log_limit + LOG_LIMIT_STEP).min(LOG_LIMIT_MAX);
        self.reload_log(tx);
    }

    /// Reload the Log list with the current scope, filter and limit.
    pub(crate) fn reload_log(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        self.log_request_seq = self.log_request_seq.wrapping_add(1);
        self.log_loading = true;
        if !self.log_scope.uses_graph() {
            self.log_mode = GitLogMode::List;
        }
        let seq = self.log_request_seq;
        let limit = self.log_limit;
        let scope = self.log_scope.clone();
        let side = self.log_ref_side;
        let grep = self.log_filter.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = load_log(limit, &scope, side, &grep).await;
            let _ = tx.send(Action::Git(GitAction::LogLoaded { seq, result }));
        });
    }

    /// Replace the Log lists with a fresh scoped result, keeping selection.
    pub(crate) fn apply_log_data(
        &mut self,
        data: crate::modules::git::client::LogData,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let prev_hash = self.selected_commit_hash();
        self.log_loading = false;
        self.commits = data.commits;
        self.graph = data.graph;
        for (state, len) in [
            (&mut self.commit_state, self.commits.len()),
            (&mut self.graph_state, self.graph.len()),
        ] {
            if len == 0 {
                state.select(None);
            } else {
                let sel = state.selected().unwrap_or(0).min(len - 1);
                state.select(Some(sel));
            }
        }
        if let Some(hash) = prev_hash
            && let Some(idx) = self.commit_index_for_hash(&hash)
        {
            self.current_list_state_mut().select(Some(idx));
        }
        self.load_selected_detail(tx);
    }

    pub(crate) fn apply_snapshot(&mut self, snap: GitSnapshot, tx: &mpsc::UnboundedSender<Action>) {
        self.is_repo = true;
        self.repo_error = None;
        self.repo_name = snap.repo_name;
        self.branch = snap.branch;

        let prev_file = self.selected_file().map(|f| f.path);
        self.files = snap.files;
        self.rebuild_file_rows();
        if self.files.is_empty() {
            self.file_state.select(None);
            self.file_view = GitFileView::Diff;
        } else if let Some(pf) = prev_file {
            let pos = self.files.iter().position(|f| f.path == pf).unwrap_or(0);
            self.file_state.select(self.row_for(pos));
        } else {
            self.file_state.select(self.row_for(0));
        }
        if matches!(
            self.file_view,
            GitFileView::HunkStage { .. } | GitFileView::Blame { .. }
        ) {
            self.file_view = GitFileView::Diff;
        }

        let prev_branch = self.selected_branch().map(|b| b.name);
        self.branches = snap.branches;
        self.remotes = snap.remotes;
        self.branch_rows.clear();
        self.branch_state = ListState::default();
        self.rebuild_branch_rows();
        let target = prev_branch
            .filter(|name| self.branches.iter().any(|b| &b.name == name))
            .or_else(|| {
                self.branches
                    .iter()
                    .find(|b| b.is_current)
                    .map(|b| b.name.clone())
            });
        if let Some(name) = target {
            self.choose_branch(&name);
        } else if self.branches.is_empty() {
            self.branch_state.select(None);
        }

        self.commits = snap.commits;
        if self.commits.is_empty() {
            self.commit_state.select(None);
        } else if self.commit_state.selected().is_none() {
            self.commit_state.select(Some(0));
        } else if self.commit_state.selected().unwrap_or(0) >= self.commits.len() {
            self.commit_state.select(Some(self.commits.len() - 1));
        }

        self.graph = snap.graph;
        if self.graph.is_empty() {
            self.graph_state.select(None);
        } else if self.graph_state.selected().is_none() {
            self.graph_state.select(Some(0));
        } else if self.graph_state.selected().unwrap_or(0) >= self.graph.len() {
            self.graph_state.select(Some(self.graph.len() - 1));
        }

        self.stashes = snap.stashes;
        if self.stashes.is_empty() {
            self.stash_state.select(None);
        } else if self.stash_state.selected().unwrap_or(0) >= self.stashes.len() {
            self.stash_state.select(Some(self.stashes.len() - 1));
        } else if self.stash_state.selected().is_none() {
            self.stash_state.select(Some(0));
        }

        self.worktrees = snap.worktrees;
        if self.worktrees.is_empty() {
            self.worktree_state.select(None);
        } else if self.worktree_state.selected().is_none() {
            let cur = self
                .worktrees
                .iter()
                .position(|w| w.is_current)
                .unwrap_or(0);
            self.worktree_state.select(Some(cur));
        } else if self.worktree_state.selected().unwrap_or(0) >= self.worktrees.len() {
            self.worktree_state.select(Some(self.worktrees.len() - 1));
        }

        self.merge_in_progress = snap.merge_in_progress;
        self.rebase_in_progress = snap.rebase_in_progress;
        self.cherry_pick_in_progress = snap.cherry_pick_in_progress;
        self.revert_in_progress = snap.revert_in_progress;
        self.ahead = snap.ahead;
        self.behind = snap.behind;
        self.last_fetch = snap.last_fetch;

        self.prepare_conflict_merge_view();
        self.load_selected_detail(tx);
        if !self.log_scope.is_default()
            || self.log_ref_side.is_remote()
            || !self.log_filter.is_empty()
            || self.log_limit != LOG_LIMIT_DEFAULT
        {
            self.reload_log(tx);
        }
        self.spawn_repo_statuses(tx);
    }
}
