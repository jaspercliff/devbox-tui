use super::*;

impl GitModule {
    /// Returns true when a modal consumed the key event.
    pub(in crate::modules::git) fn handle_modal_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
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
}
