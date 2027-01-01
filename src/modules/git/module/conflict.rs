use super::*;

impl GitModule {
    /// Conflict view keys: `[` / `]` pick a hunk; `h`/`l`/`b` take the left
    /// (ours) / right (theirs) / both sides into the middle Final Result pane;
    /// `Tab` cycles panes, `j`/`k` move the cursor; `e` edits the focused pane
    /// (Ours / Final Result / Theirs); `u` undoes the last choice; `Enter`
    /// applies (writes + stages) Final Result once every conflict hunk has been
    /// resolved.
    pub(in crate::modules::git) fn handle_conflict_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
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
    pub(in crate::modules::git) fn resolve_conflict_at(
        &mut self,
        hunk_index: usize,
        choice: ConflictChoice,
    ) -> bool {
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

    /// Undo the latest conflict resolution, warning when nothing is recorded.
    /// Works from either the file list or the detail pane while the three-pane
    /// conflict view is active so `u` never reaches the global unstaging path.
    pub(in crate::modules::git) fn undo_conflict_action(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if !self.undo_conflict() {
            let _ = tx.send(Action::Notify {
                message: MSG_CONFLICT_NOTHING_TO_UNDO.to_string(),
                is_error: false,
            });
        }
    }

    /// Move the cursor to the active conflict hunk when the Result pane is
    /// focused, so hunk navigation stays visible.
    pub(in crate::modules::git) fn sync_result_cursor_to_hunk(
        &mut self,
        hunks: &[super::compare::ConflictHunk],
    ) {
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

    pub(in crate::modules::git) fn set_rebase_action(&mut self, action: &'static str) {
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
