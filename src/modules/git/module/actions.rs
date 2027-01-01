use super::*;

impl GitModule {
    /// Handle any completed background operation, including stop of spinner.
    pub(in crate::modules::git) fn handle_operation_result(
        &mut self,
        result: Result<String, String>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match result {
            Ok(msg) => {
                if self.pending_commit_clear {
                    self.pending_commit_clear = false;
                    self.commit_message.clear();
                    self.commit_history_idx = None;
                    self.amend = false;
                    if self.focus == GitFocus::Message {
                        self.focus = GitFocus::List;
                    }
                    if !msg.contains(MSG_PUSHED) {
                        self.refresh(tx);
                        let _ = tx.send(Action::Notify {
                            message: format!("{msg}{MSG_COMMIT_PUSH_HINT}"),
                            is_error: false,
                        });
                        return;
                    }
                }
                let _ = tx.send(Action::Notify {
                    message: msg,
                    is_error: false,
                });
                self.refresh(tx);
            }
            Err(err) => {
                self.pending_commit_clear = false;
                if is_conflict_error(&err) {
                    self.pending_conflict_merge = true;
                    let _ = tx.send(Action::Notify {
                        message: MSG_CONFLICT_OPEN_MERGE_VIEW.to_string(),
                        is_error: true,
                    });
                    self.refresh(tx);
                    return;
                }
                if err == MSG_MERGE_CONFLICTS_REMAIN {
                    self.pending_conflict_merge = true;
                    let _ = tx.send(Action::Notify {
                        message: err,
                        is_error: true,
                    });
                    self.refresh(tx);
                    return;
                }
                if let Some((subject, reason)) = auth_failure_details(&err) {
                    self.input_mode = GitInputMode::AuthError { subject, reason };
                    return;
                }
                if err.contains(PUSH_NO_UPSTREAM_MARKER) || err.contains(ERR_NO_UPSTREAM_TEXT) {
                    self.input_mode = GitInputMode::ConfirmSetUpstream {
                        branch: self.branch.clone(),
                    };
                    return;
                }
                if PUSH_REJECTED_MARKERS.iter().any(|m| err.contains(m)) {
                    self.input_mode = GitInputMode::ConfirmForcePush;
                    return;
                }
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
            }
        }
    }

    /// Tab cycle: on the Files view List → Detail → commit Message → List;
    /// on other views List ↔ Detail.
    pub(in crate::modules::git) fn cycle_focus(&mut self) {
        self.focus = match (self.sub_tab, self.focus) {
            (GitSubTab::Files, GitFocus::List) => GitFocus::Detail,
            (GitSubTab::Files, GitFocus::Detail) => {
                self.prefill_commit_template();
                GitFocus::Message
            }
            (_, GitFocus::List) => GitFocus::Detail,
            (_, GitFocus::Detail) => GitFocus::List,
            (_, GitFocus::Message) => GitFocus::List,
        };
    }

    /// Open a repository-relative path in the configured editor. Missing
    /// working-tree files (e.g. deletions) are reported instead of opening an
    /// empty buffer.
    pub(in crate::modules::git) fn open_in_editor(
        &self,
        path: &str,
        line: Option<u32>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let base = crate::modules::git::client::repo_dir();
        send_open_editor(&base, path, line, tx);
    }

