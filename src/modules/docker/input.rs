use super::*;
use crate::modules::utils::tools::copy_error_to_clipboard;

const CONTAINER_STATE_RUNNING: &str = "running";
const NOTIFY_REFRESHING: &str = "Refreshing Docker state...";
const NOTIFY_NEED_RUNNING: &str = "Container must be running to exec shell";
const NOTIFY_NEED_RUNNING_EXEC: &str = "Container must be running to exec";
const SCROLL_STEP: u16 = 3;
const INSPECT_STEP: u16 = 2;
const PAGE_SCROLL_STEP: u16 = 12;
const EDGE_SCROLL_ADD: u16 = 500;
const EDGE_LIST_STEP: isize = 100_000;

const SUB_TABS: [DockerSubTab; 5] = [
    DockerSubTab::Containers,
    DockerSubTab::Images,
    DockerSubTab::Networks,
    DockerSubTab::Volumes,
    DockerSubTab::Compose,
];
const DETAIL_TABS: [DetailTab; 3] = [DetailTab::Logs, DetailTab::Inspect, DetailTab::Stats];

/// Delete the last word (and any trailing whitespace), like `<C-w>` in nvim.
fn pop_word(buffer: &mut String) {
    while buffer.ends_with(' ') {
        buffer.pop();
    }
    while let Some(ch) = buffer.chars().last() {
        if ch.is_whitespace() {
            break;
        }
        buffer.pop();
    }
}

