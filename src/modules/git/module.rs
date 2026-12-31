use super::*;
use crate::modules::git::{
    ai::AiViewKind,
    client::{
        BranchKind, LogRefSide, LogScope, ResetMode, abort_cherry_pick, abort_merge, abort_rebase,
        abort_revert, accept_conflict_both, add_to_gitignore, add_worktree, apply_hunk_patch,
        apply_stash, apply_stash_file, auth_failure_details, checkout_branch, checkout_ours,
        checkout_remote_tracking, checkout_revision, checkout_tag, checkout_theirs, cherry_pick,
        commit, commit_and_push, commit_with, compare_with_current, continue_cherry_pick,
        continue_merge, continue_rebase, continue_revert, create_branch, create_branch_at,
        create_tag, delete_branch, delete_branch_force, delete_remote_branch, delete_tag,
        diff_with_working_tree, discard_file, drop_stash, fetch, fetch_repos, is_conflict_error,
        load_blame, load_hunk_diff, load_rebase_todo, mark_resolved, merge_ref, pop_stash, pull,
        pull_repos, push, push_force_lease, push_set_upstream, push_stash, rebase_onto,
        remove_worktree, rename_branch, reset_to, revert, revert_hunk_patch,
        run_interactive_rebase, stage_all, stash_show, switch_repo, toggle_stage, toggle_stage_dir,
        undo_last_commit, unstage_all, write_conflict_result,
    },
    compare::{
        AppliedSides, ConflictChoice, ConflictSide, parse_conflict_hunks, replace_conflict_hunk,
    },
    constants::*,
    state::hunk_view_from,
};
use crate::{
    action::{Action, GitAction},
    external_edit::ExternalEdit,
    modules::Module,
    modules::utils::tools::copy_error_to_clipboard,
    theme::VimMode,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use tokio::sync::mpsc;

/// Map a conflict-arrow click payload (`CONFLICT_SIDE_OURS` /
/// `CONFLICT_SIDE_THEIRS`) to the side it applies.
pub(crate) fn conflict_side_from_click(side: u16) -> Option<ConflictSide> {
    match side {
        CONFLICT_SIDE_OURS => Some(ConflictSide::Ours),
        CONFLICT_SIDE_THEIRS => Some(ConflictSide::Theirs),
        _ => None,
    }
}

impl Module for GitModule {
    fn title(&self) -> &'static str {
        "Git"
    }

    fn is_capturing_input(&self) -> bool {
        self.input_mode != GitInputMode::Normal
            || (self.sub_tab == GitSubTab::Files && self.focus == GitFocus::Message)
    }

    fn vim_mode(&self) -> VimMode {
        if self.sub_tab == GitSubTab::Files
            && self.focus == GitFocus::Message
            && self.input_mode == GitInputMode::Normal
        {
            return VimMode::Insert;
        }
        match self.input_mode {
            GitInputMode::Normal => VimMode::Normal,
            GitInputMode::CommitPrompt { .. }
            | GitInputMode::StashPrompt { .. }
            | GitInputMode::NewBranchPrompt { .. }
            | GitInputMode::RewordPrompt { .. }
            | GitInputMode::NewWorktreePrompt { .. }
            | GitInputMode::FilterPrompt { .. }
            | GitInputMode::RenameBranchPrompt { .. }
            | GitInputMode::NewTagPrompt { .. }
            | GitInputMode::NewBranchFromPrompt { .. }
            | GitInputMode::ConflictEdit { .. } => VimMode::Insert,
            GitInputMode::ConfirmDiscard { .. }
            | GitInputMode::ConfirmDropStash { .. }
            | GitInputMode::ConflictMenu { .. }
            | GitInputMode::NewChoiceMenu
            | GitInputMode::ConfirmRemoveWorktree { .. }
            | GitInputMode::ConfirmRemoveWorktreeAndDeleteBranch { .. }
            | GitInputMode::WorktreeError { .. }
            | GitInputMode::BranchError { .. }
            | GitInputMode::AuthError { .. }
            | GitInputMode::InteractiveRebase { .. }
            | GitInputMode::ResetMenu { .. }
            | GitInputMode::ConfirmUndoCommit
            | GitInputMode::ConfirmForcePush
            | GitInputMode::ConfirmSetUpstream { .. }
            | GitInputMode::Viewer { .. } => VimMode::Command,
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
                    self.spawn_remove_worktree(tx, path);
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
        if let Some(rest) = cmd.strip_prefix("ai ") {
            let kind = match rest.trim() {
                CMD_AI_EXPLAIN => Some(AiViewKind::Explain),
                CMD_AI_REVIEW => Some(AiViewKind::Review),
                CMD_AI_PR => Some(AiViewKind::Pr),
                _ => None,
            };
            match kind {
                Some(kind) => {
                    self.request_ai_view(kind, tx);
                }
                None => {
                    let _ = tx.send(Action::Notify {
                        message: ERR_AI_USAGE.to_string(),
                        is_error: true,
                    });
                }
            }
            return true;
        }
        if let Some(query) = cmd.strip_prefix("log ") {
            self.log_filter = query.trim().to_string();
            self.switch_sub_tab(GitSubTab::Log, tx);
            self.reload_log(tx);
            return true;
        }
        match cmd {
            "r" | "refresh" => {
                self.refresh(tx);
                true
            }
            "fetch" => {
                self.spawn_op(tx, fetch());
                true
            }
            "log-clear" => {
                self.clear_log_scope(tx);
                true
            }
            "undo" => {
                self.input_mode = GitInputMode::ConfirmUndoCommit;
                true
            }
            "commit" => {
                self.cancel_ai();
                let buffer = self.default_commit_buffer();
                self.input_mode = GitInputMode::CommitPrompt { buffer };
                true
            }
            "pull" => {
                self.start_remote_op(tx, GitRemoteOp::Pull, pull());
                true
            }
            "push" => {
                self.start_remote_op(tx, GitRemoteOp::Push, push());
                true
            }
            "graph" | "g" => {
                self.log_mode = GitLogMode::Graph;
                self.switch_sub_tab(GitSubTab::Log, tx);
                true
            }
            CMD_LOG_TAB | CMD_LOG_TAB_ALIAS => {
                self.switch_sub_tab(GitSubTab::Log, tx);
                true
            }
            "worktrees" | "wt" => {
                self.set_sub_tab(GitSubTab::Worktrees);
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
                self.spawn_repo_statuses(tx);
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
                if let Some(item) = self.selected_file() {
                    self.open_blame_for(&item.path, tx);
                    return true;
                }
                false
            }
            "hunk" => {
                if let Some(item) = self.selected_file() {
                    self.open_hunk_stage_for(&item.path, item.is_staged(), tx);
                    return true;
                }
                false
            }
            CMD_TREE => {
                if !self.file_group_dirs {
                    self.toggle_file_grouping();
                }
                true
            }
            CMD_FLAT => {
                if self.file_group_dirs {
                    self.toggle_file_grouping();
                }
                true
            }
            _ => false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.handle_modal_key(key, tx) {
            return;
        }
        if !self.is_repo
            && key.code == KeyCode::Char('y')
            && let Some(reason) = self.repo_error.clone()
        {
            copy_error_to_clipboard(&reason, tx);
            return;
        }
        // Inline commit message editor (Files view): all keys are text input
        // except Ctrl+Enter (commit), Ctrl+G (AI draft) and Esc (leave).
        if self.sub_tab == GitSubTab::Files
            && self.focus == GitFocus::Message
            && self.input_mode == GitInputMode::Normal
        {
            self.handle_commit_message_key(key, tx);
            return;
        }

        // Stash detail: j/k walks changed files of the selected stash and
        // Space applies the highlighted file only (partial stash apply).
        if self.sub_tab == GitSubTab::Stashes
            && self.focus == GitFocus::Detail
            && !self.stash_files.is_empty()
        {
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    self.move_stash_file(1);
                    return;
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.move_stash_file(-1);
                    return;
                }
                KeyCode::Char(' ') => {
                    self.apply_selected_stash_file(tx);
                    return;
                }
                _ => {}
            }
        }

        // Ctrl+w pane navigation
        if self.pending_ctrl_w {
            self.pending_ctrl_w = false;
            match key.code {
                KeyCode::Char('h') => {
                    if self.focus == GitFocus::Detail {
                        self.focus = GitFocus::List;
                    } else {
                        self.focus_sidebar_pane(tx);
                    }
                }
                KeyCode::Char('l') => self.focus = GitFocus::Detail,
                KeyCode::Char('w') => {
                    self.focus = match self.focus {
                        GitFocus::List => GitFocus::Detail,
                        GitFocus::Detail => GitFocus::List,
                        GitFocus::Message => GitFocus::List,
                    };
                }
                _ => {}
            }
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('w') {
            self.pending_ctrl_w = true;
            self.pending_g = false;
            self.pending_d = false;
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('h') => {
                    if self.focus == GitFocus::Detail {
                        self.focus = GitFocus::List;
                    } else {
                        self.focus_sidebar_pane(tx);
                    }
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

        // `dd` operator: discard file / drop stash / remove worktree.
        if self.pending_d {
            self.pending_d = false;
            if key.code == KeyCode::Char('d') {
                self.confirm_delete_selected(tx);
            }
            return;
        }

        // gg motion
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.scroll_detail_or_selection(-100_000, tx);
                return;
            }
        }

        // Conflict per-hunk resolution keys in the Files detail pane.
        if self.sub_tab == GitSubTab::Files
            && self.focus == GitFocus::Detail
            && self.conflict_sides.is_some()
            && self.handle_conflict_key(key, tx)
        {
            return;
        }

        // Hunk staging & blame take priority when focused in Files detail pane.
        if self.sub_tab == GitSubTab::Files
            && self.focus == GitFocus::Detail
            && self.handle_file_view_key(key, tx)
        {
            return;
        }

        // In the Log detail pane, j/k walks the selected commit's changed files
        // (the right compare pane scrolls with Ctrl+d/u, n/N and the wheel).
        if self.sub_tab == GitSubTab::Log
            && self.focus == GitFocus::Detail
            && self.handle_log_detail_key(key, tx)
        {
            return;
        }

        // IDEA next/previous change block navigation in any diff detail pane.
        if self.focus == GitFocus::Detail && key.code == KeyCode::F(7) {
            let direction = if key.modifiers.contains(KeyModifiers::SHIFT) {
                -1
            } else {
                1
            };
            self.jump_hunk(direction);
            return;
        }

        match key.code {
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => self.scroll_detail_or_selection(100_000, tx),
            KeyCode::Char(' ') => self.handle_select_key(tx),
            KeyCode::Char('d') => {
                if self.sub_tab == GitSubTab::Branches {
                    self.delete_selected_branch(tx);
                } else {
                    self.pending_d = true;
                }
            }
            KeyCode::Char('x') => self.confirm_delete_selected(tx),
            KeyCode::Char('F') => {
                if self.sub_tab == GitSubTab::Worktrees {
                    let repos = self.registered_repos.clone();
                    self.spawn_op(tx, async move { fetch_repos(&repos).await });
                } else {
                    self.spawn_op(tx, fetch());
                }
            }
            KeyCode::Char('/') if matches!(self.sub_tab, GitSubTab::Branches | GitSubTab::Log) => {
                self.open_filter_prompt();
            }
            KeyCode::Tab => self.cycle_focus(),
            KeyCode::Left | KeyCode::Right if self.focus == GitFocus::Detail => {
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
                self.scroll_detail_horizontal(delta);
            }
            KeyCode::Char('0') | KeyCode::Home if self.focus == GitFocus::Detail => {
                self.detail_horizontal_scroll = 0;
            }
            KeyCode::Char('$') | KeyCode::End if self.focus == GitFocus::Detail => {
                self.detail_horizontal_scroll = self.max_detail_horizontal_scroll();
            }
            KeyCode::Char('1') => self.switch_sub_tab(GitSubTab::Files, tx),
            KeyCode::Char('2') => self.switch_sub_tab(GitSubTab::Branches, tx),
            KeyCode::Char('3') => self.switch_sub_tab(GitSubTab::Log, tx),
            KeyCode::Char('4') => self.switch_sub_tab(GitSubTab::Stashes, tx),
            KeyCode::Char('5') => self.switch_sub_tab(GitSubTab::Worktrees, tx),
            KeyCode::Char('v') if self.sub_tab == GitSubTab::Log => self.toggle_log_ref_side(tx),
            KeyCode::Char('m') if self.sub_tab == GitSubTab::Log => self.toggle_log_mode(tx),
            KeyCode::Char('[') => self.switch_sub_tab(self.sub_tab.prev(), tx),
            KeyCode::Char(']') => self.switch_sub_tab(self.sub_tab.next(), tx),
            KeyCode::Char('j') | KeyCode::Down => self.scroll_detail_or_selection(1, tx),
            KeyCode::Char('k') | KeyCode::Up => self.scroll_detail_or_selection(-1, tx),
            KeyCode::Char('c') => {
                self.cancel_ai();
                let buffer = self.default_commit_buffer();
                self.input_mode = GitInputMode::CommitPrompt { buffer };
            }
            KeyCode::Char('S') => {
                self.input_mode = GitInputMode::StashPrompt {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('p') => {
                if self.sub_tab == GitSubTab::Worktrees {
                    let repos = self.registered_repos.clone();
                    self.start_remote_op(
                        tx,
                        GitRemoteOp::Pull,
                        async move { pull_repos(&repos).await },
                    );
                } else {
                    self.start_remote_op(tx, GitRemoteOp::Pull, pull());
                }
            }
            KeyCode::Char('P') => {
                self.start_remote_op(tx, GitRemoteOp::Push, push());
            }
            KeyCode::Char('r') => self.refresh(tx),
            KeyCode::Char('C') => self.resolve_conflict(tx),
            KeyCode::Char('a') if self.sub_tab == GitSubTab::Files => {
                self.spawn_op(tx, stage_all());
            }
            KeyCode::Char('a') if self.sub_tab == GitSubTab::Log => {
                self.toggle_log_user_scope(tx);
            }
            KeyCode::Char('u') if self.sub_tab == GitSubTab::Files => {
                if self.conflict_sides.is_some()
                    || self
                        .selected_file()
                        .is_some_and(|item| item.is_conflicted())
                {
                    // Never let `u` fall through to `git reset` while a conflict
                    // is on screen: that wipes the unmerged index entries and
                    // turns the three-pane view into a plain comparison.
                    self.undo_conflict_action(tx);
                } else {
                    self.spawn_op(tx, unstage_all());
                }
            }
            KeyCode::Char('u') if self.sub_tab == GitSubTab::Log => {
                self.input_mode = GitInputMode::ConfirmUndoCommit;
            }
            KeyCode::Char('e') if self.sub_tab == GitSubTab::Files => {
                if let Some(f) = self.selected_file() {
                    self.open_in_editor(&f.path, None, tx);
                }
            }
            KeyCode::Char('h') if self.sub_tab == GitSubTab::Files => {
                self.open_hunk_stage(tx);
            }
            KeyCode::Char('b') if self.sub_tab == GitSubTab::Files => {
                self.open_blame(tx);
            }
            KeyCode::Char('b') if self.sub_tab == GitSubTab::Log => {
                self.toggle_log_branch_scope(tx);
            }
            KeyCode::Char('H') if self.sub_tab == GitSubTab::Log => {
                self.toggle_log_reflog_scope(tx);
            }
            KeyCode::Char('B') if self.sub_tab == GitSubTab::Files => {
                self.toggle_inline_blame(tx);
            }
            KeyCode::Char('w') if self.sub_tab == GitSubTab::Files => {
                self.toggle_ignore_ws(tx);
            }
            KeyCode::Char('E') if self.sub_tab == GitSubTab::Files => {
                self.toggle_expanded_context(tx);
            }
            KeyCode::Char('A') if self.sub_tab == GitSubTab::Files => {
                self.toggle_amend(tx);
            }
            KeyCode::Char('U') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.input_mode = GitInputMode::ResetMenu { hash };
                }
            }
            KeyCode::Char('i') if self.sub_tab == GitSubTab::Files => {
                self.add_selected_to_gitignore(tx);
            }
            KeyCode::Char('i') if self.sub_tab == GitSubTab::Branches => {
                self.rebase_onto_selected_branch(tx);
            }
            KeyCode::Char('m') if self.sub_tab == GitSubTab::Branches => {
                self.merge_selected_branch(tx);
            }
            KeyCode::Char('t') if matches!(self.sub_tab, GitSubTab::Branches | GitSubTab::Log) => {
                self.open_new_tag_prompt();
            }
            KeyCode::Char('e') if self.sub_tab == GitSubTab::Log => {
                self.request_ai_view(AiViewKind::Explain, tx);
            }
            KeyCode::Char('E') if self.sub_tab == GitSubTab::Log => {
                self.request_ai_view(AiViewKind::Review, tx);
            }
            KeyCode::Char('D') if self.sub_tab == GitSubTab::Log => {
                self.request_ai_view(AiViewKind::Pr, tx);
            }
            KeyCode::Char('W') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.open_diff_viewer(MSG_DIFF_WITH_WORKING, tx, async move {
                        diff_with_working_tree(&hash).await
                    });
                }
            }
            KeyCode::Char('V') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.open_diff_viewer(MSG_COMPARE_WITH_CURRENT, tx, async move {
                        compare_with_current(&hash).await
                    });
                }
            }
            KeyCode::F(2) if self.sub_tab == GitSubTab::Branches => {
                self.open_rename_branch_prompt();
            }
            KeyCode::Char('T') if self.sub_tab == GitSubTab::Files => {
                let grouped = self.toggle_file_grouping();
                self.load_selected_detail(tx);
                let _ = tx.send(Action::Notify {
                    message: if grouped {
                        MSG_TREE_ON.to_string()
                    } else {
                        MSG_TREE_OFF.to_string()
                    },
                    is_error: false,
                });
            }
            KeyCode::Char('y') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.spawn_op(tx, async move { cherry_pick(&hash).await });
                }
            }
            KeyCode::Char('R') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.spawn_op(tx, async move { revert(&hash).await });
                }
            }
            KeyCode::Char('i') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.start_rebase_for(&hash, tx);
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Branches => {
                self.checkout_selected_branch(tx);
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Log => {
                if self.focus == GitFocus::List
                    && let Some(hash) = self.selected_commit_hash()
                {
                    self.spawn_op(tx, async move { checkout_revision(&hash).await });
                }
            }
            KeyCode::Char('n') if self.sub_tab == GitSubTab::Branches => {
                self.cancel_ai();
                self.input_mode = GitInputMode::NewChoiceMenu;
            }
            KeyCode::Char('o') if self.sub_tab == GitSubTab::Log => {
                if let Some(hash) = self.selected_commit_hash() {
                    self.input_mode = GitInputMode::NewBranchFromPrompt {
                        base: hash,
                        buffer: String::new(),
                    };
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
            KeyCode::Char('o') if self.sub_tab == GitSubTab::Worktrees => {
                self.input_mode = GitInputMode::NewWorktreePrompt {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('n') | KeyCode::PageDown => {
                if self.focus == GitFocus::Detail && self.detail_pages > 1 {
                    self.next_detail_page();
                }
            }
            KeyCode::Char('N') | KeyCode::PageUp => {
                if self.focus == GitFocus::Detail && self.detail_pages > 1 {
                    self.prev_detail_page();
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Files => {
                if let Some(path) = self.selected_dir() {
                    self.toggle_dir(&path);
                    self.load_selected_detail(tx);
                } else if let Some(f) = self.selected_file()
                    && f.is_conflicted()
                {
                    self.input_mode = GitInputMode::ConflictMenu { path: f.path };
                }
            }
            KeyCode::Enter if self.sub_tab == GitSubTab::Stashes => {
                if let Some(s) = self.selected_stash() {
                    self.spawn_op(tx, async move { apply_stash(s.index).await });
                }
            }
            KeyCode::Char('u') if self.sub_tab == GitSubTab::Stashes => {
                if let Some(s) = self.selected_stash() {
                    self.spawn_op(tx, async move { pop_stash(s.index).await });
                }
            }
            _ => {}
        }
    }

    fn on_tick(&mut self) {
        if self.remote_busy.is_some() {
            self.spinner_frame = (self.spinner_frame + 1) % GIT_SPINNER_FRAMES.len();
        }
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        if matches!(action, Action::Tick) {
            self.poll_external_edit(tx);
            return;
        }
        let Action::Git(g_action) = action else {
            return;
        };

        match g_action {
            GitAction::SnapshotLoaded(Ok(snap)) => {
                self.apply_snapshot(snap.clone(), tx);
            }
            GitAction::SnapshotLoaded(Err(err)) => {
                self.is_repo = false;
                self.pending_conflict_merge = false;
                self.repo_error = Some(err.clone());
            }
            GitAction::DetailLoaded(Ok(text)) => {
                self.detail_page = 0;
                self.detail_scroll = 0;
                self.set_detail_text(text.clone());
            }
            GitAction::DetailLoaded(Err(err)) => {
                self.detail_page = 0;
                self.detail_scroll = 0;
                self.set_detail_text(format!("{ERR_DETAIL_PREFIX}{err}"));
            }
            GitAction::CommitDetailLoaded { hash, result } => {
                if self.sub_tab != GitSubTab::Log
                    || self.selected_commit_hash().as_deref() != Some(hash.as_str())
                {
                    return;
                }
                match result {
                    Ok(detail) => self.apply_commit_detail(hash.clone(), detail.clone()),
                    Err(err) => {
                        self.reset_commit_detail();
                        self.commit_detail_hash = Some(hash.clone());
                        self.set_detail_text(format!("{ERR_DETAIL_PREFIX}{err}"));
                    }
                }
            }
            GitAction::ConflictSidesLoaded { path, result } => {
                let selected = self.selected_file().map(|f| f.path);
                if self.sub_tab == GitSubTab::Files && selected.as_deref() == Some(path.as_str()) {
                    match result {
                        Ok(sides) => {
                            if self.conflict_view_for(path) {
                                // Keep the resolution in progress; only the
                                // left / right panes are refreshed.
                                self.refresh_conflict_sides(sides.clone());
                            } else {
                                self.apply_conflict_sides(sides.clone());
                            }
                        }
                        Err(err) => {
                            if !self.conflict_view_for(path) {
                                self.clear_conflict_sides();
                            }
                            let _ = tx.send(Action::Notify {
                                message: err.clone(),
                                is_error: true,
                            });
                        }
                    }
                }
            }
            GitAction::HunkDiffLoaded {
                path,
                staged,
                result,
            } => match result {
                Ok(files) => {
                    self.file_view = hunk_view_from(*staged, files.clone(), true);
                    self.set_detail_text(
                        MSG_HUNK_STAGING.replace(PH_PATH, path).replace(
                            PH_HUNKS,
                            &files
                                .first()
                                .map(|f| f.hunks.len())
                                .unwrap_or(0)
                                .to_string(),
                        ),
                    );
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
                    self.set_detail_text(String::new());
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
            GitAction::OperationFinished(result) => {
                self.handle_operation_result(result.clone(), tx);
            }
            GitAction::RemoteOperationFinished(result) => {
                self.remote_busy = None;
                self.handle_operation_result(result.clone(), tx);
            }
            GitAction::WorktreeRemoveFinished { path, result } => match result {
                Ok(msg) => {
                    let _ = tx.send(Action::Notify {
                        message: msg.clone(),
                        is_error: false,
                    });
                    self.refresh(tx);
                }
                Err(reason) => {
                    self.input_mode = GitInputMode::WorktreeError {
                        path: path.clone(),
                        reason: reason.clone(),
                    };
                }
            },
            GitAction::BranchDeleteFinished { branch, result } => match result {
                Ok(msg) => {
                    let _ = tx.send(Action::Notify {
                        message: msg.clone(),
                        is_error: false,
                    });
                    self.refresh(tx);
                }
                Err(reason) => {
                    self.input_mode = GitInputMode::BranchError {
                        branch: branch.clone(),
                        reason: reason.clone(),
                    };
                }
            },
            GitAction::RefreshRequested => {
                self.refresh(tx);
            }
            GitAction::CommitMessageGenerated { seq, result } => {
                if !self.accept_ai_reply(*seq) {
                    return;
                }
                match result {
                    Ok(message) => {
                        if let GitInputMode::CommitPrompt { buffer } = &mut self.input_mode {
                            *buffer = message.clone();
                        } else if self.sub_tab == GitSubTab::Files {
                            self.commit_message = message.clone();
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Action::Notify {
                            message: err.clone(),
                            is_error: true,
                        });
                    }
                }
            }
            GitAction::BranchNameGenerated { seq, result } => {
                if !self.accept_ai_reply(*seq) {
                    return;
                }
                match result {
                    Ok(name) => {
                        if let GitInputMode::NewBranchPrompt { buffer } = &mut self.input_mode {
                            *buffer = name.clone();
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Action::Notify {
                            message: err.clone(),
                            is_error: true,
                        });
                    }
                }
            }
            GitAction::LogLoaded { seq, result } => {
                if *seq != self.log_request_seq {
                    return;
                }
                match result {
                    Ok(data) => self.apply_log_data(data.clone(), tx),
                    Err(err) => {
                        self.log_loading = false;
                        let _ = tx.send(Action::Notify {
                            message: err.clone(),
                            is_error: true,
                        });
                    }
                }
            }
            GitAction::StashFilesLoaded { index, result } => match result {
                Ok(files) => self.apply_stash_files(*index, files.clone(), tx),
                Err(err) => {
                    if let Some(s) = self.selected_stash()
                        && s.index == *index
                    {
                        let tx2 = tx.clone();
                        let index = *index;
                        tokio::spawn(async move {
                            let res = stash_show(index).await;
                            let _ = tx2.send(Action::Git(GitAction::DetailLoaded(res)));
                        });
                    }
                    let _ = tx.send(Action::Notify {
                        message: err.clone(),
                        is_error: true,
                    });
                }
            },
            GitAction::CommitHelpersLoaded { messages, template } => {
                self.commit_history = messages.clone();
                self.commit_history_idx = None;
                self.commit_template = template.clone();
            }
            GitAction::RepoStatusesLoaded(statuses) => {
                self.repo_statuses = statuses.clone();
            }
            GitAction::AiTextGenerated { seq, result } => {
                if !self.accept_ai_reply(*seq) {
                    return;
                }
                let still_viewer = matches!(self.input_mode, GitInputMode::Viewer { .. });
                match result {
                    Ok(text) => {
                        if let GitInputMode::Viewer { text: body, .. } = &mut self.input_mode {
                            *body = text.clone();
                        }
                    }
                    Err(err) => {
                        if still_viewer {
                            self.input_mode = GitInputMode::Normal;
                        }
                        let _ = tx.send(Action::Notify {
                            message: err.clone(),
                            is_error: true,
                        });
                    }
                }
            }
            GitAction::InlineBlameLoaded { path, result } => {
                if !self.inline_blame
                    || self.sub_tab != GitSubTab::Files
                    || self.inline_blame_path != *path
                {
                    return;
                }
                match result {
                    Ok(lines) => self.inline_blame_lines = lines.clone(),
                    Err(_) => self.inline_blame_lines.clear(),
                }
            }
            GitAction::DiffViewerLoaded { title, result } => {
                if !matches!(
                    &self.input_mode,
                    GitInputMode::Viewer { title: current, .. } if current == title
                ) {
                    return;
                }
                match result {
                    Ok(text) => {
                        if let GitInputMode::Viewer { text: body, .. } = &mut self.input_mode {
                            *body = text.clone();
                        }
                    }
                    Err(err) => {
                        self.input_mode = GitInputMode::Normal;
                        let _ = tx.send(Action::Notify {
                            message: err.clone(),
                            is_error: true,
                        });
                    }
                }
            }
        }
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_git(self, frame, area);
    }

    fn handle_mouse(&mut self, mouse: MouseEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.input_mode != GitInputMode::Normal {
            return;
        }
        let contains = |rect: Rect| {
            rect.width > 0
                && rect.height > 0
                && mouse.column >= rect.x
                && mouse.column < rect.x.saturating_add(rect.width)
                && mouse.row >= rect.y
                && mouse.row < rect.y.saturating_add(rect.height)
        };
        let over_commit_box = self.sub_tab == GitSubTab::Files && contains(self.commit_box_area);
        let over_detail = contains(self.detail_area);
        let over_log_files = self.sub_tab == GitSubTab::Log
            && self.commit_files_area.width > 0
            && self.commit_files_area.height > 0
            && mouse.column >= self.commit_files_area.x
            && mouse.column
                < self
                    .commit_files_area
                    .x
                    .saturating_add(self.commit_files_area.width)
            && mouse.row >= self.commit_files_area.y
            && mouse.row
                < self
                    .commit_files_area
                    .y
                    .saturating_add(self.commit_files_area.height);
        if over_commit_box {
            self.prefill_commit_template();
            self.focus = GitFocus::Message;
        } else if over_detail {
            self.focus = GitFocus::Detail;
        } else if self.detail_area.width > 0 {
            self.focus = GitFocus::List;
        }
        if over_commit_box {
            return;
        }
        match mouse.kind {
            MouseEventKind::ScrollUp if over_log_files => self.move_commit_file(-1),
            MouseEventKind::ScrollDown if over_log_files => self.move_commit_file(1),
            MouseEventKind::ScrollLeft if over_log_files => {
                self.scroll_commit_files_horizontal(-(CMP_HSCROLL_MOUSE_STEP as isize));
                return;
            }
            MouseEventKind::ScrollRight if over_log_files => {
                self.scroll_commit_files_horizontal(CMP_HSCROLL_MOUSE_STEP as isize);
                return;
            }
            _ => {}
        }
        if over_log_files {
            return;
        }
        let target_detail = if self.detail_area.width > 0 {
            over_detail
        } else {
            self.focus == GitFocus::Detail
        };
        match mouse.kind {
            MouseEventKind::ScrollLeft if target_detail => {
                self.scroll_detail_horizontal(-(CMP_HSCROLL_MOUSE_STEP as isize));
            }
            MouseEventKind::ScrollRight if target_detail => {
                self.scroll_detail_horizontal(CMP_HSCROLL_MOUSE_STEP as isize);
            }
            MouseEventKind::ScrollUp if target_detail => self.scroll_detail_vertical(-1),
            MouseEventKind::ScrollDown if target_detail => self.scroll_detail_vertical(1),
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let delta = if mouse.kind == MouseEventKind::ScrollUp {
                    -1
                } else {
                    1
                };
                self.move_selection(delta, tx);
            }
            _ => {}
        }
    }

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
        match self.sub_tab {
            GitSubTab::Files => match self.focus {
                GitFocus::List => KEYBINDINGS_FILES_LIST,
                GitFocus::Detail => KEYBINDINGS_FILES_DETAIL,
                GitFocus::Message => KEYBINDINGS_FILES_MESSAGE,
            },
            GitSubTab::Branches => KEYBINDINGS_BRANCHES,
            GitSubTab::Log => KEYBINDINGS_LOG,
            GitSubTab::Stashes => {
                if self.focus == GitFocus::Detail && !self.stash_files.is_empty() {
                    KEYBINDINGS_STASH_FILES
                } else {
                    KEYBINDINGS_STASHES
                }
            }
            GitSubTab::Worktrees => KEYBINDINGS_WORKTREES,
        }
    }
}

/// Resolve a repository-relative path and ask the host to open it in an
/// editor. Deleted / historical-only paths are reported instead of opening an
/// empty buffer.
fn send_open_editor(
    repo_root: &std::path::Path,
    path: &str,
    line: Option<u32>,
    tx: &mpsc::UnboundedSender<Action>,
) {
    let absolute = repo_root.join(path);
    if !absolute.is_file() {
        let _ = tx.send(Action::Notify {
            message: format!("{MSG_EDITOR_FILE_MISSING}{path}"),
            is_error: true,
        });
        return;
    }
    let _ = tx.send(Action::OpenCode {
        file: absolute.to_string_lossy().into_owned(),
        line,
        symbol: None,
        reload_git: true,
    });
}

impl GitModule {
    /// Handle any completed background operation, including stop of spinner.
    fn handle_operation_result(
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
    fn cycle_focus(&mut self) {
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
    fn open_in_editor(&self, path: &str, line: Option<u32>, tx: &mpsc::UnboundedSender<Action>) {
        let base = crate::modules::git::client::repo_dir();
        send_open_editor(&base, path, line, tx);
    }

    /// Inline commit message editor keys (IDEA-style box): printable chars and
    /// Enter edit multi-line text, Ctrl+S/Ctrl+Enter commits, Ctrl+P commits and
    /// pushes, ↑/↓ recall recent commit messages, Ctrl+G asks AI, Esc back.
    /// Hand a multi-line Git draft over to the external editor (`Ctrl+E`).
    fn open_text_in_editor(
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
    fn active_modal_edit_draft(&self) -> Option<(GitEditTarget, String)> {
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
    fn poll_external_edit(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn handle_commit_message_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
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
    fn recall_commit_history(&mut self, older: bool) {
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

    fn submit_commit_message(&mut self, tx: &mpsc::UnboundedSender<Action>, push_after: bool) {
        let message = self.commit_message.clone();
        self.run_commit(tx, &message, push_after);
    }

    /// Validate and launch a commit for `message` (shared by the inline box
    /// and the commit prompt modal). Honors `amend` and optional push.
    fn spawn_remove_worktree(&self, tx: &mpsc::UnboundedSender<Action>, path: String) {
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
    fn spawn_remove_worktree_and_delete_branch(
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

    fn run_commit(&mut self, tx: &mpsc::UnboundedSender<Action>, message: &str, push_after: bool) {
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
    fn handle_select_key(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn resolve_conflict(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn confirm_delete_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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
    fn focus_sidebar_pane(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let next = match self.sub_tab {
            GitSubTab::Files => GitSubTab::Branches,
            GitSubTab::Branches => self.sidebar_extra_tab(),
            _ => GitSubTab::Files,
        };
        self.switch_sub_tab(next, tx);
    }

    fn switch_sub_tab(&mut self, tab: GitSubTab, tx: &mpsc::UnboundedSender<Action>) {
        self.set_sub_tab(tab);
        self.focus = GitFocus::List;
        if tab != GitSubTab::Files {
            self.file_view = GitFileView::Diff;
        }
        self.load_selected_detail(tx);
    }

    fn scroll_detail_or_selection(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        if self.focus == GitFocus::Detail {
            self.scroll_detail_vertical(delta);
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
    fn handle_log_detail_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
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

    /// Returns true when a modal consumed the key event.
    fn handle_modal_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if self.input_mode != GitInputMode::Normal
            && key.modifiers.contains(KeyModifiers::CONTROL)
            && key.code == KeyCode::Char(KEY_OPEN_EDITOR)
            && let Some((target, draft)) = self.active_modal_edit_draft()
        {
            self.open_text_in_editor(target, &draft, tx);
            return true;
        }
        if self.input_mode != GitInputMode::Normal && crate::modules::ai::is_trigger_key(&key) {
            match &self.input_mode {
                GitInputMode::CommitPrompt { .. } => {
                    self.request_ai_commit_message(tx);
                    return true;
                }
                GitInputMode::NewBranchPrompt { .. } => {
                    self.request_ai_branch_name(tx);
                    return true;
                }
                _ => {}
            }
        }
        match &mut self.input_mode {
            GitInputMode::Normal => false,
            GitInputMode::CommitPrompt { buffer } => {
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    self.external_edit = None;
                    match outcome {
                        Some(msg) => self.run_commit(tx, &msg, false),
                        None => self.cancel_ai(),
                    }
                }
                true
            }
            GitInputMode::StashPrompt { buffer } => {
                if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
                    self.stash_include_untracked = !self.stash_include_untracked;
                    let message = if self.stash_include_untracked {
                        STASH_INCLUDE_UNTRACKED_ON
                    } else {
                        STASH_INCLUDE_UNTRACKED_OFF
                    };
                    let _ = tx.send(Action::Notify {
                        message: message.to_string(),
                        is_error: false,
                    });
                    return true;
                }
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(msg) = outcome {
                        let include_untracked = self.stash_include_untracked;
                        self.spawn_op(tx, async move { push_stash(&msg, include_untracked).await });
                    }
                }
                true
            }
            GitInputMode::NewBranchPrompt { buffer } => {
                if let Some(outcome) = prompt_outcome(key, buffer) {
                    self.input_mode = GitInputMode::Normal;
                    self.cancel_ai();
                    if let Some(name) = outcome {
                        self.spawn_op(tx, async move { create_branch(&name).await });
                    }
                }
                true
            }
            GitInputMode::NewChoiceMenu => {
                match key.code {
                    KeyCode::Char('b') | KeyCode::Char('B') => {
                        self.cancel_ai();
                        self.input_mode = GitInputMode::NewBranchPrompt {
                            buffer: String::new(),
                        };
                    }
                    KeyCode::Char('w') | KeyCode::Char('W') => {
                        self.cancel_ai();
                        self.input_mode = GitInputMode::NewWorktreePrompt {
                            buffer: String::new(),
                        };
                    }
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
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
            GitInputMode::FilterPrompt { target, buffer } => {
                let target = *target;
                match key.code {
                    KeyCode::Esc => {
                        self.apply_filter_buffer(target, String::new(), tx);
                        self.input_mode = GitInputMode::Normal;
                        let _ = tx.send(Action::Notify {
                            message: MSG_FILTER_CLEARED.to_string(),
                            is_error: false,
                        });
                    }
                    KeyCode::Enter => {
                        let value = buffer.clone();
                        let message = match target {
                            FilterTarget::Branch => format!("{MSG_BRANCH_FILTER}{value}"),
                            FilterTarget::Log => format!("{MSG_LOG_FILTER}{value}"),
                        };
                        self.input_mode = GitInputMode::Normal;
                        let _ = tx.send(Action::Notify {
                            message,
                            is_error: false,
                        });
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                        let value = buffer.clone();
                        self.apply_filter_buffer(target, value, tx);
                    }
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        self.apply_filter_buffer(target, String::new(), tx);
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        buffer.push(c);
                        let value = buffer.clone();
                        self.apply_filter_buffer(target, value, tx);
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::RenameBranchPrompt { old, buffer } => {
                let old = old.clone();
                let outcome = prompt_outcome(key, buffer);
                if let Some(outcome) = outcome {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(new) = outcome {
                        self.spawn_op(tx, async move { rename_branch(&old, &new).await });
                    }
                }
                true
            }
            GitInputMode::NewTagPrompt { base, buffer } => {
                let base = base.clone();
                let outcome = prompt_outcome(key, buffer);
                if let Some(outcome) = outcome {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(name) = outcome {
                        self.spawn_op(tx, async move { create_tag(&name, base.as_deref()).await });
                    }
                }
                true
            }
            GitInputMode::NewBranchFromPrompt { base, buffer } => {
                let base = base.clone();
                let outcome = prompt_outcome(key, buffer);
                if let Some(outcome) = outcome {
                    self.input_mode = GitInputMode::Normal;
                    if let Some(name) = outcome {
                        self.spawn_op(tx, async move { create_branch_at(&name, &base).await });
                    }
                }
                true
            }
            GitInputMode::ResetMenu { hash } => {
                let hash = hash.clone();
                let mode = match key.code {
                    KeyCode::Char('s') | KeyCode::Char('S') => Some(ResetMode::Soft),
                    KeyCode::Char('m') | KeyCode::Char('M') => Some(ResetMode::Mixed),
                    KeyCode::Char('h') | KeyCode::Char('H') => Some(ResetMode::Hard),
                    _ => None,
                };
                if let Some(mode) = mode {
                    self.input_mode = GitInputMode::Normal;
                    self.spawn_op(tx, async move { reset_to(&hash, mode).await });
                } else if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q')
                ) {
                    self.input_mode = GitInputMode::Normal;
                }
                true
            }
            GitInputMode::ConfirmUndoCommit => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async { undo_last_commit().await });
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::ConfirmForcePush => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.start_remote_op(tx, GitRemoteOp::Push, async {
                            push_force_lease().await
                        });
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::ConfirmSetUpstream { branch } => {
                let branch = branch.clone();
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.start_remote_op(tx, GitRemoteOp::Push, async move {
                            push_set_upstream(&branch).await
                        });
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::Viewer { text, scroll, .. } => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let max_scroll = text.lines().count().saturating_sub(1);
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.cancel_ai();
                        self.input_mode = GitInputMode::Normal;
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        *scroll = scroll.saturating_add(1).min(max_scroll);
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        *scroll = scroll.saturating_sub(1);
                    }
                    KeyCode::Char('d') if ctrl => {
                        *scroll = scroll.saturating_add(12).min(max_scroll);
                    }
                    KeyCode::Char('u') if ctrl => *scroll = scroll.saturating_sub(12),
                    KeyCode::PageDown => {
                        *scroll = scroll.saturating_add(24).min(max_scroll);
                    }
                    KeyCode::PageUp => *scroll = scroll.saturating_sub(24),
                    _ => {}
                }
                true
            }
            GitInputMode::ConflictEdit { path, pane, buffer } => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                match key.code {
                    KeyCode::Char('s') if ctrl => {
                        let path = path.clone();
                        let pane = *pane;
                        let lines: Vec<String> =
                            buffer.split('\n').map(|l| l.to_string()).collect();
                        self.input_mode = GitInputMode::Normal;
                        self.external_edit = None;
                        if self.conflict_sides.is_some() {
                            self.push_conflict_undo();
                            self.conflict_resolved.clear();
                            match pane {
                                ConflictPane::Ours => {
                                    let sides =
                                        self.conflict_sides.as_mut().expect("checked above");
                                    sides.ours = lines;
                                    self.conflict_ours_dirty = true;
                                }
                                ConflictPane::Theirs => {
                                    let sides =
                                        self.conflict_sides.as_mut().expect("checked above");
                                    sides.theirs = lines;
                                    self.conflict_theirs_dirty = true;
                                }
                                ConflictPane::Result => {
                                    let remaining = {
                                        let sides =
                                            self.conflict_sides.as_mut().expect("checked above");
                                        sides.result = lines;
                                        parse_conflict_hunks(&sides.result)
                                    };
                                    self.conflict_hunk = if remaining.is_empty() {
                                        0
                                    } else {
                                        self.conflict_hunk.min(remaining.len() - 1)
                                    };
                                }
                            }
                            self.clamp_conflict_cursor();
                            self.invalidate_compare_cache();
                            self.recalc_detail_pages();
                            self.scroll_conflict_cursor_into_view();
                            let _ = tx.send(Action::Notify {
                                message: format!(
                                    "{}{}",
                                    pane.label(),
                                    MSG_CONFLICT_EDIT_UPDATED_SUFFIX
                                ),
                                is_error: false,
                            });
                        } else {
                            self.spawn_op(
                                tx,
                                async move { write_conflict_result(&path, &lines).await },
                            );
                        }
                    }
                    KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                        self.external_edit = None;
                    }
                    KeyCode::Enter => buffer.push('\n'),
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) if !ctrl => buffer.push(c),
                    _ => {}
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
            GitInputMode::ConfirmRemoveWorktree { path, branch, .. } => {
                let path = path.clone();
                let branch = branch.clone();
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_remove_worktree(tx, path);
                    }
                    KeyCode::Char('d') if branch.is_some() => {
                        self.input_mode = GitInputMode::Normal;
                        if let Some(branch) = branch {
                            self.spawn_remove_worktree_and_delete_branch(tx, path, branch);
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::ConfirmRemoveWorktreeAndDeleteBranch { path, branch, .. } => {
                let path = path.clone();
                let branch = branch.clone();
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_remove_worktree_and_delete_branch(tx, path, branch);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                        self.input_mode = GitInputMode::Normal;
                    }
                    _ => {}
                }
                true
            }
            GitInputMode::WorktreeError { reason, .. }
            | GitInputMode::BranchError { reason, .. }
            | GitInputMode::AuthError { reason, .. } => {
                match key.code {
                    KeyCode::Char('y') => copy_error_to_clipboard(reason, tx),
                    KeyCode::Enter | KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char(' ') => {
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
                    KeyCode::Char('b') | KeyCode::Char('B') => {
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { accept_conflict_both(&path).await });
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
                        let merge = self.merge_in_progress;
                        let cherry = self.cherry_pick_in_progress;
                        let revert = self.revert_in_progress;
                        let rebase = self.rebase_in_progress;
                        self.spawn_op(tx, async move {
                            if merge {
                                continue_merge().await
                            } else if cherry {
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

    /// Apply a live filter buffer for the prompt target.
    fn apply_filter_buffer(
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

    fn clear_log_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn default_commit_buffer(&self) -> String {
        if self.commit_message.trim().is_empty() {
            self.commit_template.clone().unwrap_or_default()
        } else {
            self.commit_message.clone()
        }
    }

    pub(super) fn prefill_commit_template(&mut self) {
        if self.commit_message.is_empty()
            && let Some(template) = &self.commit_template
        {
            self.commit_message = template.clone();
        }
    }

    fn apply_selected_stash_file(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn delete_selected_branch(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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
    fn start_delete_branch(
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

    fn open_filter_prompt(&mut self) {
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

    fn add_selected_to_gitignore(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(path) = self.selected_gitignore_path() else {
            let _ = tx.send(Action::Notify {
                message: ERR_NO_FILE_SELECTED.to_string(),
                is_error: true,
            });
            return;
        };
        self.spawn_op(tx, async move { add_to_gitignore(&path).await });
    }

    fn toggle_inline_blame(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_ignore_ws(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_expanded_context(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_amend(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_log_ref_side(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_log_user_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_log_branch_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn toggle_log_reflog_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn rebase_onto_selected_branch(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn merge_selected_branch(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    fn open_new_tag_prompt(&mut self) {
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

    fn open_diff_viewer<F>(&mut self, title: &str, tx: &mpsc::UnboundedSender<Action>, fut: F)
    where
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

    fn open_rename_branch_prompt(&mut self) {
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

    fn checkout_selected_branch(&mut self, tx: &mpsc::UnboundedSender<Action>) {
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

    /// Conflict view keys: `[` / `]` pick a hunk; `h`/`l`/`b` take the left
    /// (ours) / right (theirs) / both sides into the middle Final Result pane;
    /// `Tab` cycles panes, `j`/`k` move the cursor; `e` edits the focused pane
    /// (Ours / Final Result / Theirs); `u` undoes the last choice; `Enter`
    /// applies (writes + stages) Final Result once every conflict hunk has been
    /// resolved.
    fn handle_conflict_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if self.conflict_sides.is_none() {
            return false;
        }
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_conflict_cursor(1);
                return true;
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_conflict_cursor(-1);
                return true;
            }
            KeyCode::Tab => {
                self.cycle_conflict_pane(true);
                return true;
            }
            KeyCode::BackTab => {
                self.cycle_conflict_pane(false);
                return true;
            }
            _ => {}
        }

        let Some((path, lines)) = self
            .conflict_sides
            .as_ref()
            .map(|sides| (sides.path.clone(), sides.result.clone()))
        else {
            return false;
        };
        let hunks = parse_conflict_hunks(&lines);
        match key.code {
            KeyCode::Char('[') => {
                if !hunks.is_empty() {
                    self.conflict_hunk = if self.conflict_hunk == 0 {
                        hunks.len() - 1
                    } else {
                        self.conflict_hunk - 1
                    };
                }
                self.sync_result_cursor_to_hunk(&hunks);
                self.invalidate_compare_cache();
                true
            }
            KeyCode::Char(']') => {
                if !hunks.is_empty() {
                    self.conflict_hunk = (self.conflict_hunk + 1) % hunks.len();
                }
                self.sync_result_cursor_to_hunk(&hunks);
                self.invalidate_compare_cache();
                true
            }
            KeyCode::Char('h')
            | KeyCode::Char('o')
            | KeyCode::Char('l')
            | KeyCode::Char('t')
            | KeyCode::Char('b') => {
                let choice = match key.code {
                    KeyCode::Char('h') | KeyCode::Char('o') => ConflictChoice::Ours,
                    KeyCode::Char('l') | KeyCode::Char('t') => ConflictChoice::Theirs,
                    _ => ConflictChoice::Both,
                };
                if !self.resolve_conflict_at(self.conflict_hunk, choice) {
                    let _ = tx.send(Action::Notify {
                        message: MSG_CONFLICT_EMPTY.to_string(),
                        is_error: false,
                    });
                }
                true
            }
            KeyCode::Char('u') => {
                self.undo_conflict_action(tx);
                true
            }
            KeyCode::Enter => {
                if !hunks.is_empty() {
                    let _ = tx.send(Action::Notify {
                        message: MSG_CONFLICT_UNRESOLVED
                            .replace(PH_HUNKS, &hunks.len().to_string()),
                        is_error: true,
                    });
                    return true;
                }
                self.conflict_sides = None;
                self.reset_conflict_state();
                self.invalidate_compare_cache();
                self.recalc_detail_pages();
                self.spawn_op(
                    tx,
                    async move { write_conflict_result(&path, &lines).await },
                );
                true
            }
            KeyCode::Char('e') => {
                let buffer = match self.conflict_pane {
                    ConflictPane::Ours => self
                        .conflict_sides
                        .as_ref()
                        .map(|sides| sides.ours.join("\n"))
                        .unwrap_or_default(),
                    ConflictPane::Result => lines.join("\n"),
                    ConflictPane::Theirs => self
                        .conflict_sides
                        .as_ref()
                        .map(|sides| sides.theirs.join("\n"))
                        .unwrap_or_default(),
                };
                self.input_mode = GitInputMode::ConflictEdit {
                    path,
                    pane: self.conflict_pane,
                    buffer,
                };
                true
            }
            _ => false,
        }
    }

    /// Resolve one conflict hunk (by current hunk index) into the Final
    /// Result, recording an undo snapshot first. Returns `false` when there is
    /// no hunk at `hunk_index`.
    fn resolve_conflict_at(&mut self, hunk_index: usize, choice: ConflictChoice) -> bool {
        let Some(sides) = &self.conflict_sides else {
            return false;
        };
        let lines = sides.result.clone();
        let hunks = parse_conflict_hunks(&lines);
        let Some(hunk) = hunks.get(hunk_index) else {
            return false;
        };
        let applied = match choice {
            ConflictChoice::Ours => AppliedSides::single(ConflictSide::Ours),
            ConflictChoice::Theirs => AppliedSides::single(ConflictSide::Theirs),
            ConflictChoice::Both => AppliedSides::both_ours_first(),
        };
        self.push_conflict_undo();
        let original: Vec<String> = lines[hunk.start..=hunk.end].to_vec();
        let replacement = applied.lines(hunk);
        let replacement_len = replacement.len();
        let resolved = replace_conflict_hunk(&lines, hunk, &replacement);
        let delta = resolved.len() as isize - lines.len() as isize;
        let ghost_start = hunk.start;
        let remaining = parse_conflict_hunks(&resolved);
        let has_remaining = !remaining.is_empty();
        if let Some(sides) = &mut self.conflict_sides {
            sides.result = resolved;
        }
        for ghost in &mut self.conflict_resolved {
            if ghost.start > ghost_start {
                ghost.start = (ghost.start as isize + delta).max(0) as usize;
            }
        }
        self.conflict_resolved.push(ResolvedConflictHunk {
            start: ghost_start,
            line_count: replacement_len,
            applied,
            original,
        });
        self.conflict_hunk = if has_remaining {
            hunk_index.min(remaining.len() - 1)
        } else {
            0
        };
        self.clamp_conflict_cursor();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
        self.scroll_conflict_cursor_into_view();
        true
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

    /// Undo the latest conflict resolution, warning when nothing is recorded.
    /// Works from either the file list or the detail pane while the three-pane
    /// conflict view is active so `u` never reaches the global unstaging path.
    fn undo_conflict_action(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if !self.undo_conflict() {
            let _ = tx.send(Action::Notify {
                message: MSG_CONFLICT_NOTHING_TO_UNDO.to_string(),
                is_error: false,
            });
        }
    }

    /// Move the cursor to the active conflict hunk when the Result pane is
    /// focused, so hunk navigation stays visible.
    fn sync_result_cursor_to_hunk(&mut self, hunks: &[super::compare::ConflictHunk]) {
        if self.conflict_pane != ConflictPane::Result {
            return;
        }
        self.conflict_cursor = hunks
            .get(self.conflict_hunk)
            .map(|hunk| hunk.start)
            .unwrap_or(0);
        self.clamp_conflict_cursor();
        self.scroll_conflict_cursor_into_view();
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
        // Control chords are shortcuts (e.g. Ctrl+G), never literal input.
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            buffer.push(c);
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod editor_open_tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "xdeck_git_editor_open_{}_{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_send_open_editor_sends_absolute_path() {
        let dir = temp_dir("absolute_path");
        std::fs::write(dir.join("a.rs"), "fn main() {}").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        send_open_editor(&dir, "a.rs", Some(3), &tx);
        match rx.try_recv().unwrap() {
            Action::OpenCode {
                file,
                line,
                symbol,
                reload_git,
            } => {
                assert_eq!(file, dir.join("a.rs").to_string_lossy());
                assert_eq!(line, Some(3));
                assert_eq!(symbol, None);
                assert!(reload_git);
            }
            other => panic!("unexpected action: {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_send_open_editor_rejects_missing_file() {
        let dir = temp_dir("missing_file");
        let (tx, mut rx) = mpsc::unbounded_channel();
        send_open_editor(&dir, "deleted.rs", None, &tx);
        match rx.try_recv().unwrap() {
            Action::Notify { message, is_error } => {
                assert!(is_error);
                assert!(message.contains("deleted.rs"));
            }
            other => panic!("unexpected action: {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
