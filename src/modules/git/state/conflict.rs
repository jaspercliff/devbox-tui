use super::*;

impl GitModule {
    pub(crate) fn apply_conflict_sides(&mut self, sides: ConflictSides) {
        self.conflict_sides = Some(sides);
        self.reset_conflict_state();
        self.detail_scroll = 0;
        self.detail_horizontal_scroll = 0;
        self.detail_page = 0;
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
    }

    /// Refresh the Ours / Theirs sides of the conflict view while keeping the
    /// Final Result edits (and undo history) the user already made. Used when
    /// a reload arrives for the conflict view that is currently on screen.
    pub(crate) fn refresh_conflict_sides(&mut self, sides: ConflictSides) {
        if let Some(current) = &mut self.conflict_sides {
            if !self.conflict_ours_dirty {
                current.ours = sides.ours;
            }
            if !self.conflict_theirs_dirty {
                current.theirs = sides.theirs;
            }
        } else {
            self.apply_conflict_sides(sides);
            return;
        }
        self.clamp_conflict_cursor();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
        self.scroll_conflict_cursor_into_view();
    }

    /// Whether the conflict view currently on screen belongs to `path`.
    pub fn conflict_view_for(&self, path: &str) -> bool {
        self.conflict_sides
            .as_ref()
            .is_some_and(|sides| sides.path == path)
    }

    pub(crate) fn clear_conflict_sides(&mut self) {
        self.conflict_sides = None;
        self.reset_conflict_state();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
    }

    pub(crate) fn reset_conflict_state(&mut self) {
        self.conflict_hunk = 0;
        self.conflict_pane = ConflictPane::Ours;
        self.conflict_cursor = 0;
        self.conflict_ours_dirty = false;
        self.conflict_theirs_dirty = false;
        self.conflict_undo.clear();
        self.conflict_resolved.clear();
    }

    /// Number of rows in the currently focused conflict pane.
    pub fn conflict_pane_len(&self) -> usize {
        let Some(sides) = &self.conflict_sides else {
            return 0;
        };
        match self.conflict_pane {
            ConflictPane::Ours => sides.ours.len(),
            ConflictPane::Result => sides.result.len(),
            ConflictPane::Theirs => sides.theirs.len(),
        }
    }

    pub fn clamp_conflict_cursor(&mut self) {
        let len = self.conflict_pane_len();
        self.conflict_cursor = if len == 0 {
            0
        } else {
            self.conflict_cursor.min(len - 1)
        };
    }

    /// Keep the conflict cursor inside the visible viewport, switching pages
    /// when pagination is active.
    pub fn scroll_conflict_cursor_into_view(&mut self) {
        let viewport = self.detail_viewport_rows as usize;
        if viewport == 0 {
            return;
        }
        if self.detail_pages > 1 && self.detail_page_size > 0 {
            let page_size = self.detail_page_size as usize;
            let page = (self.conflict_cursor / page_size).min(self.detail_pages.saturating_sub(1));
            if page != self.detail_page {
                self.detail_page = page;
                self.detail_scroll = 0;
                self.invalidate_compare_cache();
            }
            let local = self
                .conflict_cursor
                .saturating_sub(self.detail_page * page_size);
            let scroll = self.detail_scroll as usize;
            if local < scroll {
                self.detail_scroll = local as u16;
            } else if local >= scroll + viewport {
                self.detail_scroll = (local + 1 - viewport) as u16;
            }
        } else {
            let scroll = self.detail_scroll as usize;
            if self.conflict_cursor < scroll {
                self.detail_scroll = self.conflict_cursor as u16;
            } else if self.conflict_cursor >= scroll + viewport {
                self.detail_scroll = (self.conflict_cursor + 1 - viewport) as u16;
            }
        }
        self.clamp_detail_scrolls();
    }

    pub fn move_conflict_cursor(&mut self, delta: isize) {
        let len = self.conflict_pane_len();
        if len == 0 {
            self.conflict_cursor = 0;
            return;
        }
        let next = (self.conflict_cursor as isize)
            .saturating_add(delta)
            .clamp(0, len as isize - 1) as usize;
        if next == self.conflict_cursor {
            return;
        }
        self.conflict_cursor = next;
        self.scroll_conflict_cursor_into_view();
        self.invalidate_compare_cache();
    }

    /// Select a pane and line row from a mouse click in the conflict view.
    /// Focusing the Result pane also selects the conflict hunk under the
    /// cursor so `h` / `l` / `b` act on the hunk the user clicked.
    pub fn select_conflict_row(&mut self, pane: ConflictPane, row: usize) {
        if self.conflict_sides.is_none() {
            return;
        }
        self.focus = GitFocus::Detail;
        self.conflict_pane = pane;
        self.conflict_cursor = row;
        self.clamp_conflict_cursor();
        if pane == ConflictPane::Result {
            let target = self.conflict_sides.as_ref().and_then(|sides| {
                let hunks = super::super::compare::parse_conflict_hunks(&sides.result);
                hunks.iter().position(|hunk| {
                    self.conflict_cursor >= hunk.start && self.conflict_cursor <= hunk.end
                })
            });
            if let Some(index) = target {
                self.conflict_hunk = index;
            }
        }
        self.invalidate_compare_cache();
    }

    pub fn cycle_conflict_pane(&mut self, forward: bool) {
        self.conflict_pane = if forward {
            self.conflict_pane.next()
        } else {
            self.conflict_pane.prev()
        };
        self.clamp_conflict_cursor();
        if self.conflict_pane == ConflictPane::Result
            && let Some(sides) = &self.conflict_sides
        {
            let hunks = super::super::compare::parse_conflict_hunks(&sides.result);
            if let Some(hunk) = hunks.get(self.conflict_hunk) {
                self.conflict_cursor = hunk.start;
            }
        }
        self.scroll_conflict_cursor_into_view();
        self.invalidate_compare_cache();
    }

    pub fn push_conflict_undo(&mut self) {
        let Some(sides) = &self.conflict_sides else {
            return;
        };
        self.conflict_undo.push(ConflictUndoState {
            ours: sides.ours.clone(),
            result: sides.result.clone(),
            theirs: sides.theirs.clone(),
            hunk: self.conflict_hunk,
            ours_dirty: self.conflict_ours_dirty,
            theirs_dirty: self.conflict_theirs_dirty,
            resolved: self.conflict_resolved.clone(),
        });
        if self.conflict_undo.len() > CONFLICT_UNDO_LIMIT {
            self.conflict_undo.remove(0);
        }
    }

    /// Restore the latest undo snapshot. Returns `false` when nothing is
    /// recorded.
    pub fn undo_conflict(&mut self) -> bool {
        let Some(state) = self.conflict_undo.pop() else {
            return false;
        };
        let Some(sides) = &mut self.conflict_sides else {
            return false;
        };
        sides.ours = state.ours;
        sides.result = state.result;
        sides.theirs = state.theirs;
        self.conflict_hunk = state.hunk;
        self.conflict_ours_dirty = state.ours_dirty;
        self.conflict_theirs_dirty = state.theirs_dirty;
        self.conflict_resolved = state.resolved;
        self.clamp_conflict_cursor();
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
        self.scroll_conflict_cursor_into_view();
        true
    }
}
