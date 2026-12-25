use super::*;
use crate::modules::git::client::{
    abort_merge, abort_rebase, apply_stash, checkout_branch, checkout_ours, checkout_theirs,
    commit, create_branch, discard_file, drop_stash, mark_resolved, pop_stash, pull, push,
    push_stash, stage_all,
    toggle_stage, unstage_all,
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
            | GitInputMode::NewBranchPrompt { .. } => VimMode::Insert,
            GitInputMode::ConfirmDiscard { .. }
            | GitInputMode::ConfirmDropStash { .. }
            | GitInputMode::ConflictMenu { .. } => VimMode::Command,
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
            _ => false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        match &mut self.input_mode {
            GitInputMode::CommitPrompt { buffer } => {
                match key.code {
                    KeyCode::Esc => self.input_mode = GitInputMode::Normal,
                    KeyCode::Enter => {
                        let msg = buffer.clone();
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { commit(&msg).await });
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) => buffer.push(c),
                    _ => {}
                }
                return;
            }
            GitInputMode::StashPrompt { buffer } => {
                match key.code {
                    KeyCode::Esc => self.input_mode = GitInputMode::Normal,
                    KeyCode::Enter => {
                        let msg = buffer.clone();
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { push_stash(&msg).await });
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) => buffer.push(c),
                    _ => {}
                }
                return;
            }
            GitInputMode::NewBranchPrompt { buffer } => {
                match key.code {
                    KeyCode::Esc => self.input_mode = GitInputMode::Normal,
                    KeyCode::Enter => {
                        let name = buffer.clone();
                        self.input_mode = GitInputMode::Normal;
                        self.spawn_op(tx, async move { create_branch(&name).await });
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) => buffer.push(c),
                    _ => {}
                }
                return;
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
                return;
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
                return;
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
                        self.spawn_op(tx, async move {
                            if merge {
                                abort_merge().await
                            } else if rebase {
                                abort_rebase().await
                            } else {
                                Err("No merge or rebase in progress to abort".to_string())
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
                return;
            }
            GitInputMode::Normal => {}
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

        // Ctrl+h / Ctrl+l direct window navigation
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
                _ => {}
            }
        }

        // Ctrl+d / Ctrl+u half-page scroll
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') => {
                    if self.focus == GitFocus::Detail {
                        self.detail_scroll = self.detail_scroll.saturating_add(12);
                    } else {
                        self.move_selection(10, tx);
                    }
                    return;
                }
                KeyCode::Char('u') => {
                    if self.focus == GitFocus::Detail {
                        self.detail_scroll = self.detail_scroll.saturating_sub(12);
                    } else {
                        self.move_selection(-10, tx);
                    }
                    return;
                }
                _ => {}
            }
        }

        // gg motion
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                if self.focus == GitFocus::Detail {
                    self.detail_scroll = 0;
                } else {
                    self.move_selection(-100_000, tx);
                }
                return;
            }
        }

        match key.code {
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => {
                if self.focus == GitFocus::Detail {
                    self.detail_scroll = self.detail_scroll.saturating_add(500);
                } else {
                    self.move_selection(100_000, tx);
                }
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    GitFocus::List => GitFocus::Detail,
                    GitFocus::Detail => GitFocus::List,
                };
            }
            KeyCode::Char('F') => {
                self.sub_tab = GitSubTab::Files;
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
            }
            KeyCode::Char('B') => {
                self.sub_tab = GitSubTab::Branches;
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
            }
            KeyCode::Char('L') => {
                self.sub_tab = GitSubTab::Log;
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
            }
            KeyCode::Char('S') => {
                self.sub_tab = GitSubTab::Stashes;
                self.focus = GitFocus::List;
                self.load_selected_detail(tx);
            }
            KeyCode::Char('[') => {
                self.sub_tab = match self.sub_tab {
                    GitSubTab::Files => GitSubTab::Stashes,
                    GitSubTab::Branches => GitSubTab::Files,
                    GitSubTab::Log => GitSubTab::Branches,
                    GitSubTab::Stashes => GitSubTab::Log,
                };
                self.load_selected_detail(tx);
            }
            KeyCode::Char(']') => {
                self.sub_tab = match self.sub_tab {
                    GitSubTab::Files => GitSubTab::Branches,
                    GitSubTab::Branches => GitSubTab::Log,
                    GitSubTab::Log => GitSubTab::Stashes,
                    GitSubTab::Stashes => GitSubTab::Files,
                };
                self.load_selected_detail(tx);
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if self.focus == GitFocus::Detail {
                    self.detail_scroll = self.detail_scroll.saturating_add(3);
                } else {
                    self.move_selection(1, tx);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.focus == GitFocus::Detail {
                    self.detail_scroll = self.detail_scroll.saturating_sub(3);
                } else {
                    self.move_selection(-1, tx);
                }
            }
            KeyCode::Char('r') => {
                self.refresh(tx);
            }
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
                    self.input_mode = GitInputMode::ConflictMenu {
                        path: f.path.clone(),
                    };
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
        if !matches!(self.input_mode, GitInputMode::Normal) {
            parts.push("Modal".to_string());
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("F/B/L/S", "Files/Branches/Log/Stashes"),
            ("Space", "Stage"),
            ("a/u", "StageAll/Reset"),
            ("c", "Commit"),
            ("s", "Stash push"),
            ("Enter", "Apply stash / Resolve conflict"),
            ("u/d", "Stash pop / drop"),
            ("n/p", "Diff page next/prev"),
            ("C", "Conflict resolve"),
            ("p/P", "Pull/Push"),
            ("X", "Discard"),
            ("C-hjkl", "Pane"),
        ]
    }
}
