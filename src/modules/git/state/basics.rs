use super::*;

impl GitModule {
    pub fn new(tx: &mpsc::UnboundedSender<Action>) -> Self {
        let mut module = Self {
            is_repo: false,
            repo_error: None,
            repo_name: String::new(),
            branch: String::new(),
            registered_repos: Vec::new(),
            sub_tab: GitSubTab::Files,
            extra_sub_tab: GitSubTab::Log,
            log_mode: GitLogMode::Graph,
            focus: GitFocus::List,
            input_mode: GitInputMode::Normal,
            external_edit: None,
            file_view: GitFileView::Diff,
            files: Vec::new(),
            file_state: ListState::default(),
            branches: Vec::new(),
            remotes: Vec::new(),
            branch_state: ListState::default(),
            commits: Vec::new(),
            commit_state: ListState::default(),
            graph: Vec::new(),
            graph_state: ListState::default(),
            commit_files: Vec::new(),
            commit_file_state: ListState::default(),
            commit_detail_hash: None,
            commit_meta: None,
            commit_loading: false,
            commit_files_area: Rect::ZERO,
            commit_files_hscroll: 0,
            commit_files_max_width: 0,
            commit_message: String::new(),
            commit_box_area: Rect::ZERO,
            pending_commit_clear: false,
            stashes: Vec::new(),
            stash_state: ListState::default(),
            worktrees: Vec::new(),
            worktree_state: ListState::default(),
            merge_in_progress: false,
            rebase_in_progress: false,
            cherry_pick_in_progress: false,
            revert_in_progress: false,
            detail_text: String::new(),
            detail_scroll: 0,
            detail_horizontal_scroll: 0,
            detail_area: Rect::ZERO,
            detail_viewport_rows: 0,
            detail_code_width: 0,
            detail_max_line_width: 0,
            detail_page_size: CMP_DETAIL_DEFAULT_PAGE_SIZE,
            detail_page: 0,
            detail_pages: 1,
            compare_rows: Vec::new(),
            conflict_sides: None,
            compare_render_cache: CompareRenderCache::default(),
            file_group_dirs: false,
            collapsed_dirs: Vec::new(),
            file_rows: Vec::new(),
            pending_g: false,
            pending_d: false,
            pending_ctrl_w: false,
            ai_pending: false,
            ai_request_seq: 0,
            ahead: 0,
            behind: 0,
            last_fetch: None,
            branch_rows: Vec::new(),
            branch_filter: String::new(),
            log_scope: LogScope::All,
            log_ref_side: LogRefSide::Local,
            log_filter: String::new(),
            log_limit: LOG_LIMIT_DEFAULT,
            log_loading: false,
            log_request_seq: 0,
            amend: false,
            commit_history: Vec::new(),
            commit_history_idx: None,
            commit_template: None,
            ignore_ws: false,
            expanded_context: false,
            inline_blame: false,
            inline_blame_lines: Vec::new(),
            inline_blame_path: String::new(),
            stash_files: Vec::new(),
            stash_file_state: ListState::default(),
            stash_files_index: None,
            stash_include_untracked: false,
            conflict_hunk: 0,
            conflict_pane: ConflictPane::Ours,
            conflict_cursor: 0,
            conflict_ours_dirty: false,
            conflict_theirs_dirty: false,
            conflict_undo: Vec::new(),
            conflict_resolved: Vec::new(),
            pending_conflict_merge: false,
            repo_statuses: Vec::new(),
            remote_busy: None,
            spinner_frame: 0,
        };
        module.refresh(tx);
        module
    }

    pub fn conflicted_count(&self) -> usize {
        self.files.iter().filter(|f| f.is_conflicted()).count()
    }

    pub fn detail_line_count(&self) -> usize {
        self.detail_text.lines().count()
    }

    /// Number of aligned rows currently rendered in the detail pane.
    pub fn visible_line_count(&self) -> usize {
        if self.sub_tab == GitSubTab::Files
            && let Some(sides) = &self.conflict_sides
        {
            return sides.line_count();
        }
        if !self.compare_rows.is_empty() {
            return self.compare_rows.len();
        }
        self.detail_line_count()
    }

