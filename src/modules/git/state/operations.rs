use super::*;

impl GitModule {
    /// Consume `pending_conflict_merge` and focus the first conflicted file
    /// in the three-pane merge view. The caller loads its detail afterwards.
    pub(crate) fn prepare_conflict_merge_view(&mut self) {
        if !std::mem::take(&mut self.pending_conflict_merge) {
            return;
        }
        self.focus_first_conflict();
    }

    /// Select the first conflicted file in the three-pane merge view. Returns
    /// `false` when no conflicted file remains.
    pub(crate) fn focus_first_conflict(&mut self) -> bool {
        let Some(idx) = self.files.iter().position(|f| f.is_conflicted()) else {
            return false;
        };
        self.set_sub_tab(GitSubTab::Files);
        self.focus = GitFocus::Detail;
        self.file_view = GitFileView::Diff;
        self.file_state.select(self.row_for(idx));
        true
    }

    /// Open the hunk/line staging view for the selected file.
    pub(crate) fn open_hunk_stage(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.selected_file() else {
            return;
        };
        let staged = item.is_staged();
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
            let res = crate::modules::git::client::load_hunk_diff(&item.path, staged).await;
            let _ = tx.send(Action::Git(GitAction::HunkDiffLoaded {
                path: item.path,
                staged,
                result: res,
            }));
        });
    }

    /// Toggle between line-level and hunk-level staging in the hunk view.
    pub(crate) fn toggle_hunk_scope(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let GitFileView::HunkStage {
            staged,
            files,
            hunk_idx,
            line_idx,
            line_mode,
        } = &mut self.file_view
        {
            *line_mode = !*line_mode;
            if !*line_mode {
                // Hunk mode: pick the first change in the hunk for highlight.
                if let Some(first_change) = files
                    .first()
                    .and_then(|f| f.hunks.get(*hunk_idx))
                    .and_then(|h| h.lines.iter().position(|l| l.is_change()))
                {
                    *line_idx = first_change;
                }
            }
            let _ = (staged, tx);
        }
    }

    /// Return the `(patch, unstage, path)` for the current hunk/line selection.
    pub(crate) fn current_hunk_patch(&self) -> Option<(String, bool, String)> {
        let GitFileView::HunkStage {
            staged,
            files,
            hunk_idx,
            line_idx,
            line_mode,
        } = &self.file_view
        else {
            return None;
        };
        let file = files.first()?;
        let hunk = file.hunks.get(*hunk_idx)?;
        let (start, end) = if *line_mode {
            let (s, e) = hunk.window_for_line(*line_idx, HUNK_CONTEXT_LINES)?;
            (s, e)
        } else {
            (0, hunk.lines.len())
        };
        let patch = hunk.build_patch(&file.path, start, end)?;
        Some((patch, *staged, file.path.clone()))
    }

    pub(crate) fn select_hunk_line(&mut self, delta: isize) {
        if let GitFileView::HunkStage {
            files,
            hunk_idx,
            line_idx,
            ..
        } = &mut self.file_view
        {
            let Some(len) = files
                .first()
                .and_then(|f| f.hunks.get(*hunk_idx))
                .map(|h| h.lines.len())
            else {
                return;
            };
            if len == 0 {
                return;
            }
            *line_idx = ((*line_idx as isize + delta).clamp(0, len as isize - 1)) as usize;
        }
    }

    pub(crate) fn change_hunk(&mut self, delta: isize) {
        if let GitFileView::HunkStage {
            files, hunk_idx, ..
        } = &mut self.file_view
        {
            let len = files.first().map(|f| f.hunks.len()).unwrap_or(0);
            if len == 0 {
                return;
            }
            *hunk_idx = ((*hunk_idx as isize + delta).clamp(0, len as isize - 1)) as usize;
        }
    }

    pub(crate) fn open_blame(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(item) = self.selected_file() else {
            return;
        };
        let path = item.path;
        self.file_view = GitFileView::Blame {
            path: path.clone(),
            lines: Vec::new(),
            scroll: 0,
            selected: 0,
        };
        self.focus = GitFocus::Detail;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = crate::modules::git::client::load_blame(&path).await;
            let _ = tx.send(Action::Git(GitAction::BlameLoaded { path, result: res }));
        });
    }

    pub(crate) fn blame_scroll(&mut self, delta: isize) {
        if let GitFileView::Blame { scroll, .. } = &mut self.file_view {
            let next = (*scroll as isize).saturating_add(delta).max(0) as usize;
            *scroll = next;
        }
    }

    pub(crate) fn selected_worktree(&self) -> Option<WorktreeItem> {
        self.worktree_state
            .selected()
            .and_then(|i| self.worktrees.get(i))
            .cloned()
    }

    /// Move the detail view to the next (`direction > 0`) or previous change
    /// block, crossing pages when the current page is paginated.
    pub(crate) fn jump_hunk(&mut self, direction: isize) {
        if direction == 0 {
            return;
        }
        let anchors: Vec<usize> = if !self.compare_rows.is_empty() {
            self.compare_rows
                .iter()
                .enumerate()
                .filter(|(_, row)| {
                    row.kind == CompareRowKind::Section
                        && row
                            .section
                            .as_deref()
                            .is_some_and(|s| s.starts_with(CMP_MARKER_HUNK))
                })
                .map(|(idx, _)| idx)
                .collect()
        } else {
            self.detail_text
                .lines()
                .enumerate()
                .filter(|(_, line)| line.starts_with(MARKER_HUNK))
                .map(|(idx, _)| idx)
                .collect()
        };
        if anchors.is_empty() {
            return;
        }
        let page_start = if self.detail_pages > 1 {
            self.detail_page * self.detail_page_size as usize
        } else {
            0
        };
        let current = page_start + self.detail_scroll as usize;
        let target = if direction > 0 {
            anchors.iter().find(|&&idx| idx > current).copied()
        } else {
            anchors.iter().rev().find(|&&idx| idx < current).copied()
        };
        let Some(target) = target else {
            return;
        };
        if self.detail_pages > 1 && self.detail_page_size > 0 {
            let page = target / self.detail_page_size as usize;
            let offset = target % self.detail_page_size as usize;
            if page != self.detail_page {
                self.detail_page = page.min(self.detail_pages.saturating_sub(1));
                self.invalidate_compare_cache();
            }
            self.detail_scroll = offset.min(u16::MAX as usize) as u16;
        } else {
            self.detail_scroll = target.min(u16::MAX as usize) as u16;
        }
        self.clamp_detail_scrolls();
    }

    pub(crate) fn spawn_op<F>(&self, tx: &mpsc::UnboundedSender<Action>, fut: F)
    where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = fut.await;
            let _ = tx.send(Action::Git(GitAction::OperationFinished(res)));
        });
    }

    /// Start a push / pull in the background while the header shows a spinner.
    pub(crate) fn start_remote_op<F>(
        &mut self,
        tx: &mpsc::UnboundedSender<Action>,
        op: GitRemoteOp,
        fut: F,
    ) where
        F: std::future::Future<Output = Result<String, String>> + Send + 'static,
    {
        self.remote_busy = Some(op);
        self.spinner_frame = 0;
        let tx = tx.clone();
        tokio::spawn(async move {
            let res = fut.await;
            let _ = tx.send(Action::Git(GitAction::RemoteOperationFinished(res)));
        });
    }
}