impl DockerModule {
    /// nvim-style Normal mode: operations are direct keys (some scoped by focus),
    /// `dd` / `x` remove the selected resource.
    pub(super) fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.ai_viewer.is_some() {
            self.handle_ai_viewer_key(key, tx);
            return;
        }
        if self.confirm_modal.is_some() {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.execute_confirm(tx);
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_modal = None;
                }
                _ => {}
            }
            return;
        }

        if self.handle_modal_key(key, tx) {
            return;
        }

        if self.log_search_mode {
            match key.code {
                KeyCode::Esc => {
                    self.log_search.clear();
                    self.log_match_pos = None;
                    self.log_search_mode = false;
                }
                KeyCode::Enter => {
                    self.log_search_mode = false;
                    self.log_match_pos = None;
                    self.jump_log_match(true);
                }
                KeyCode::Backspace => {
                    self.log_search.pop();
                    self.log_match_pos = None;
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.log_search.clear();
                    self.log_match_pos = None;
                }
                KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    pop_word(&mut self.log_search);
                    self.log_match_pos = None;
                }
                KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.log_search.push(ch);
                    self.log_match_pos = None;
                }
                _ => {}
            }
            return;
        }

        if self.filter_mode {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.filter_mode = false;
                    self.move_selection(0, tx);
                }
                KeyCode::Backspace => {
                    self.filter_text.pop();
                    self.move_selection(0, tx);
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.filter_text.clear();
                    self.move_selection(0, tx);
                }
                KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    pop_word(&mut self.filter_text);
                    self.move_selection(0, tx);
                }
                KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.filter_text.push(ch);
                    self.move_selection(0, tx);
                }
                _ => {}
            }
            return;
        }

        if self.pending_ctrl_w {
            self.pending_ctrl_w = false;
            match key.code {
                KeyCode::Char('h') => self.focus = FocusPane::List,
                KeyCode::Char('l') => self.focus = FocusPane::Detail,
                KeyCode::Char('w') => {
                    self.focus = match self.focus {
                        FocusPane::List => FocusPane::Detail,
                        FocusPane::Detail => FocusPane::List,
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
                    self.focus = FocusPane::List;
                    return;
                }
                KeyCode::Char('l') => {
                    self.focus = FocusPane::Detail;
                    return;
                }
                KeyCode::Char('d') => {
                    if self.focus == FocusPane::Detail {
                        match self.detail_tab {
                            DetailTab::Logs => {
                                if self.sub_tab == DockerSubTab::Compose {
                                    self.compose_log_follow = false;
                                    self.compose_log_scroll =
                                        self.compose_log_scroll.saturating_add(PAGE_SCROLL_STEP);
                                } else {
                                    self.auto_follow = false;
                                    self.log_scroll =
                                        self.log_scroll.saturating_add(PAGE_SCROLL_STEP);
                                }
                            }
                            DetailTab::Inspect => {
                                self.inspect_scroll =
                                    self.inspect_scroll.saturating_add(PAGE_SCROLL_STEP);
                            }
                            DetailTab::Stats => {}
                        }
                    } else {
                        self.move_selection(PAGE_SCROLL_STEP as isize, tx);
                    }
                    return;
                }
                KeyCode::Char('u') => {
                    if self.focus == FocusPane::Detail {
                        match self.detail_tab {
                            DetailTab::Logs => {
                                if self.sub_tab == DockerSubTab::Compose {
                                    self.compose_log_follow = false;
                                    self.compose_log_scroll =
                                        self.compose_log_scroll.saturating_sub(PAGE_SCROLL_STEP);
                                } else {
                                    self.auto_follow = false;
                                    self.log_scroll =
                                        self.log_scroll.saturating_sub(PAGE_SCROLL_STEP);
                                }
                            }
                            DetailTab::Inspect => {
                                self.inspect_scroll =
                                    self.inspect_scroll.saturating_sub(PAGE_SCROLL_STEP);
                            }
                            DetailTab::Stats => {}
                        }
                    } else {
                        self.move_selection(-(PAGE_SCROLL_STEP as isize), tx);
                    }
                    return;
                }
                _ => {}
            }
        }

        // `dd` operator: remove the selected resource (with confirmation).
        if self.pending_d {
            self.pending_d = false;
            if key.code == KeyCode::Char('d') {
                self.confirm_delete_selected(tx);
            }
            return;
        }

        // `gg` motion.
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                self.scroll_edge(false, tx);
            }
            return;
        }

        self.handle_normal_key(key, tx);
    }

    /// Error text currently visible in the detail pane, if any.
    fn visible_error_text(&self) -> Option<&str> {
        match self.sub_tab {
            DockerSubTab::Containers
                if self.detail_tab == DetailTab::Stats && self.stats.is_none() =>
            {
                self.stats_error.as_deref()
            }
            DockerSubTab::Images => self.image_detail_error.as_deref(),
            _ => None,
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        match key.code {
            KeyCode::Char('y') => {
                if let Some(err) = self.visible_error_text() {
                    copy_error_to_clipboard(err, tx);
                }
            }
            KeyCode::Char('r') => {
                self.refresh_all(tx);
                let _ = tx.send(Action::Notify {
                    message: NOTIFY_REFRESHING.to_string(),
                    is_error: false,
                });
            }
            KeyCode::Char('w') => self.open_save_logs(tx),
            KeyCode::Char('a') => self.request_ai_log_summary(tx),
            KeyCode::Char('F') => {
                if self.sub_tab == DockerSubTab::Compose {
                    self.compose_log_follow = !self.compose_log_follow;
                } else {
                    self.auto_follow = !self.auto_follow;
                }
            }
            KeyCode::Char('C') => {
                if self.sub_tab == DockerSubTab::Compose {
                    self.compose_logs.clear();
                    self.compose_log_scroll = 0;
                } else {
                    self.logs.clear();
                    self.log_scroll = 0;
                    self.log_match_pos = None;
                }
            }
            KeyCode::Char('b') => self.open_backend_selector(),
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => self.scroll_edge(true, tx),
            KeyCode::Char('[') => self.cycle_view(-1, tx),
            KeyCode::Char(']') => self.cycle_view(1, tx),
            KeyCode::Char('d') => self.pending_d = true,
            KeyCode::Char('x') | KeyCode::Delete => self.confirm_delete_selected(tx),
            KeyCode::Tab => {
                self.focus = match self.focus {
                    FocusPane::List => FocusPane::Detail,
                    FocusPane::Detail => FocusPane::List,
                };
            }
            KeyCode::Char('/') => {
                if self.focus == FocusPane::Detail {
                    if self.detail_tab == DetailTab::Logs
                        && self.sub_tab == DockerSubTab::Containers
                    {
                        self.log_search_mode = true;
                        self.log_match_pos = None;
                    }
                } else {
                    self.filter_mode = true;
                }
            }
            KeyCode::Char('n') if self.log_search_focused() => self.jump_log_match(true),
            KeyCode::Char('N') if self.log_search_focused() => self.jump_log_match(false),
            KeyCode::Esc if !self.filter_text.is_empty() => {
                self.filter_text.clear();
                self.move_selection(0, tx);
            }
            KeyCode::Esc if !self.log_search.is_empty() => {
                self.log_search.clear();
                self.log_match_pos = None;
            }
            KeyCode::Char('j') | KeyCode::Down => self.scroll_detail_or_list(1, tx),
            KeyCode::Char('k') | KeyCode::Up => self.scroll_detail_or_list(-1, tx),
            _ => {}
        }

        if self.focus == FocusPane::Detail {
            match key.code {
                KeyCode::Char('l') => self.set_detail_tab(DetailTab::Logs, tx),
                KeyCode::Char('i') => self.set_detail_tab(DetailTab::Inspect, tx),
                KeyCode::Char('s') => self.set_detail_tab(DetailTab::Stats, tx),
                KeyCode::Char('e') if self.sub_tab == DockerSubTab::Compose => {
                    self.open_compose_config(0, tx)
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('c') => self.switch_sub_tab(DockerSubTab::Containers, tx),
            KeyCode::Char('i') => self.switch_sub_tab(DockerSubTab::Images, tx),
            KeyCode::Char('n') => self.switch_sub_tab(DockerSubTab::Networks, tx),
            KeyCode::Char('V') => self.switch_sub_tab(DockerSubTab::Volumes, tx),
            KeyCode::Char('m') => self.open_compose_tab(tx),
            KeyCode::Char('s') if self.sub_tab == DockerSubTab::Containers => {
                self.toggle_start_stop(tx)
            }
            KeyCode::Char('R') if self.sub_tab == DockerSubTab::Containers => {
                self.restart_selected(tx)
            }
            KeyCode::Char('R') if self.sub_tab == DockerSubTab::Compose => {
                self.start_compose_action(ComposeAction::Restart, tx)
            }
            KeyCode::Char('p') if self.sub_tab == DockerSubTab::Containers => self.toggle_pause(tx),
            KeyCode::Char('p') if self.sub_tab == DockerSubTab::Images => {
                self.modal = DockerModal::Pull {
                    buffer: String::new(),
                };
            }
            KeyCode::Char('u') if self.sub_tab == DockerSubTab::Compose => {
                self.start_compose_action(ComposeAction::Up, tx)
            }
            KeyCode::Char('e') if self.sub_tab == DockerSubTab::Containers => {
                self.open_exec_shell(tx)
            }
            KeyCode::Char('e') if self.sub_tab == DockerSubTab::Compose => {
                self.open_compose_config(0, tx)
            }
            KeyCode::Char('E') if self.sub_tab == DockerSubTab::Containers => {
                if let Some(c) = self.selected_container() {
                    if c.state.eq_ignore_ascii_case(CONTAINER_STATE_RUNNING) {
                        self.modal = DockerModal::Exec {
                            buffer: String::new(),
                        };
                    } else {
                        let _ = tx.send(Action::Notify {
                            message: NOTIFY_NEED_RUNNING_EXEC.to_string(),
                            is_error: true,
                        });
                    }
                }
            }
            KeyCode::Char('f') if self.sub_tab == DockerSubTab::Containers => {
                self.open_file_browser(CONTAINER_ROOT.to_string(), tx)
            }
            KeyCode::Char('v') if self.sub_tab == DockerSubTab::Containers => {
                let prev = self.container_selection_key();
                self.group_by_compose = !self.group_by_compose;
                self.select_container_by_key(prev);
                self.on_container_selected(tx);
            }
            KeyCode::Char('X') => {
                self.confirm_modal = Some(match self.sub_tab {
                    DockerSubTab::Containers => ConfirmTarget::PruneContainers,
                    DockerSubTab::Images => ConfirmTarget::PruneImages,
                    DockerSubTab::Networks => ConfirmTarget::PruneNetworks,
                    DockerSubTab::Volumes => ConfirmTarget::PruneVolumes,
                    DockerSubTab::Compose => ConfirmTarget::PruneContainers,
                });
            }
            KeyCode::Char('N') => {
                self.modal = DockerModal::Run {
                    focus: 0,
                    fields: Default::default(),
                };
            }
            KeyCode::Enter if self.is_tree_mode() => {
                if let Some(idx) = self.container_table_state.selected() {
                    if matches!(
                        self.container_tree_rows().get(idx),
                        Some(ContainerTreeRow::Group { .. })
                    ) {
                        self.toggle_tree_group(idx, tx);
                    } else {
                        self.focus = FocusPane::Detail;
                        self.detail_tab = DetailTab::Logs;
                        self.on_container_selected(tx);
                    }
                }
            }
            KeyCode::Char('l') => self.open_under_cursor(tx),
            _ => {}
        }
    }

    fn log_search_focused(&self) -> bool {
        self.focus == FocusPane::Detail
            && self.detail_tab == DetailTab::Logs
            && !self.log_search.is_empty()
    }

    /// Move the detail scroll or the list selection by one unit.
    fn scroll_detail_or_list(&mut self, delta: isize, tx: &mpsc::UnboundedSender<Action>) {
        if self.focus == FocusPane::Detail {
            match self.detail_tab {
                DetailTab::Logs => {
                    let step = delta * SCROLL_STEP as isize;
                    if self.sub_tab == DockerSubTab::Compose {
                        self.compose_log_follow = false;
                        self.compose_log_scroll =
                            self.compose_log_scroll.saturating_add_signed(step as i16);
                    } else {
                        self.auto_follow = false;
                        self.log_scroll = self.log_scroll.saturating_add_signed(step as i16);
                    }
                }
                DetailTab::Inspect => {
                    self.inspect_scroll = self
                        .inspect_scroll
                        .saturating_add_signed((delta * INSPECT_STEP as isize) as i16);
                }
                DetailTab::Stats => {}
            }
        } else if self.sub_tab == DockerSubTab::Compose {
            self.move_compose_selection(delta, tx);
        } else {
            self.move_selection(delta, tx);
        }
    }

    /// Jump the detail scroll (or list selection) to the top / bottom.
    fn scroll_edge(&mut self, bottom: bool, tx: &mpsc::UnboundedSender<Action>) {
        if self.focus == FocusPane::Detail {
            match self.detail_tab {
                DetailTab::Logs => {
                    if self.sub_tab == DockerSubTab::Compose {
                        self.compose_log_follow = bottom;
                        if !bottom {
                            self.compose_log_scroll = 0;
                        }
                    } else {
                        self.auto_follow = bottom;
                        if !bottom {
                            self.log_scroll = 0;
                        }
                    }
                }
                DetailTab::Inspect => {
                    self.inspect_scroll = if bottom {
                        self.inspect_scroll.saturating_add(EDGE_SCROLL_ADD)
                    } else {
                        0
                    };
                }
                DetailTab::Stats => {}
            }
        } else if bottom {
            self.move_selection(EDGE_LIST_STEP, tx);
        } else {
            self.move_selection(-EDGE_LIST_STEP, tx);
        }
    }

    fn open_under_cursor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.is_tree_mode()
            && self.focus == FocusPane::List
            && let Some(idx) = self.container_table_state.selected()
            && matches!(
                self.container_tree_rows().get(idx),
                Some(ContainerTreeRow::Group { .. })
            )
        {
            self.toggle_tree_group(idx, tx);
            return;
        }
        if self.sub_tab == DockerSubTab::Compose {
            self.start_compose_action(ComposeAction::Logs, tx);
        } else {
            self.detail_tab = DetailTab::Logs;
            if self.sub_tab == DockerSubTab::Containers
                && self.focus == FocusPane::Detail
                && self.active_log_container.is_none()
            {
                self.on_container_selected(tx);
            }
        }
    }

    /// `[` / `]` cycle sibling views: sub-tabs when the list has focus,
    /// detail tabs (Logs / Inspect / Stats) when the detail pane has focus.
    fn cycle_view(&mut self, dir: isize, tx: &mpsc::UnboundedSender<Action>) {
        if self.focus == FocusPane::Detail {
            let idx = DETAIL_TABS
                .iter()
                .position(|t| *t == self.detail_tab)
                .unwrap_or(0) as isize;
            let next = (idx + dir).rem_euclid(DETAIL_TABS.len() as isize) as usize;
            self.set_detail_tab(DETAIL_TABS[next], tx);
            return;
        }
        let idx = SUB_TABS
            .iter()
            .position(|t| *t == self.sub_tab)
            .unwrap_or(0) as isize;
        let next = (idx + dir).rem_euclid(SUB_TABS.len() as isize) as usize;
        self.switch_sub_tab(SUB_TABS[next], tx);
    }

    pub(super) fn switch_sub_tab(&mut self, tab: DockerSubTab, tx: &mpsc::UnboundedSender<Action>) {
        self.sub_tab = tab;
        self.focus = FocusPane::List;
        self.stop_container_streams();
        match self.sub_tab {
            DockerSubTab::Containers => {
                if self.active_log_container.is_none() {
                    self.on_container_selected(tx);
                }
            }
            DockerSubTab::Images => self.on_image_selected(tx),
            DockerSubTab::Compose => self.on_compose_project_selected(tx),
            _ => self.move_selection(0, tx),
        }
    }

    fn set_detail_tab(&mut self, tab: DetailTab, tx: &mpsc::UnboundedSender<Action>) {
        self.focus = FocusPane::Detail;
        self.detail_tab = tab;
        if self.sub_tab == DockerSubTab::Containers && self.active_log_container.is_none() {
            self.on_container_selected(tx);
        }
    }

    fn confirm_delete_selected(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        match self.sub_tab {
            DockerSubTab::Containers => {
                if let Some(c) = self.selected_container() {
                    self.confirm_modal = Some(ConfirmTarget::Container {
                        id: c.id.clone(),
                        name: c.name.clone(),
                    });
                }
            }
            DockerSubTab::Images => {
                if let Some(img) = self.selected_image() {
                    self.confirm_modal = Some(ConfirmTarget::Image {
                        id: img.id.clone(),
                        name: img.repo_tags.clone(),
                    });
                }
            }
            DockerSubTab::Networks => {
                if let Some(net) = self.selected_network() {
                    self.confirm_modal = Some(ConfirmTarget::Network {
                        id: net.id.clone(),
                        name: net.name.clone(),
                    });
                }
            }
            DockerSubTab::Volumes => {
                if let Some(vol) = self.selected_volume() {
                    self.confirm_modal = Some(ConfirmTarget::Volume {
                        name: vol.name.clone(),
                    });
                }
            }
            DockerSubTab::Compose => self.confirm_compose_down(tx),
        }
    }

    fn open_exec_shell(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let Some(c) = self.selected_container() {
            if c.state.eq_ignore_ascii_case(CONTAINER_STATE_RUNNING) {
                let spec = self
                    .client
                    .as_ref()
                    .map(|c| c.spec().clone())
                    .unwrap_or_default();
                let _ = tx.send(Action::ExecShell {
                    container_id: c.id.clone(),
                    container_name: c.name.clone(),
                    cli: spec.kind.cli().to_string(),
                    env: spec.cli_env(),
                });
            } else {
                let _ = tx.send(Action::Notify {
                    message: NOTIFY_NEED_RUNNING.to_string(),
                    is_error: true,
                });
            }
        }
    }

    pub(super) fn move_compose_selection(
        &mut self,
        delta: isize,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let len = self.compose_projects().len();
        if len == 0 {
            self.compose_table_state.select(None);
            return;
        }
        let current = self.compose_table_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, len as isize - 1) as usize;
        self.compose_table_state.select(Some(next));
        self.on_compose_project_selected(tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[tokio::test]
    async fn v_toggles_compose_tree_group() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);
        assert!(!module.group_by_compose);
        module.handle_key(plain_key(KeyCode::Char('v')), &tx);
        assert!(module.group_by_compose);
        module.handle_key(plain_key(KeyCode::Char('v')), &tx);
        assert!(!module.group_by_compose);
    }

    #[tokio::test]
    async fn space_is_not_a_leader() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);
        module.handle_key(plain_key(KeyCode::Char(' ')), &tx);
        assert!(matches!(module.modal, DockerModal::None));
        assert_eq!(module.sub_tab, DockerSubTab::Containers);
        assert!(!module.group_by_compose);
    }

    #[tokio::test]
    async fn direct_keys_switch_sub_tabs_and_detail_tabs() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);
        module.handle_key(plain_key(KeyCode::Char('i')), &tx);
        assert_eq!(module.sub_tab, DockerSubTab::Images);
        module.handle_key(plain_key(KeyCode::Char('n')), &tx);
        assert_eq!(module.sub_tab, DockerSubTab::Networks);
        module.handle_key(plain_key(KeyCode::Char('V')), &tx);
        assert_eq!(module.sub_tab, DockerSubTab::Volumes);
        module.handle_key(plain_key(KeyCode::Char('m')), &tx);
        assert_eq!(module.sub_tab, DockerSubTab::Compose);
        module.handle_key(plain_key(KeyCode::Char('c')), &tx);
        assert_eq!(module.sub_tab, DockerSubTab::Containers);

        module.focus = FocusPane::Detail;
        module.handle_key(plain_key(KeyCode::Char('i')), &tx);
        assert_eq!(module.detail_tab, DetailTab::Inspect);
        assert_eq!(module.sub_tab, DockerSubTab::Containers);
        module.handle_key(plain_key(KeyCode::Char('s')), &tx);
        assert_eq!(module.detail_tab, DetailTab::Stats);
        module.handle_key(plain_key(KeyCode::Char('l')), &tx);
        assert_eq!(module.detail_tab, DetailTab::Logs);
    }
}