    /// Number of rows in the current detail page (before vertical scrolling).
    pub fn page_line_count(&self) -> usize {
        let total = self.visible_line_count();
        if self.detail_pages > 1 && self.detail_page_size > 0 {
            let start = (self.detail_page * self.detail_page_size as usize).min(total);
            (start + self.detail_page_size as usize).min(total) - start
        } else {
            total
        }
    }

    pub fn max_detail_horizontal_scroll(&self) -> u16 {
        if self.detail_code_width == 0 {
            return 0;
        }
        self.detail_max_line_width
            .saturating_sub(self.detail_code_width)
    }

    pub fn max_commit_files_hscroll(&self) -> u16 {
        if self.commit_files_area.width == 0 {
            return 0;
        }
        self.commit_files_max_width
            .saturating_sub(self.commit_files_area.width)
    }

    pub fn scroll_commit_files_horizontal(&mut self, delta: isize) {
        let max = self.max_commit_files_hscroll() as isize;
        let next = (self.commit_files_hscroll as isize + delta).clamp(0, max);
        self.commit_files_hscroll = next as u16;
    }

    pub fn set_commit_files_geometry(&mut self, area: Rect, max_width: u16) {
        self.commit_files_area = area;
        self.commit_files_max_width = max_width;
        self.commit_files_hscroll = self
            .commit_files_hscroll
            .min(self.max_commit_files_hscroll());
    }

    pub fn max_detail_vertical_scroll(&self) -> u16 {
        if self.detail_viewport_rows == 0 {
            return 0;
        }
        self.page_line_count()
            .saturating_sub(self.detail_viewport_rows as usize)
            .min(u16::MAX as usize) as u16
    }

    pub fn clamp_detail_scrolls(&mut self) {
        self.detail_scroll = self.detail_scroll.min(self.max_detail_vertical_scroll());
        self.detail_horizontal_scroll = self
            .detail_horizontal_scroll
            .min(self.max_detail_horizontal_scroll());
    }

    /// Update rendered detail geometry, adapt pagination to viewport height
    /// and clamp any out-of-range scroll offsets.
    pub fn set_detail_viewport(&mut self, area: Rect, viewport_rows: u16, code_width: u16) {
        self.detail_area = area;
        self.detail_viewport_rows = viewport_rows;
        self.detail_code_width = code_width;
        if viewport_rows > 0 {
            let page_size = viewport_rows.saturating_mul(CMP_DETAIL_PAGE_FACTOR);
            if self.detail_page_size != page_size {
                self.detail_page_size = page_size;
                self.invalidate_compare_cache();
                self.recalc_detail_pages();
            }
        }
        self.clamp_detail_scrolls();
    }

    /// Record the widest rendered code line in the current page.
    pub fn set_detail_max_line_width(&mut self, width: u16) {
        self.detail_max_line_width = width;
        self.clamp_detail_scrolls();
    }

    pub fn recalc_detail_pages(&mut self) {
        let lines = self.visible_line_count();
        if self.detail_page_size == 0 || lines <= self.detail_page_size as usize {
            self.detail_pages = 1;
            self.detail_page = 0;
        } else {
            self.detail_pages = lines.div_ceil(self.detail_page_size as usize).max(1);
            self.detail_page = self.detail_page.min(self.detail_pages - 1);
        }
        self.clamp_detail_scrolls();
    }

    /// Replace the detail text and refresh its side-by-side representation.
    pub fn set_detail_text(&mut self, text: String) {
        self.compare_rows = parse_compare_rows(&text);
        self.detail_text = text;
        self.detail_horizontal_scroll = 0;
        self.invalidate_compare_cache();
        self.recalc_detail_pages();
    }

    pub fn invalidate_compare_cache(&mut self) {
        self.compare_render_cache = CompareRenderCache::default();
    }
}
