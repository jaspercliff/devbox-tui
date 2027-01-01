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

mod actions;
mod conflict;
mod modals;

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
            GitAction::AiTextChunk { seq, chunk } => {
                if self.ai_pending
                    && *seq == self.ai_request_seq
                    && let GitInputMode::Viewer { text, .. } = &mut self.input_mode
                {
                    if !text.is_empty() && !text.ends_with('\n') && !chunk.starts_with('\n') {
                        text.push('\n');
                    }
                    text.push_str(chunk);
                }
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
