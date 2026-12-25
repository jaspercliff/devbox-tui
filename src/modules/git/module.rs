use super::*;
use crate::modules::git::{
    client::{
        abort_cherry_pick, abort_merge, abort_rebase, abort_revert, add_worktree, apply_hunk_patch,
        apply_stash, checkout_branch, checkout_ours, checkout_theirs, cherry_pick, commit,
        continue_cherry_pick, continue_rebase, continue_revert, create_branch, discard_file,
        drop_stash, load_blame, load_hunk_diff, load_rebase_todo, mark_resolved, pop_stash, pull,
        push, push_stash, remove_worktree, revert, run_interactive_rebase, stage_all, switch_repo,
        toggle_stage, unstage_all,
    },
    constants::*,
    state::hunk_view_from,
};
use crate::{
    action::{Action, GitAction},
    modules::Module,
    theme::VimMode,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use ratatui::{Frame, layout::Rect};
use tokio::sync::mpsc;

impl Module for GitModule {
    fn title(&self) -> &'static str {
        "Git"
    }

    fn is_capturing_input(&self) -> bool {
        self.input_mode != GitInputMode::Normal
    }

    fn vim_mode(&self) -> VimMode {
        match self.input_mode {
            GitInputMode::Normal => VimMode::Normal,
            GitInputMode::CommitPrompt { .. }
            | GitInputMode::StashPrompt { .. }
            | GitInputMode::NewBranchPrompt { .. }
            | GitInputMode::RewordPrompt { .. }
            | GitInputMode::NewWorktreePrompt { .. } => VimMode::Insert,
            GitInputMode::ConfirmDiscard { .. }
            | GitInputMode::ConfirmDropStash { .. }
            | GitInputMode::ConflictMenu { .. }
            | GitInputMode::ConfirmRemoveWorktree { .. }
            | GitInputMode::InteractiveRebase { .. } => VimMode::Command,
        }
    }

    fn status_context(&self) -> String {
        if self.is_repo {
            format!(
                "{} ({}) [{} changed]",
                self.repo_name,
                self.branch,
                self.files.len()
            )
        } else {
            "not a git repo".to_string()
        }
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if let Some(msg) = cmd.strip_prefix("commit ") {
            let msg = msg.to_string();
            self.spawn_op(tx, async move { commit(&msg).await });
            return true;
        }
        if let Some(name) = cmd.strip_prefix("branch ") {
            let name = name.to_string();
            self.spawn_op(tx, async move { create_branch(&name).await });
            return true;
        }
        if let Some(hash) = cmd.strip_prefix("cherry-pick ") {
            let hash = hash.trim().to_string();
            if !hash.is_empty() {
                self.spawn_op(tx, async move { cherry_pick(&hash).await });
                return true;
            }
        }
        if let Some(hash) = cmd.strip_prefix("revert ") {
            let hash = hash.trim().to_string();
            if !hash.is_empty() {
                self.spawn_op(tx, async move { revert(&hash).await });
                return true;
            }
        }
        if let Some(path) = cmd.strip_prefix("repo ") {
            let path = path.trim().to_string();
            if !path.is_empty() {
                self.register_repo(path.clone());
                self.spawn_op(tx, async move { switch_repo(&path).await });
                return true;
            }
        }
        if let Some(path) = cmd.strip_prefix("blame ") {
            let path = path.trim().to_string();
            if !path.is_empty() {
                self.open_blame_for(&path, tx);
                return true;
            }
        }
        if let Some(path) = cmd.strip_prefix("hunk ") {
            let path = path.trim().to_string();
            if !path.is_empty() {
                self.open_hunk_stage_for(&path, false, tx);
                return true;
            }
        }
        if let Some(rest) = cmd.strip_prefix("worktree ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            match parts.first().copied() {
                Some("switch") if parts.len() >= 2 => {
                    let path = parts[1].to_string();
                    self.register_repo(path.clone());
                    self.spawn_op(tx, async move { switch_repo(&path).await });
                    return true;
                }
                Some("remove") if parts.len() >= 2 => {
                    let path = parts[1].to_string();
                    self.spawn_op(tx, async move { remove_worktree(&path).await });
                    return true;
                }
                Some(path) if !parts.contains(&"switch") && !parts.contains(&"remove") => {
                    let path = path.to_string();
                    let branch = parts.get(1).map(|s| s.to_string());
                    self.spawn_op(
                        tx,
                        async move { add_worktree(&path, branch.as_deref()).await },
                    );
                    return true;
                }
                _ => {}
            }
        }
        if let Some(hash) = cmd.strip_prefix("rebase ") {
            let hash = hash.trim().to_string();
            if !hash.is_empty() {
                self.start_rebase_for(&hash, tx);
                return true;
            }
        }
        match cmd {
            "r" | "refresh" => {
                self.refresh(tx);
                true
            }
            "commit" => {
                self.input_mode = GitInputMode::CommitPrompt {
                    buffer: String::new(),
                };
                true
            }
            "pull" => {
                self.spawn_op(tx, pull());
                true
            }
            "push" => {
                self.spawn_op(tx, push());
                true
            }
            "graph" | "g" => {
                self.sub_tab = GitSubTab::Graph;
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
                true
            }
            "worktrees" | "wt" => {
                self.sub_tab = GitSubTab::Worktrees;
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
                true
            }
            "rebase" | "rebase -i" => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.start_rebase_for(&hash, tx);
                    true
                } else {
                    false
                }
            }
            "cherry-pick" => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.spawn_op(tx, async move { cherry_pick(&hash).await });
                    true
                } else {
                    false
                }
            }
            "revert" => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.spawn_op(tx, async move { revert(&hash).await });
                    true
                } else {
                    false
                }
            }
            "blame" => {
                if let Some(idx) = self.file_state.selected()
                    && let Some(item) = self.files.get(idx)
                {
                    let path = item.path.clone();
                    self.open_blame_for(&path, tx);
                    return true;
                }
                false
            }
            "hunk" => {
                if let Some(idx) = self.file_state.selected()
                    && let Some(item) = self.files.get(idx)
                {
                    let path = item.path.clone();
                    let staged = item.is_staged();
                    self.open_hunk_stage_for(&path, staged, tx);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.handle_modal_key(key, tx) {
            return;
        }

        // Ctrl+w pane navigation
        if self.pending_ctrl_w {
            self.pending_ctrl_w = false;
            match key.code {
                KeyCode::Char('h') => self.focus = GitFocus::List,
                KeyCode::Char('l') => self.focus = GitFocus::Detail,
                KeyCode::Char('w') => {
                    self.focus = match self.focus {
                        GitFocus::List => GitFocus::Detail,
                        GitFocus::Detail => GitFocus::List,
                    };
                }
                _ => {}
            }
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('w') {
            self.pending_ctrl_w = true;
            self.pending_g = false;
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('h') => {
                    self.focus = GitFocus::List;
                    return;
                }
                KeyCode::Char('l') => {
                    self.focus = GitFocus::Detail;
                    return;
                }
                KeyCode::Char('d') => {
                    self.scroll_detail_or_selection(12, tx);
                    return;
                }
                KeyCode::Char('u') => {
                    self.scroll_detail_or_selection(-12, tx);
                    return;
                }
                _ => {}
            }
        }

        // gg motion
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.scroll_detail_or_selection(-100_000, tx);
                return;
            }
        }

        // Hunk staging & blame take priority when focused in Files detail pane.
        if self.sub_tab == GitSubTab::Files
            && self.focus == GitFocus::Detail
            && self.handle_file_view_key(key, tx)
        {
            return;
        }

        match key.code {
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') if self.focus == GitFocus::Detail => {
                self.scroll_detail_or_selection(100_000, tx)
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    GitFocus::List => GitFocus::Detail,
                    GitFocus::Detail => GitFocus::List,
                };
            }
            KeyCode::Char('F') => self.switch_sub_tab(GitSubTab::Files, tx),
            KeyCode::Char('B') => self.switch_sub_tab(GitSubTab::Branches, tx),
            KeyCode::Char('L') => self.switch_sub_tab(GitSubTab::Log, tx),
            KeyCode::Char('G') => self.switch_sub_tab(GitSubTab::Graph, tx),
            KeyCode::Char('S') => self.switch_sub_tab(GitSubTab::Stashes, tx),
            KeyCode::Char('W') => self.switch_sub_tab(GitSubTab::Worktrees, tx),
            KeyCode::Char('[') => self.switch_sub_tab(self.sub_tab.prev(), tx),
            KeyCode::Char(']') => self.switch_sub_tab(self.sub_tab.next(), tx),
            KeyCode::Char('j') | KeyCode::Down => self.scroll_detail_or_selection(1, tx),
            KeyCode::Char('k') | KeyCode::Up => self.scroll_detail_or_selection(-1, tx),
            KeyCode::Char('r') => self.refresh(tx),
            KeyCode::Char(' ') if self.sub_tab == GitSubTab::Files => {
                if let Some(idx) = self.file_state.selected()
                    && let Some(item) = self.files.get(idx).cloned()
                {
                    self.spawn_op(tx, async move {
                        toggle_stage(&item.path, item.is_staged()).await
                    });
                }
            }
            KeyCode::Char('a') if self.sub_tab == GitSubTab::Files => {
                self.spawn_op(tx, stage_all());
            }
            KeyCode::Char('u') if self.sub_tab == GitSubTab::Files => {
                self.spawn_op(tx, unstage_all());
            }
            KeyCode::Char('h') if self.sub_tab == GitSubTab::Files => {
                self.open_hunk_stage(tx);
            }
            KeyCode::Char('b') if self.sub_tab == GitSubTab::Files => {
                self.open_blame(tx);
            }
            KeyCode::Char('X') if self.sub_tab == GitSubTab::Files => {
                if let Some(idx) = self.file_state.selected()
                    && let Some(item) = self.files.get(idx)
                {
                    self.input_mode = GitInputMode::ConfirmDiscard {
                        path: item.path.clone(),
                        untracked: item.is_untracked(),
                    };
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Branches => {
                if let Some(idx) = self.branch_state.selected()
                    && let Some(b) = self.branches.get(idx).cloned()
                    && !b.is_current
                {
                    self.spawn_op(tx, async move { checkout_branch(&b.name).await });
                }
            }
            KeyCode::Char('n') if self.sub_tab == GitSubTab::Branches => {
                self.input_mode = GitInputMode::NewBranchPrompt {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('Y') if matches!(self.sub_tab, GitSubTab::Log | GitSubTab::Graph) => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.spawn_op(tx, async move { cherry_pick(&hash).await });
                }
            }
            KeyCode::Char('R') if matches!(self.sub_tab, GitSubTab::Log | GitSubTab::Graph) => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.spawn_op(tx, async move { revert(&hash).await });
                }
            }
            KeyCode::Char('i') if matches!(self.sub_tab, GitSubTab::Log | GitSubTab::Graph) => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.start_rebase_for(&hash, tx);
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Worktrees => {
                if let Some(w) = self.selected_worktree()
                    && !w.is_current
                {
                    self.register_repo(w.path.clone());
                    self.spawn_op(tx, async move { switch_repo(&w.path).await });
                }
            }
            KeyCode::Char('a') if self.sub_tab == GitSubTab::Worktrees => {
                self.input_mode = GitInputMode::NewWorktreePrompt {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('d') if self.sub_tab == GitSubTab::Worktrees => {
                if let Some(w) = self.selected_worktree()
                    && !w.is_current
                {
                    self.input_mode = GitInputMode::ConfirmRemoveWorktree { path: w.path };
                }
            }
            KeyCode::Char('c') => {
                self.input_mode = GitInputMode::CommitPrompt {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('s') => {
                self.input_mode = GitInputMode::StashPrompt {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('p') => {
                if self.focus == GitFocus::Detail && self.detail_pages > 1 {
                    self.prev_detail_page();
                } else {
                    let _ = tx.send(Action::Notify {
                        message: "Running git pull...".to_string(),
                        is_error: false,
                    });
                    self.spawn_op(tx, pull());
                }
            }
            KeyCode::Char('P') => {
                let _ = tx.send(Action::Notify {
                    message: "Running git push...".to_string(),
                    is_error: false,
                });
                self.spawn_op(tx, push());
            }
            KeyCode::Char('n') => {
                if self.focus == GitFocus::Detail && self.detail_pages > 1 {
                    self.next_detail_page();
                }
            }
            KeyCode::Char('C') => {
                let path = self
                    .files
                    .iter()
                    .find(|f| f.is_conflicted())
                    .map(|f| f.path.clone());
                if let Some(path) = path {
                    self.input_mode = GitInputMode::ConflictMenu { path };
                } else {
                    let _ = tx.send(Action::Notify {
                        message: "No conflicted files to resolve".to_string(),
                        is_error: false,
                    });
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Files => {
                if let Some(idx) = self.file_state.selected()
                    && let Some(f) = self.files.get(idx).cloned()
                    && f.is_conflicted()
                {
                    self.input_mode = GitInputMode::ConflictMenu { path: f.path };
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Stashes => {
                if let Some(idx) = self.stash_state.selected()
                    && let Some(s) = self.stashes.get(idx).cloned()
                {
                    self.spawn_op(tx, async move { apply_stash(s.index).await });
                }
            }
            KeyCode::Char('u') if self.sub_tab == GitSubTab::Stashes => {
                if let Some(idx) = self.stash_state.selected()
                    && let Some(s) = self.stashes.get(idx).cloned()
                {
                    self.spawn_op(tx, async move { pop_stash(s.index).await });
                }
            }
            KeyCode::Char('d') if self.sub_tab == GitSubTab::Stashes => {
                if let Some(idx) = self.stash_state.selected()
                    && let Some(s) = self.stashes.get(idx).cloned()
                {
                    self.input_mode = GitInputMode::ConfirmDropStash { index: s.index };
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        let Action::Git(g_action) = action else {
            return;
        };

        match g_action {
            GitAction::SnapshotLoaded(Ok(snap)) => {
                self.apply_snapshot(snap.clone(), tx);
            }
            GitAction::SnapshotLoaded(Err(err)) => {
                self.is_repo = false;
                self.repo_error = Some(err.clone());
            }
            GitAction::DetailLoaded(Ok(text)) => {
                self.detail_text = text.clone();
                self.detail_page = 0;
                self.detail_scroll = 0;
                self.recalc_detail_pages();
            }
            GitAction::DetailLoaded(Err(err)) => {
                self.detail_text = format!("Error: {err}");
                self.detail_page = 0;
                self.detail_scroll = 0;
                self.recalc_detail_pages();
            }
            GitAction::HunkDiffLoaded {
                path,
                staged,
                result,
            } => match result {
                Ok(files) => {
                    self.detail_text = String::new();
                    self.file_view = hunk_view_from(*staged, files.clone(), true);
                    let summary = format!(
                        "Hunk staging: {path} ({} hunks)",
                        files.first().map(|f| f.hunks.len()).unwrap_or(0)
                    );
                    self.detail_text = summary;
                    self.recalc_detail_pages();
                }
                Err(err) => {
                    self.file_view = GitFileView::Diff;
                    let _ = tx.send(Action::Notify {
                        message: err.clone(),
                        is_error: true,
                    });
                }
            },
            GitAction::BlameLoaded { path, result } => match result {
                Ok(lines) => {
                    self.file_view = GitFileView::Blame {
                        path: path.clone(),
                        lines: lines.clone(),
                        scroll: 0,
                        selected: 0,
                    };
                    self.detail_text = String::new();
                    self.recalc_detail_pages();
                }
                Err(err) => {
                    self.file_view = GitFileView::Diff;
                    let _ = tx.send(Action::Notify {
                        message: err.clone(),
                        is_error: true,
                    });
                }
            },
            GitAction::RebaseTodoLoaded(Ok((base, items))) => {
                self.input_mode = GitInputMode::InteractiveRebase {
                    base: base.clone(),
                    items: items.clone(),
                    selected: 0,
                };
            }
            GitAction::RebaseTodoLoaded(Err(err)) => {
                let _ = tx.send(Action::Notify {
                    message: err.clone(),
                    is_error: true,
                });
            }
            GitAction::OperationFinished(Ok(msg)) => {
                let _ = tx.send(Action::Notify {
                    message: msg.clone(),
                    is_error: false,
                });
                self.refresh(tx);
            }
            GitAction::OperationFinished(Err(err)) => {
                let _ = tx.send(Action::Notify {
                    message: err.clone(),
                    is_error: true,
                });
            }
        }
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_git(self, frame, area);
    }

    fn handle_mouse(&mut self, _mouse: MouseEvent, _tx: &mpsc::UnboundedSender<Action>) {}

    fn handle_click(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        self.handle_click_event(kind, a, b, double, tx);
    }

    fn focus_context(&self) -> Option<String> {
        let mut parts = vec![self.sub_tab.key().to_string(), self.focus.key().to_string()];
        if self.sub_tab == GitSubTab::Files {
            parts.push(self.file_view.label().to_string());
        }
        if !matches!(self.input_mode, GitInputMode::Normal) {
            parts.push("Modal".to_string());
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("F/B/L/G/S/W", "Files/Branches/Log/Graph/Stashes/Worktrees"),
            ("Space/a/u", "Stage/StageAll/Reset"),
            ("h", "Hunk/Line staging"),
            ("b", "Line blame"),
            ("c", "Commit"),
            ("i", "Interactive rebase"),
            ("Y/R", "Cherry-pick/Revert"),
            ("Enter", "Checkout/Switch worktree/Apply stash"),
            ("C", "Resolve conflict"),
            ("X", "Discard"),
        ]
    }
}

impl GitModule {
    fn switch_sub_tab(&mut self, tab: GitSubTab, tx: &mpsc::UnboundedSender<Action>) {
        self.sub_tab = tab;
        self.focus = GitFocus::List;
        if tab != GitSubTab::Files {
            self.file_view = GitFileView::Diff;
        }
        self.load_selected_detail(tx);
    }

    fn scroll_detail_or_selection(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        if self.focus == GitFocus::Detail {
            if delta >= 0 {
                let step = delta.min(u16::MAX as isize) as u16;
                self.detail_scroll = self.detail_scroll.saturating_add(step);
            } else {
                let step = (-delta).min(u16::MAX as isize) as u16;
                self.detail_scroll = self.detail_scroll.saturating_sub(step);
            }
        } else {
            self.move_selection(delta, tx);
        }
    }

    fn start_rebase_for(&self, hash: &str, tx: &mpsc::UnboundedSender<Action>) {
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

    fn handle_file_view_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        match &self.file_view {
            GitFileView::Diff => false,
            GitFileView::Blame { .. } => match key.code {
                KeyCode::Esc | KeyCode::Char('b') => {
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
                _ => false,
            },
            GitFileView::HunkStage { .. } => match key.code {
                KeyCode::Esc | KeyCode::Char('h') => {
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
                KeyCode::Char('J') => {
                    self.change_hunk(1);
                    true
                }
                KeyCode::Char('K') => {
                    self.change_hunk(-1);
                    true
                }
                KeyCode::Char('t') => {
                    self.toggle_hunk_scope(tx);
                    true
                }
                KeyCode::Char('d') => {
                    if let GitFileView::HunkStage { staged, .. } = &mut self.file_view {
                        *staged = !*staged;
                    }
                    if let Some(idx) = self.file_state.selected()
                        && let Some(item) = self.files.get(idx).cloned()
                    {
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
                KeyCode::Char(' ') | KeyCode::Enter => {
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
                _ => false,
            },
        }
    }

    /// Returns true when a modal consumed the key event.
    fn handle_modal_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        match &mut self.input_mode {
            GitInputMode::Normal => false,
            GitInputMode::CommitPrompt { buffer } => {
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(msg) = outcome {
                        self.spawn_op(tx, async move { commit(&msg).await });
                    }
                }
                true
            }
            GitInputMode::StashPrompt { buffer } => {
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(msg) = outcome {
                        self.spawn_op(tx, async move { push_stash(&msg).await });
                    }
                }
                true
            }
            GitInputMode::NewBranchPrompt { buffer } => {
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(name) = outcome {
                        self.spawn_op(tx, async move { create_branch(&name).await });
                    }
                }
                true
            }
            GitInputMode::NewWorktreePrompt { buffer } => {
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(path) = outcome {
                        let path = path.trim().to_string();
                        if !path.is_empty() {
                            self.register_repo(path.clone());
                            self.spawn_op(tx, async move { add_worktree(&path, None).await });
                        }
                    }
                }
                true
            }
            GitInputMode::RewordPrompt {
                base,
                items,
                selected: _,
                buffer,
                index,
            } => {
                let outcome = prompt_outcome(key, buffer);
                let mut items = items.clone();
                let base = base.clone();
                let index = *index;
                if let Some(outcome) = outcome {
                    if let Some(msg) = outcome
                        && let Some(item) = items.get_mut(index)
                    {
                        item.action = REBASE_ACTION_REWORD;
                        item.message = Some(msg);
                    }
                    self.input_mode = GitInputMode::InteractiveRebase {
                        base,
                        items,
                        selected: index,
                    };
                }
                true
            }
            GitInputMode::ConfirmDiscard { path, untracked } => {
                let path = path.clone();
                let untracked = *untracked;
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { discard_file(&path, untracked).await });
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::ConfirmDropStash { index } => {
                let index = *index;
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { drop_stash(index).await });
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::ConfirmRemoveWorktree { path } => {
                let path = path.clone();
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { remove_worktree(&path).await });
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::ConflictMenu { path } => {
                let path = path.clone();
                match key.code {
                    KeyCode::Char('o') | KeyCode::Char('O') | KeyCode::Char('1') => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { checkout_ours(&path).await });
                    }
                    KeyCode::Char('t') | KeyCode::Char('T') | KeyCode::Char('2') => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { checkout_theirs(&path).await });
                    }
                    KeyCode::Char('m') | KeyCode::Char('M') | KeyCode::Char('3') => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { mark_resolved(&path).await });
                    }
                    KeyCode::Char('a') | KeyCode::Char('A') => {
                        self.input_mode = GitInputMode::Normal;
                        let merge = self.merge_in_progress;
                        let rebase = self.rebase_in_progress;
                        let cherry = self.cherry_pick_in_progress;
                        let revert = self.revert_in_progress;
                        self.spawn_op(tx, async move {
                            if merge {
                                abort_merge().await
                            } else if rebase {
                                abort_rebase().await
                            } else if cherry {
                                abort_cherry_pick().await
                            } else if revert {
                                abort_revert().await
                            } else {
                                Err(ERR_NO_OPERATION.to_string())
                            }
                        });
                    }
                    KeyCode::Char('c') | KeyCode::Char('C') => {
                        self.input_mode = GitInputMode::Normal;
                        let cherry = self.cherry_pick_in_progress;
                        let revert = self.revert_in_progress;
                        let rebase = self.rebase_in_progress;
                        self.spawn_op(tx, async move {
                            if cherry {
                                continue_cherry_pick().await
                            } else if revert {
                                continue_revert().await
                            } else if rebase {
                                continue_rebase().await
                            } else {
                                Err(ERR_NO_OPERATION.to_string())
                            }
                        });
                    }
                    KeyCode::Esc
                    | KeyCode::Char('q')
                    | KeyCode::Char('Q')
                    | KeyCode::Char('n')
                    | KeyCode::Char('N') => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::InteractiveRebase {
                base,
                items,
                selected,
            } => {
                let count = items.len();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        *selected = (*selected + 1).min(count.saturating_sub(1));
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        *selected = selected.saturating_sub(1);
                    }
                    KeyCode::Char('J') => {
                        if *selected + 1 < count {
                            items.swap(*selected, *selected + 1);
                            *selected += 1;
                        }
                    }
                    KeyCode::Char('K') => {
                        if *selected > 0 {
                            items.swap(*selected, *selected - 1);
                            *selected -= 1;
                        }
                    }
                    KeyCode::Char('p') => self.set_rebase_action(REBASE_ACTION_PICK),
                    KeyCode::Char('r') => self.set_rebase_action(REBASE_ACTION_REWORD),
                    KeyCode::Char('s') => self.set_rebase_action(REBASE_ACTION_SQUASH),
                    KeyCode::Char('f') => self.set_rebase_action(REBASE_ACTION_FIXUP),
                    KeyCode::Char('e') => self.set_rebase_action(REBASE_ACTION_EDIT),
                    KeyCode::Char('d') => self.set_rebase_action(REBASE_ACTION_DROP),
                    KeyCode::Char('w') => {
                        let idx = *selected;
                        let current = items
                            .get(idx)
                            .map(|i| i.message.clone().unwrap_or_default());
                        if let Some(buf) = current {
                            self.input_mode = GitInputMode::RewordPrompt {
                                base: base.clone(),
                                items: items.clone(),
                                selected: idx,
                                buffer: buf,
                                index: idx,
                            };
                        }
                    }
                    KeyCode::Enter => {
                        let base = base.clone();
                        let items = items.clone();
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move {
                            run_interactive_rebase(base.as_deref(), &items).await
                        });
                    }
                    _ => {}
                }
                true
            }
        }
    }

    fn set_rebase_action(&mut self, action: &'static str) {
        if let GitInputMode::InteractiveRebase {
            items, selected, ..
        } = &mut self.input_mode
            && let Some(item) = items.get_mut(*selected)
        {
            item.action = action;
            if action != REBASE_ACTION_REWORD {
                item.message = None;
            }
        }
    }
}

/// Outcome of a prompt key event: `None` = still editing, `Some(None)` = cancelled,
/// `Some(Some(value))` = submitted.
fn prompt_outcome(key: KeyEvent, buffer: &mut String) -> Option<Option<String>> {
    match key.code {
        KeyCode::Esc => Some(None),
        KeyCode::Enter => Some(Some(buffer.clone())),
        KeyCode::Backspace => {
            buffer.pop();
            None
        }
        KeyCode::Char(c) => {
            buffer.push(c);
            None
        }
        _ => None,
    }
}