    /// Inline commit message editor keys (IDEA-style box): printable chars and
    /// Enter edit multi-line text, Ctrl+S/Ctrl+Enter commits, Ctrl+P commits and
    /// pushes, ↑/↓ recall recent commit messages, Ctrl+G asks AI, Esc back.
    /// Hand a multi-line Git draft over to the external editor (`Ctrl+E`).
    pub(in crate::modules::git) fn open_text_in_editor(
        &mut self,
        target: GitEditTarget,
        content: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match ExternalEdit::stage(target.file_name(), content) {
            Ok(edit) => {
                edit.open(tx);
                self.external_edit = Some(GitExternalEdit::new(target, edit));
            }
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
            }
        }
    }

    /// Modal draft that `Ctrl+E` can hand to the external editor.
    pub(in crate::modules::git) fn active_modal_edit_draft(
        &self,
    ) -> Option<(GitEditTarget, String)> {
        match &self.input_mode {
            GitInputMode::CommitPrompt { buffer } => {
                Some((GitEditTarget::CommitPrompt, buffer.clone()))
            }
            GitInputMode::ConflictEdit { buffer, .. } => {
                Some((GitEditTarget::ConflictEdit, buffer.clone()))
            }
            _ => None,
        }
    }

    /// Apply editor writes to the Git draft; called on every `Tick`.
    pub(in crate::modules::git) fn poll_external_edit(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(session) = self.external_edit.as_mut() else {
            return;
        };
        let Some(text) = session.edit.poll() else {
            return;
        };
        let target = session.target;
        let applied = match target {
            GitEditTarget::CommitMessage => {
                self.commit_message = text;
                true
            }
            GitEditTarget::CommitPrompt => match &mut self.input_mode {
                GitInputMode::CommitPrompt { buffer } => {
                    *buffer = text;
                    true
                }
                _ => false,
            },
            GitEditTarget::ConflictEdit => match &mut self.input_mode {
                GitInputMode::ConflictEdit { buffer, .. } => {
                    *buffer = text;
                    true
                }
                _ => false,
            },
        };
        if applied {
            let _ = tx.send(Action::Notify {
                message: target.updated_message().to_string(),
                is_error: false,
            });
        } else {
            self.external_edit = None;
        }
    }

    pub(in crate::modules::git) fn handle_commit_message_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if crate::modules::ai::is_trigger_key(&key) {
            self.request_ai_commit_message(tx);
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char(c) if ctrl && c == KEY_OPEN_EDITOR => {
                let draft = self.commit_message.clone();
                self.open_text_in_editor(GitEditTarget::CommitMessage, &draft, tx);
            }
            // Ctrl+Enter is IDEA's native commit shortcut; Ctrl+S is accepted
            // too because plain terminals cannot distinguish Ctrl+Enter.
            KeyCode::Enter if ctrl => self.submit_commit_message(tx, false),
            KeyCode::Char('s') if ctrl => self.submit_commit_message(tx, false),
            KeyCode::Char('p') if ctrl => self.submit_commit_message(tx, true),
            KeyCode::Up => self.recall_commit_history(true),
            KeyCode::Down => self.recall_commit_history(false),
            KeyCode::Enter => self.commit_message.push('\n'),
            KeyCode::Esc => {
                self.cancel_ai();
                self.focus = GitFocus::List;
            }
            KeyCode::Backspace => {
                self.commit_message.pop();
            }
            KeyCode::Char(c) if !ctrl => self.commit_message.push(c),
            _ => {}
        }
    }

    /// Recall older (`older = true`) or newer recent commit messages.
    pub(in crate::modules::git) fn recall_commit_history(&mut self, older: bool) {
        if self.commit_history.is_empty() {
            return;
        }
        if older {
            let next = match self.commit_history_idx {
                None => 0,
                Some(idx) => (idx + 1).min(self.commit_history.len() - 1),
            };
            self.commit_history_idx = Some(next);
            self.commit_message = self.commit_history[next].clone();
        } else {
            match self.commit_history_idx {
                None => {}
                Some(0) => {
                    self.commit_history_idx = None;
                    self.commit_message.clear();
                }
                Some(idx) => {
                    let next = idx - 1;
                    self.commit_history_idx = Some(next);
                    self.commit_message = self.commit_history[next].clone();
                }
            }
        }
    }

    pub(in crate::modules::git) fn submit_commit_message(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
        push_after: bool,
    ) {
        let message = self.commit_message.clone();
        self.run_commit(tx, &message, push_after);
    }

    /// Validate and launch a commit for `message` (shared by the inline box
    /// and the commit prompt modal). Honors `amend` and optional push.
    pub(in crate::modules::git) fn spawn_remove_worktree(
        &self,
        tx: &mpsc::UnboundedSender<Action>,
        path: String,
    ) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = remove_worktree(&path).await;
            let _ = tx.send(Action::Git(GitAction::WorktreeRemoveFinished {
                path,
                result,
            }));
        });
    }

    /// Remove the worktree first, then force-delete the branch that was checked
    /// out in it (`branch -D`, since commits may not be merged yet).
    pub(in crate::modules::git) fn spawn_remove_worktree_and_delete_branch(
        &self,
        tx: &mpsc::UnboundedSender<Action>,
        path: String,
        branch: String,
    ) {
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let tx = tx.clone();
        tokio::spawn(async move {
            match remove_worktree(&path).await {
                Err(reason) => {
                    let _ = tx.send(Action::Git(GitAction::WorktreeRemoveFinished {
                        path,
                        result: Err(reason),
                    }));
                }
                Ok(msg) => {
                    let _ = tx.send(Action::Git(GitAction::WorktreeRemoveFinished {
                        path,
                        result: Ok(msg),
                    }));
                    let result = delete_branch_force(&branch).await;
                    let _ = tx.send(Action::Git(GitAction::BranchDeleteFinished {
                        branch,
                        result,
                    }));
                }
            }
        });
    }

    pub(in crate::modules::git) fn run_commit(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
        message: &str,
        push_after: bool,
    ) {
        let message = message.trim().to_string();
        if message.is_empty() {
            let _ = tx.send(Action::Notify {
                message: MSG_COMMIT_MESSAGE_EMPTY.to_string(),
                is_error: true,
            });
            return;
        }
        self.cancel_ai();
        self.pending_commit_clear = true;
        let amend = self.amend;
        if push_after {
            self.start_remote_op(tx, GitRemoteOp::Push, async move {
                commit_and_push(&message, amend).await
            });
        } else {
            self.spawn_op(tx, async move { commit_with(&message, amend).await });
        }
    }

    /// `Space` selects the current item, mirroring lazygit semantics per panel:
    /// toggle staging for files, checkout for branches, apply for stashes and
    /// switch for worktrees.
    pub(in crate::modules::git) fn handle_select_key(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.focus != GitFocus::List {
            return;
        }
        match self.sub_tab {
            GitSubTab::Files => {
                if let Some(path) = self.selected_dir() {
                    if self.selected_row_in_staged_section() {
                        self.spawn_op(tx, async move { toggle_stage_dir(&path, true).await });
                    } else {
                        match self.dir_all_staged(&path) {
                            Some(_) => {
                                self.spawn_op(
                                    tx,
                                    async move { toggle_stage_dir(&path, false).await },
                                );
                            }
                            None => {
                                let _ = tx.send(Action::Notify {
                                    message: ERR_DIR_HAS_CONFLICTS.to_string(),
                                    is_error: true,
                                });
                            }
                        }
                    }
                } else if let Some(item) = self.selected_file() {
                    self.spawn_op(tx, async move {
                        toggle_stage(&item.path, item.is_staged()).await
                    });
                }
            }
            GitSubTab::Branches => self.checkout_selected_branch(tx),
            GitSubTab::Stashes => {
                if let Some(s) = self.selected_stash() {
                    self.spawn_op(tx, async move { apply_stash(s.index).await });
                }
            }
            GitSubTab::Worktrees => {
                if let Some(w) = self.selected_worktree()
                    && !w.is_current
                {
                    self.register_repo(w.path.clone());
                    self.spawn_op(tx, async move { switch_repo(&w.path).await });
                }
            }
            GitSubTab::Log => {}
        }
    }

    /// Stage decision for a directory row: `Some(true)` when every file under
    /// it is already staged (so `Space` unstages the folder), `Some(false)`
    /// when at least one file still needs staging, and `None` when the folder
    /// contains conflicted files that should be resolved individually.
    pub(crate) fn dir_all_staged(&self, dir: &str) -> Option<bool> {
        let mut found = false;
        let mut all_staged = true;
        for file in self.files.iter().filter(|f| f.path.starts_with(dir)) {
            if file.is_conflicted() {
                return None;
            }
            found = true;
            all_staged &= file.is_staged();
        }
        Some(found && all_staged)
    }

    pub(in crate::modules::git) fn resolve_conflict(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let path = self
            .files
            .iter()
            .find(|f| f.is_conflicted())
            .map(|f| f.path.clone());
        if let Some(path) = path {
            self.input_mode = GitInputMode::ConflictMenu { path };
        } else {
            let _ = tx.send(Action::Notify {
                message: MSG_NO_CONFLICTS.to_string(),
                is_error: false,
            });
        }
    }

    pub(in crate::modules::git) fn confirm_delete_selected(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match self.sub_tab {
            GitSubTab::Files => {
                if let Some(item) = self.selected_file() {
                    self.input_mode = GitInputMode::ConfirmDiscard {
                        path: item.path.clone(),
                        untracked: item.is_untracked(),
                    };
                }
            }
            GitSubTab::Branches => {
                let Some(b) = self.selected_branch() else {
                    return;
                };
                if b.is_current {
                    let _ = tx.send(Action::Notify {
                        message: ERR_BRANCH_IS_CURRENT.to_string(),
                        is_error: true,
                    });
                    return;
                }
                self.start_delete_branch(tx, b.name, b.kind);
            }
            GitSubTab::Stashes => {
                if let Some(s) = self.selected_stash() {
                    self.input_mode = GitInputMode::ConfirmDropStash { index: s.index };
                }
            }
            GitSubTab::Worktrees => {
                if let Some(w) = self.selected_worktree() {
                    if w.is_current {
                        self.input_mode = GitInputMode::WorktreeError {
                            path: w.path,
                            reason: MSG_WORKTREE_REMOVE_CURRENT_REASON.to_string(),
                        };
                    } else if w.is_main {
                        self.input_mode = GitInputMode::WorktreeError {
                            path: w.path,
                            reason: MSG_WORKTREE_REMOVE_MAIN_REASON.to_string(),
                        };
                    } else {
                        let branch = w.attached_branch().map(str::to_string);
                        let unmerged = w.unmerged;
                        self.input_mode = GitInputMode::ConfirmRemoveWorktree {
                            path: w.path,
                            branch,
                            unmerged,
                        };
                    }
                }
            }
            GitSubTab::Log => {}
        }
    }

    /// Cycle the active list through the three stacked sidebar panes
    /// (Files -> Branches -> secondary slot -> Files).
    pub(in crate::modules::git) fn focus_sidebar_pane(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let next = match self.sub_tab {
            GitSubTab::Files => GitSubTab::Branches,
            GitSubTab::Branches => self.sidebar_extra_tab(),
            _ => GitSubTab::Files,
        };
        self.switch_sub_tab(next, tx);
    }

    pub(in crate::modules::git) fn switch_sub_tab(
        &mut self,
        tab: GitSubTab,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.set_sub_tab(tab);
        self.focus = GitFocus::List;
        if tab != GitSubTab::Files {
            self.file_view = GitFileView::Diff;
        }
        self.load_selected_detail(tx);
    }

    pub(in crate::modules::git) fn scroll_detail_or_selection(
        &mut self,
        delta: isize,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.focus == GitFocus::Detail {
            self.scroll_detail_vertical(delta);
        } else {
            self.move_selection(delta, tx);
        }
    }

    pub(in crate::modules::git) fn start_rebase_for(
        &self,
        hash: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let hash = hash.to_string();
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = load_rebase_todo(&hash).await;
            let _ = tx.send(Action::Git(GitAction::RebaseTodoLoaded(res)));
        });
    }

    pub(crate) fn open_blame_for(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        let path = path.to_string();
        self.sub_tab = GitSubTab::Files;
        self.file_view = GitFileView::Blame {
            path: path.clone(),
            lines: Vec::new(),
            scroll: 0,
            selected: 0,
        };
        self.focus = GitFocus::Detail;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = load_blame(&path).await;
            let _ = tx.send(Action::Git(GitAction::BlameLoaded { path, result: res }));
        });
    }

    pub(crate) fn open_hunk_stage_for(
        &mut self,
        path: &str,
        staged: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let path = path.to_string();
        self.sub_tab = GitSubTab::Files;
        self.file_view = GitFileView::HunkStage {
            staged,
            files: Vec::new(),
            hunk_idx: 0,
            line_idx: 0,
            line_mode: true,
        };
        self.focus = GitFocus::Detail;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = load_hunk_diff(&path, staged).await;
            let _ = tx.send(Action::Git(GitAction::HunkDiffLoaded {
                path,
                staged,
                result: res,
            }));
        });
    }

    pub(in crate::modules::git) fn handle_file_view_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        match &self.file_view {
            GitFileView::Diff => false,
            GitFileView::Blame { .. } => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    self.file_view = GitFileView::Diff;
                    self.focus = GitFocus::List;
                    self.load_selected_detail(tx);
                    true
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    self.blame_scroll(1);
                    true
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.blame_scroll(-1);
                    true
                }
                KeyCode::Char('e') => {
                    let (path, line) = match &self.file_view {
                        GitFileView::Blame {
                            path,
                            lines,
                            selected,
                            ..
                        } => (
                            path.clone(),
                            lines
                                .get(*selected)
                                .and_then(|blame| u32::try_from(blame.line_no).ok()),
                        ),
                        _ => return false,
                    };
                    self.open_in_editor(&path, line, tx);
                    true
                }
                _ => false,
            },
            GitFileView::HunkStage { .. } => match key.code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h') => {
                    self.file_view = GitFileView::Diff;
                    self.focus = GitFocus::List;
                    self.load_selected_detail(tx);
                    true
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    self.select_hunk_line(1);
                    true
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.select_hunk_line(-1);
                    true
                }
                KeyCode::Char(']') => {
                    self.change_hunk(1);
                    true
                }
                KeyCode::Char('[') => {
                    self.change_hunk(-1);
                    true
                }
                KeyCode::Char('t') => {
                    self.toggle_hunk_scope(tx);
                    true
                }
                KeyCode::Char('s') => {
                    if let GitFileView::HunkStage { staged, .. } = &mut self.file_view {
                        *staged = !*staged;
                    }
                    if let Some(item) = self.selected_file() {
                        let staged =
                            matches!(self.file_view, GitFileView::HunkStage { staged: true, .. });
                        let tx = tx.clone();
                        tokio::spawn(async move {
                            let res = load_hunk_diff(&item.path, staged).await;
                            let _ = tx.send(Action::Git(GitAction::HunkDiffLoaded {
                                path: item.path,
                                staged,
                                result: res,
                            }));
                        });
                    }
                    true
                }
                KeyCode::Char('e') => {
                    if let Some(item) = self.selected_file() {
                        self.open_in_editor(&item.path, None, tx);
                    }
                    true
                }
                KeyCode::Enter => {
                    if let Some((patch, unstage, path)) = self.current_hunk_patch() {
                        let line_mode = matches!(
                            self.file_view,
                            GitFileView::HunkStage {
                                line_mode: true,
                                ..
                            }
                        );
                        self.spawn_op(tx, async move {
                            apply_hunk_patch(&patch, unstage, &path, line_mode).await
                        });
                    }
                    true
                }
                KeyCode::Char('R') => {
                    if let Some((patch, _unstage, path)) = self.current_hunk_patch() {
                        let line_mode = matches!(
                            self.file_view,
                            GitFileView::HunkStage {
                                line_mode: true,
                                ..
                            }
                        );
                        self.spawn_op(tx, async move {
                            revert_hunk_patch(&patch, &path, line_mode).await
                        });
                    }
                    true
                }
                _ => false,
            },
        }
    }

    /// Keyboard navigation over the selected commit's changed files in the Log
    /// detail pane; `f` scopes the Log to the history of the selected file and
    /// `h` / `l` (or `Alt+←` / `Alt+→`) horizontally scroll the changed-files list.
    pub(in crate::modules::git) fn handle_log_detail_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_commit_file(1);
                true
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_commit_file(-1);
                true
            }
            KeyCode::Char('h') => {
                self.scroll_commit_files_horizontal(-(CMP_HSCROLL_STEP as isize));
                true
            }
            KeyCode::Char('l') => {
                self.scroll_commit_files_horizontal(CMP_HSCROLL_STEP as isize);
                true
            }
            KeyCode::Left | KeyCode::Right if key.modifiers.contains(KeyModifiers::ALT) => {
                let step = if key.modifiers.contains(KeyModifiers::SHIFT) {
                    CMP_HSCROLL_PAGE_STEP
                } else {
                    CMP_HSCROLL_STEP
                };
                let delta = if key.code == KeyCode::Right {
                    step as isize
                } else {
                    -(step as isize)
                };
                self.scroll_commit_files_horizontal(delta);
                true
            }
            KeyCode::Char('e') => {
                let path = self
                    .commit_file_state
                    .selected()
                    .and_then(|idx| self.commit_files.get(idx))
                    .map(|file| file.path.clone());
                if let Some(path) = path {
                    self.open_in_editor(&path, None, tx);
                    true
                } else {
                    false
                }
            }
            KeyCode::Char('f') => {
                let path = self
                    .commit_file_state
                    .selected()
                    .and_then(|idx| self.commit_files.get(idx))
                    .map(|f| f.path.clone());
                if let Some(path) = path {
                    self.log_scope = LogScope::FileHistory(path.clone());
                    self.log_ref_side = LogRefSide::Local;
                    self.log_limit = LOG_LIMIT_DEFAULT;
                    self.log_mode = GitLogMode::List;
                    self.switch_sub_tab(GitSubTab::Log, tx);
                    self.reload_log(tx);
                    let _ = tx.send(Action::Notify {
                        message: format!("{MSG_FILE_HISTORY_PREFIX}{path}"),
                        is_error: false,
                    });
                }
                true
            }
            _ => false,
        }
    }

    /// Apply a live filter buffer for the prompt target.
    pub(in crate::modules::git) fn apply_filter_buffer(
        &mut self,
        target: FilterTarget,
        value: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match target {
            FilterTarget::Branch => {
                self.branch_filter = value;
                self.rebuild_branch_rows();
                self.load_selected_detail(tx);
            }
            FilterTarget::Log => {
                self.log_filter = value;
                self.log_limit = LOG_LIMIT_DEFAULT;
                self.reload_log(tx);
            }
        }
    }

    pub(in crate::modules::git) fn clear_log_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.log_scope = LogScope::All;
        self.log_ref_side = LogRefSide::Local;
        self.log_filter.clear();
        self.log_limit = LOG_LIMIT_DEFAULT;
        self.log_mode = GitLogMode::Graph;
        self.reload_log(tx);
        let _ = tx.send(Action::Notify {
            message: LOG_SCOPE_CLEARED.to_string(),
            is_error: false,
        });
    }

    pub(in crate::modules::git) fn default_commit_buffer(&self) -> String {
        if self.commit_message.trim().is_empty() {
            self.commit_template.clone().unwrap_or_default()
        } else {
            self.commit_message.clone()
        }
    }

    pub(in crate::modules::git) fn prefill_commit_template(&mut self) {
        if self.commit_message.is_empty()
            && let Some(template) = &self.commit_template
        {
            self.commit_message = template.clone();
        }
    }

    pub(in crate::modules::git) fn apply_selected_stash_file(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(stash) = self.selected_stash() else {
            return;
        };
        let Some(path) = self.selected_stash_file() else {
            return;
        };
        self.spawn_op(
            tx,
            async move { apply_stash_file(stash.index, &path).await },
        );
    }

    pub(in crate::modules::git) fn delete_selected_branch(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(b) = self.selected_branch() else {
            return;
        };
        if b.is_current {
            let _ = tx.send(Action::Notify {
                message: ERR_BRANCH_IS_CURRENT.to_string(),
                is_error: true,
            });
            return;
        }
        self.start_delete_branch(tx, b.name, b.kind);
    }

    /// Delete a branch, tag or remote branch, blocking local branches that are
    /// checked out in another worktree with an explanatory modal instead of
    /// letting `git branch -d` fail with raw stderr.
    pub(in crate::modules::git) fn start_delete_branch(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
        name: String,
        kind: BranchKind,
    ) {
        match kind {
            BranchKind::Local => {
                if let Some(w) = self
                    .worktrees
                    .iter()
                    .find(|w| !w.is_bare && !w.is_current && w.branch.as_str() == name)
                {
                    self.input_mode = GitInputMode::ConfirmRemoveWorktreeAndDeleteBranch {
                        path: w.path.clone(),
                        branch: name,
                        unmerged: w.unmerged,
                    };
                    return;
                }
                if tokio::runtime::Handle::try_current().is_err() {
                    return;
                }
                let tx = tx.clone();
                tokio::spawn(async move {
                    let result = delete_branch(&name).await;
                    let _ = tx.send(Action::Git(GitAction::BranchDeleteFinished {
                        branch: name,
                        result,
                    }));
                });
            }
            BranchKind::Remote => {
                self.spawn_op(tx, async move { delete_remote_branch(&name).await });
            }
            BranchKind::Tag => {
                self.spawn_op(tx, async move { delete_tag(&name).await });
            }
        }
    }

    pub(in crate::modules::git) fn open_filter_prompt(&mut self) {
        match self.sub_tab {
            GitSubTab::Branches => {
                self.input_mode = GitInputMode::FilterPrompt {
                    target: FilterTarget::Branch,
                    buffer: self.branch_filter.clone(),
                };
            }
            GitSubTab::Log => {
                self.input_mode = GitInputMode::FilterPrompt {
                    target: FilterTarget::Log,
                    buffer: self.log_filter.clone(),
                };
            }
            _ => {}
        }
    }

    pub(in crate::modules::git) fn add_selected_to_gitignore(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(path) = self.selected_gitignore_path() else {
            let _ = tx.send(Action::Notify {
                message: ERR_NO_FILE_SELECTED.to_string(),
                is_error: true,
            });
            return;
        };
        self.spawn_op(tx, async move { add_to_gitignore(&path).await });
    }

    pub(in crate::modules::git) fn toggle_inline_blame(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.inline_blame = !self.inline_blame;
        if !self.inline_blame {
            self.inline_blame_lines.clear();
        } else if let Some(item) = self.selected_file() {
            self.load_inline_blame(&item.path, tx);
        }
        let _ = tx.send(Action::Notify {
            message: if self.inline_blame {
                MSG_INLINE_BLAME_ON.to_string()
            } else {
                MSG_INLINE_BLAME_OFF.to_string()
            },
            is_error: false,
        });
    }

    pub(in crate::modules::git) fn toggle_ignore_ws(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.ignore_ws = !self.ignore_ws;
        self.load_selected_detail(tx);
        let _ = tx.send(Action::Notify {
            message: if self.ignore_ws {
                MSG_IGNORE_WS_ON.to_string()
            } else {
                MSG_IGNORE_WS_OFF.to_string()
            },
            is_error: false,
        });
    }

    pub(in crate::modules::git) fn toggle_expanded_context(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.expanded_context = !self.expanded_context;
        self.load_selected_detail(tx);
        let _ = tx.send(Action::Notify {
            message: if self.expanded_context {
                MSG_CONTEXT_EXPANDED.to_string()
            } else {
                MSG_CONTEXT_DEFAULT.to_string()
            },
            is_error: false,
        });
    }

    pub(in crate::modules::git) fn toggle_amend(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.amend = !self.amend;
        if self.amend
            && self.commit_message.is_empty()
            && let Some(recent) = self.commit_history.first()
        {
            self.commit_message = recent.clone();
        }
        let _ = tx.send(Action::Notify {
            message: if self.amend {
                MSG_AMEND_ON.to_string()
            } else {
                MSG_AMEND_OFF.to_string()
            },
            is_error: false,
        });
    }

    pub(in crate::modules::git) fn toggle_log_ref_side(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.log_ref_side = self.log_ref_side.toggled();
        // Local/Remote applies to the all-branches scope; leave branch / user
        // / reflog / file scopes so the toggled side is actually visible.
        self.log_scope = LogScope::All;
        self.log_limit = LOG_LIMIT_DEFAULT;
        self.reload_log(tx);
        let message = if self.log_ref_side.is_remote() {
            MSG_LOG_REMOTE_ON
        } else {
            MSG_LOG_REMOTE_OFF
        };
        let _ = tx.send(Action::Notify {
            message: message.to_string(),
            is_error: false,
        });
    }

    pub(in crate::modules::git) fn toggle_log_user_scope(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.log_ref_side = LogRefSide::Local;
        if matches!(self.log_scope, LogScope::CurrentUser) {
            self.log_scope = LogScope::All;
            self.log_mode = GitLogMode::Graph;
            self.reload_log(tx);
            let _ = tx.send(Action::Notify {
                message: MSG_SCOPE_BRANCH_OFF.to_string(),
                is_error: false,
            });
        } else {
            self.log_scope = LogScope::CurrentUser;
            self.log_mode = GitLogMode::Graph;
            self.reload_log(tx);
            let _ = tx.send(Action::Notify {
                message: MSG_SCOPE_USER_ON.to_string(),
                is_error: false,
            });
        }
    }

    pub(in crate::modules::git) fn toggle_log_branch_scope(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.log_ref_side = LogRefSide::Local;
        if matches!(self.log_scope, LogScope::CurrentBranch) {
            self.log_scope = LogScope::All;
            self.log_mode = GitLogMode::Graph;
            self.reload_log(tx);
            let _ = tx.send(Action::Notify {
                message: MSG_SCOPE_BRANCH_OFF.to_string(),
                is_error: false,
            });
        } else {
            self.log_scope = LogScope::CurrentBranch;
            self.log_mode = GitLogMode::Graph;
            self.reload_log(tx);
            let _ = tx.send(Action::Notify {
                message: MSG_SCOPE_BRANCH_ON.to_string(),
                is_error: false,
            });
        }
    }

    pub(in crate::modules::git) fn toggle_log_reflog_scope(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.log_ref_side = LogRefSide::Local;
        if matches!(self.log_scope, LogScope::Reflog) {
            self.log_scope = LogScope::All;
            self.log_mode = GitLogMode::Graph;
            self.reload_log(tx);
            let _ = tx.send(Action::Notify {
                message: MSG_REFLOG_OFF.to_string(),
                is_error: false,
            });
        } else {
            self.log_scope = LogScope::Reflog;
            self.log_mode = GitLogMode::List;
            self.reload_log(tx);
            let _ = tx.send(Action::Notify {
                message: MSG_SCOPE_REFLOG_ON.to_string(),
                is_error: false,
            });
        }
    }

    pub(in crate::modules::git) fn rebase_onto_selected_branch(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(b) = self.selected_branch() else {
            return;
        };
        if b.is_current {
            let _ = tx.send(Action::Notify {
                message: ERR_BRANCH_IS_CURRENT.to_string(),
                is_error: true,
            });
            return;
        }
        self.spawn_op(tx, async move { rebase_onto(&b.name).await });
    }

    pub(in crate::modules::git) fn merge_selected_branch(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(b) = self.selected_branch() else {
            return;
        };
        if b.is_current {
            let _ = tx.send(Action::Notify {
                message: ERR_BRANCH_IS_CURRENT.to_string(),
                is_error: true,
            });
            return;
        }
        if self.merge_in_progress && self.conflicted_count() > 0 {
            let _ = tx.send(Action::Notify {
                message: MSG_MERGE_CONFLICTS_REMAIN.to_string(),
                is_error: true,
            });
            if self.focus_first_conflict() {
                self.load_selected_detail(tx);
            }
            return;
        }
        self.spawn_op(tx, async move { merge_ref(&b.name).await });
    }

    pub(in crate::modules::git) fn open_new_tag_prompt(&mut self) {
        let base = match self.sub_tab {
            GitSubTab::Branches => self.selected_branch().map(|b| b.name),
            GitSubTab::Log => self.selected_commit_hash(),
            _ => None,
        };
        self.input_mode = GitInputMode::NewTagPrompt {
            base,
            buffer: String::new(),
        };
    }

    pub(in crate::modules::git) fn open_diff_viewer<F>(
        &mut self,
        title: &str,
        tx: &mpsc::UnboundedSender<Action>,
        fut: F,
    ) where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        let title = title.to_string();
        self.input_mode = GitInputMode::Viewer {
            title: title.clone(),
            text: String::new(),
            scroll: 0,
        };
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = fut.await;
            let _ = tx.send(Action::Git(GitAction::DiffViewerLoaded { title, result }));
        });
    }

    pub(in crate::modules::git) fn open_rename_branch_prompt(&mut self) {
        let Some(b) = self.selected_branch() else {
            return;
        };
        if b.kind != BranchKind::Local {
            return;
        }
        self.input_mode = GitInputMode::RenameBranchPrompt {
            old: b.name.clone(),
            buffer: b.name,
        };
    }

    pub(in crate::modules::git) fn checkout_selected_branch(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(b) = self.selected_branch() else {
            return;
        };
        if b.is_current {
            let _ = tx.send(Action::Notify {
                message: format!("{MSG_ALREADY_ON_BRANCH}{}", b.name),
                is_error: false,
            });
            return;
        }
        match b.kind {
            BranchKind::Local => {
                self.spawn_op(tx, async move { checkout_branch(&b.name).await });
            }
            BranchKind::Remote => {
                self.spawn_op(tx, async move { checkout_remote_tracking(&b.name).await });
            }
            BranchKind::Tag => {
                self.spawn_op(tx, async move { checkout_tag(&b.name).await });
            }
        }
    }

    /// Toggle one side of an already-resolved conflict hunk by clicking its
    /// `→` / `←` arrow: the clicked side is merged in when absent, or removed
    /// when present. Both sides can be merged at once; removing the last side
    /// restores the unresolved conflict block.
    pub(crate) fn apply_resolved_conflict_arrow(&mut self, resolved_index: usize, side: u16) {
        let Some(side) = conflict_side_from_click(side) else {
            return;
        };
        let Some(ghost) = self.conflict_resolved.get(resolved_index).cloned() else {
            return;
        };
        let applied = ghost.applied.toggle(side);
        let Some(sides) = &self.conflict_sides else {
            return;
        };
        let Some(block_end) = ghost.start.checked_add(ghost.line_count) else {
            return;
        };
        if block_end > sides.result.len() {
            return;
        }
        let mut restored = sides.result.clone();
        restored.splice(ghost.start..block_end, ghost.original.iter().cloned());
        let Some(hunk) = parse_conflict_hunks(&restored)
            .into_iter()
            .find(|hunk| hunk.start == ghost.start)
        else {
            return;
        };
        self.push_conflict_undo();
        if applied.is_empty() {
            let delta = ghost.original.len() as isize - ghost.line_count as isize;
            if let Some(sides) = &mut self.conflict_sides {
                sides.result = restored;
            }
            self.conflict_resolved.remove(resolved_index);
            for other in &mut self.conflict_resolved {
                if other.start > ghost.start {
                    other.start = (other.start as isize + delta).max(0) as usize;
                }
            }
            if let Some(sides) = &self.conflict_sides
                && let Some(idx) = parse_conflict_hunks(&sides.result)
                    .iter()
                    .position(|hunk| hunk.start == ghost.start)
            {
                self.conflict_hunk = idx;
            }
        } else {
            let replacement = applied.lines(&hunk);
            let new_len = replacement.len();
            let mut resolved = restored;
            resolved.splice(hunk.start..=hunk.end, replacement);
            let delta = new_len as isize - ghost.line_count as isize;
            if let Some(sides) = &mut self.conflict_sides {
                sides.result = resolved;
            }
            for (idx, other) in self.conflict_resolved.iter_mut().enumerate() {
                if idx != resolved_index && other.start > ghost.start {
                    other.start = (other.start as isize + delta).max(0) as usize;
                }
            }
            if let Some(current) = self.conflict_resolved.get_mut(resolved_index) {
                current.line_count = new_len;
                current.applied = applied;
            }
        }
        self.focus = GitFocus::Detail;
        self.conflict_pane = ConflictPane::Result;
        self.clamp_conflict_cursor();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
        self.scroll_conflict_cursor_into_view();
    }

    /// Apply one side of a conflict hunk from a mouse click on the arrow in
    /// the Final Result pane (`side`: 0 = Ours arrow, 1 = Theirs arrow).
    pub(crate) fn apply_conflict_arrow(&mut self, hunk_index: usize, side: u16) {
        let choice = match conflict_side_from_click(side) {
            Some(ConflictSide::Ours) => ConflictChoice::Ours,
            Some(ConflictSide::Theirs) => ConflictChoice::Theirs,
            None => return,
        };
        if !self.resolve_conflict_at(hunk_index, choice) {
            return;
        }
        self.focus = GitFocus::Detail;
        self.conflict_pane = ConflictPane::Result;
        if let Some(sides) = &self.conflict_sides {
            let remaining = parse_conflict_hunks(&sides.result);
            self.conflict_cursor = remaining
                .get(self.conflict_hunk)
                .map(|hunk| hunk.start)
                .unwrap_or(0);
        }
        self.clamp_conflict_cursor();
        self.scroll_conflict_cursor_into_view();
        self.invalidate_compare_cache();
    }
}