#[cfg(test)]
mod error_copy_tests {
    use super::*;

    #[tokio::test]
    async fn visible_error_text_tracks_stats_and_image_detail_errors() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);
        module.sub_tab = DockerSubTab::Containers;
        module.detail_tab = DetailTab::Stats;
        module.stats = None;
        module.stats_error = Some("stats failed".to_string());
        assert_eq!(module.visible_error_text(), Some("stats failed"));
        module.detail_tab = DetailTab::Logs;
        assert_eq!(module.visible_error_text(), None);

        module.sub_tab = DockerSubTab::Images;
        module.image_detail_error = Some("inspect failed".to_string());
        assert_eq!(module.visible_error_text(), Some("inspect failed"));
        module.image_detail_error = None;
        assert_eq!(module.visible_error_text(), None);
    }

    #[tokio::test]
    async fn y_copies_visible_detail_error() {
        use crate::modules::utils::tools::{MSG_ERROR_COPIED, MSG_ERROR_COPY_FAILED_PREFIX};

        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);
        module.sub_tab = DockerSubTab::Images;
        module.image_detail_error = Some("inspect failed".to_string());
        module.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
        match rx.try_recv() {
            Ok(Action::Notify { message, .. }) => assert!(
                message == MSG_ERROR_COPIED || message.starts_with(MSG_ERROR_COPY_FAILED_PREFIX),
                "unexpected notification: {message}"
            ),
            other => panic!("expected copy notification, got {other:?}"),
        }
    }
}
