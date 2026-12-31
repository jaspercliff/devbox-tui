use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Tabs},
};
use tokio::sync::mpsc;
use unicode_width::UnicodeWidthStr;

use crate::modules::utils::tools::{
    MSG_ERROR_COPIED, MSG_ERROR_COPY_FAILED_PREFIX, copy_to_clipboard,
};
use crate::{
    action::Action,
    click::{self, Click, ClickTracker},
    config::GlobalAction,
    modules::{
        Module,
        docker::DockerModule,
        git::GitModule,
        github::{GitHubModule, TAB_INDEX as TAB_GITHUB},
        http::HttpModule,
        ssh::SshModule,
        todo::TodoModule,
        utils::UtilsModule,
    },
    telescope::{TelescopeState, TelescopeTarget},
    theme::{self, VimMode},
};

const HELP_PANEL_WIDTH_PERCENT: u16 = 58;
const HELP_PANEL_MIN_WIDTH: u16 = 52;
const HELP_PANEL_MARGIN_RIGHT: u16 = 1;
const HELP_PANEL_MARGIN_BOTTOM: u16 = 2;
const HELP_PANEL_BORDER_HEIGHT: u16 = 2;
const HELP_SCROLL_STEP: u16 = 1;
const HELP_PAGE_STEP: u16 = 8;
const HELP_KEY_WIDTH: usize = 14;
const HELP_TITLE_PREFIX: &str = " Help (↑↓ scroll · Esc / ";
const HELP_TITLE_SUFFIX: &str = " to close) ";
const HELP_SECTION_GLOBAL: &str = " Global Keybindings ";
const HELP_SECTION_SPACE: &str = " Space Keys ";
const HELP_SECTION_MODULE: &str = " Module Keybindings ";
const HELP_SPACE_PREFIX: &str = "Space";
const HELP_MODULE_TITLE_SUFFIX: &str = "Keybindings";
const HELP_GLOBAL_TABS: &str = "Switch buffer (todo/docker/http/git/github/utils/ssh)";
const HELP_GLOBAL_TELESCOPE: &str = "Telescope global fuzzy finder";
const HELP_GLOBAL_COMMAND: &str = "Command mode (:q, :w, :send, :refresh, :http)";
const HELP_GLOBAL_HELP: &str = "Toggle this floating help";
const HELP_GLOBAL_QUIT: &str = "Quit";
const HELP_QUIT_FALLBACK: &str = " / Ctrl+C";
const HELP_SESSION_HINT: &str = "  Session (tab + selections) is saved automatically";
const HELP_GLOBAL_ERROR_COPY_KEY: &str = "y";
const HELP_GLOBAL_ERROR_COPY: &str = "Copy the visible error toast";

const TOAST_TTL_INFO_TICKS: u8 = 24;
const TOAST_TTL_ERROR_TICKS: u8 = 40;
const CLI_TOAST_TTL_TICKS: u8 = 40;
const TOAST_HEIGHT: u16 = 3;
const TOAST_BOTTOM_MARGIN: u16 = 5;
const TOAST_HORIZONTAL_MARGIN: u16 = 2;
const TOAST_HORIZONTAL_PADDING: u16 = 6;
const TOAST_BORDER_WIDTH: u16 = 2;
const TOAST_TITLE_INFO: &str = " ● Info ";
const TOAST_TITLE_ERROR: &str = " ⚠ Error ";
const TOAST_ERROR_COPY_HINT: &str = " · y 复制 ";
const TOAST_COPY_KEY: char = 'y';
const CLI_TOAST_TITLE: &str = " ❯ Command ";

const TAB_UTILS: usize = 5;
const TAB_SSH: usize = 6;
const TAB_COUNT: usize = 7;

struct Toast {
    message: String,
    is_error: bool,
    ttl_ticks: u8,
}

/// Bottom-right preview of the native CLI command currently being executed.
struct CliCommandToast {
    command: String,
    ttl_ticks: u8,
}

pub struct App {
    pub should_quit: bool,
    pub active_tab: usize,
    pub show_help: bool,
    help_scroll: u16,
    pub command_mode: bool,
    pub command_buffer: String,
    toast: Option<Toast>,
    cli_toast: Option<CliCommandToast>,
    command_history: Vec<String>,
    history_index: Option<usize>,
    docker: DockerModule,
    http: HttpModule,
    git: GitModule,
    github: GitHubModule,
    utils: UtilsModule,
    todo: TodoModule,
    ssh: SshModule,
    tick_count: u32,
    session_save_ticks: u32,
    click_tracker: ClickTracker,
    telescope: TelescopeState,
}

impl App {
    pub fn new(tx: &mpsc::UnboundedSender<Action>) -> Self {
        let session = crate::session::load();
        let mut docker = DockerModule::new(tx);
        docker.restore_collapsed_projects(session.docker_collapsed_projects.clone());
        docker.restore_session(
            session.docker_container_id.clone(),
            session.docker_sub_tab.as_deref(),
            session.docker_group_compose,
            session.docker_connection.as_deref(),
        );
        let mut http = HttpModule::new();
        http.set_session_workspace(session.http_workspace.clone());
        http.maybe_show_startup_workspace_picker();
        if session.http_workspace.as_deref() == Some(http.workspace.root.to_string_lossy().as_ref())
        {
            http.restore_session(
                session.http_collection.as_deref(),
                &session.http_method,
                &session.http_url,
                session.http_sidebar_focus.as_deref(),
                &session.http_collapsed_folders,
            );
        }
        if let Some(path) = crate::modules::git::client::initial_repo_dir(
            crate::modules::git::client::startup_repo_root(),
            session.git_repo_path.as_deref(),
        ) {
            crate::modules::git::client::set_repo_dir(path);
        }
        let mut git = GitModule::new(tx);
        let git_snapshot = crate::modules::git::GitSessionSnapshot {
            sub_tab: session.git_sub_tab.clone().unwrap_or_default(),
            focus: session.git_focus.clone().unwrap_or_default(),
            extra_sub_tab: session.git_extra_sub_tab.clone().unwrap_or_default(),
            log_graph: session.git_log_graph,
            selections: session.git_selections.clone(),
            detail_scroll: session.git_detail_scroll,
            detail_horizontal_scroll: session.git_detail_horizontal_scroll,
            detail_page: session.git_detail_page,
        };
        git.restore_session_snapshot(&git_snapshot);
        git.restore_tree(session.git_group_dirs, session.git_collapsed_dirs.clone());
        git.restore_repos(session.git_repos.clone());
        let current_repo = crate::modules::git::client::repo_dir()
            .to_string_lossy()
            .to_string();
        git.register_repo(current_repo);
        let mut github = GitHubModule::new();
        github.restore_session(
            session.github_sub_tab.as_deref(),
            session.github_pull_filter.as_deref(),
            session.github_issue_filter.as_deref(),
        );
        let utils = UtilsModule::new();
        let mut todo = TodoModule::new();
        todo.restore_session(
            session.todo_collection.as_deref(),
            session.todo_focus.as_deref(),
            session.todo_board_column.as_deref(),
            session.todo_list_selected,
            session.todo_board_selected,
        );
        todo.restore_filters(
            session.todo_filter.as_deref(),
            session.todo_tag_filter.as_deref(),
        );
        let mut ssh = SshModule::new();
        ssh.restore_session(
            session.ssh_selected_host.as_deref(),
            &session.ssh_recent_hosts,
            &session.ssh_collections,
            &session.ssh_host_notes,
            session.ssh_active_collection.as_deref(),
        );
        let active_tab = if session.active_tab < TAB_COUNT {
            session.active_tab
        } else {
            0
        };

        let mut app = Self {
            should_quit: false,
            active_tab,
            show_help: false,
            help_scroll: 0,
            command_mode: false,
            command_buffer: String::new(),
            toast: None,
            cli_toast: None,
            command_history: session.command_history,
            history_index: None,
            docker,
            http,
            git,
            github,
            utils,
            todo,
            ssh,
            tick_count: 0,
            session_save_ticks: (crate::config::get().session_save_secs * 1000
                / crate::config::get().tick_ms)
                .max(1) as u32,
            click_tracker: ClickTracker::new(),
            telescope: TelescopeState::new(),
        };
        if active_tab == TAB_GITHUB {
            app.github.activate(tx);
        }
        app
    }

    fn save_session(&self) {
        let (http_collection, http_method, http_url, http_sidebar_focus, http_collapsed_folders) =
            self.http.session_snapshot();
        let (
            todo_collection,
            todo_focus,
            todo_board_column,
            todo_list_selected,
            todo_board_selected,
        ) = self.todo.session_snapshot();
        let (todo_filter, todo_tag_filter) = self.todo.filter_snapshot();
        let git_session = self.git.session_snapshot();
        let (git_group_dirs, git_collapsed_dirs) = self.git.session_tree_snapshot();
        let ssh_snapshot = self.ssh.session_snapshot();
        let session = crate::session::Session {
            active_tab: self.active_tab,
            docker_container_id: self.docker.session_container_id(),
            docker_sub_tab: Some(self.docker.sub_tab_key().to_string()),
            docker_group_compose: self.docker.group_by_compose,
            docker_connection: Some(self.docker.active_connection.clone()),
            docker_collapsed_projects: self.docker.collapsed_projects_snapshot(),
            http_workspace: Some(self.http.workspace.root.to_string_lossy().to_string()),
            http_collection,
            http_method,
            http_url,
            http_sidebar_focus,
            http_collapsed_folders,
            todo_collection,
            todo_focus,
            todo_board_column,
            todo_list_selected,
            todo_board_selected,
            todo_filter,
            todo_tag_filter,
            git_sub_tab: Some(git_session.sub_tab),
            git_focus: Some(git_session.focus),
            git_extra_sub_tab: Some(git_session.extra_sub_tab),
            git_log_graph: git_session.log_graph,
            git_selections: git_session.selections,
            git_detail_scroll: git_session.detail_scroll,
            git_detail_horizontal_scroll: git_session.detail_horizontal_scroll,
            git_detail_page: git_session.detail_page,
            git_group_dirs,
            git_collapsed_dirs,
            git_repo_path: Some(
                crate::modules::git::client::repo_dir()
                    .to_string_lossy()
                    .to_string(),
            ),
            git_repos: self.git.registered_repos.clone(),
            github_sub_tab: Some(self.github.session_tab_key().to_string()),
            github_pull_filter: Some(self.github.session_pull_filter_key().to_string()),
            github_issue_filter: Some(self.github.session_issue_filter_key().to_string()),
            ssh_selected_host: ssh_snapshot.selected_host,
            ssh_recent_hosts: ssh_snapshot.recent_hosts,
            ssh_collections: ssh_snapshot.collections,
            ssh_host_notes: ssh_snapshot.host_notes,
            ssh_active_collection: ssh_snapshot.active_collection,
            command_history: self.command_history.clone(),
        };
        crate::session::save(&session);
    }

    fn current_module(&self) -> &dyn Module {
        match self.active_tab {
            0 => &self.todo,
            1 => &self.docker,
            2 => &self.http,
            3 => &self.git,
            TAB_GITHUB => &self.github,
            TAB_UTILS => &self.utils,
            _ => &self.ssh,
        }
    }

    fn current_module_mut(&mut self) -> &mut dyn Module {
        match self.active_tab {
            0 => &mut self.todo,
            1 => &mut self.docker,
            2 => &mut self.http,
            3 => &mut self.git,
            TAB_GITHUB => &mut self.github,
            TAB_UTILS => &mut self.utils,
            _ => &mut self.ssh,
        }
    }

    fn current_vim_mode(&self) -> VimMode {
        if self.telescope.active {
            VimMode::Search
        } else if self.command_mode {
            VimMode::Command
        } else {
            self.current_module().vim_mode()
        }
    }

    fn open_help(&mut self) {
        self.show_help = true;
        self.help_scroll = 0;
    }

    fn close_help(&mut self) {
        self.show_help = false;
        self.help_scroll = 0;
    }

    fn open_telescope(&mut self) {
        let entries = crate::telescope::collect_entries(
            &self.http.collections,
            &self.http.history,
            &self.docker.containers,
            &self.git.branches,
            &self.git.files,
            &self.todo.store.items,
            &self.ssh.hosts,
        );
        self.telescope.open(entries);
    }

    fn apply_telescope_target(
        &mut self,
        target: TelescopeTarget,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match target {
            TelescopeTarget::Tab(idx) => {
                self.active_tab = idx;
            }
            TelescopeTarget::HttpCollection(idx) => {
                self.active_tab = 2;
                self.http.select_collection_index(idx);
            }
            TelescopeTarget::HttpHistory(idx) => {
                self.active_tab = 2;
                self.http.select_history(idx);
            }
            TelescopeTarget::DockerContainer(id) => {
                self.active_tab = 1;
                self.docker
                    .restore_session(Some(id), Some("containers"), false, None);
            }
            TelescopeTarget::GitBranch(name) => {
                self.active_tab = 3;
                self.git.select_branch(&name);
            }
            TelescopeTarget::GitFile(path) => {
                self.active_tab = 3;
                self.git.select_file(&path, tx);
            }
            TelescopeTarget::UtilsTool(cmd) => {
                self.active_tab = TAB_UTILS;
                self.utils.handle_command(cmd, tx);
            }
            TelescopeTarget::TodoItem(id) => {
                self.active_tab = 0;
                self.todo.select_item(id);
            }
            TelescopeTarget::SshHost(alias) => {
                self.active_tab = TAB_SSH;
                self.ssh.select_host(&alias);
            }
        }
    }

    fn execute_command(&mut self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let cmd = raw.trim();
        match cmd {
            "q" | "quit" | "qa" => {
                let _ = tx.send(Action::Quit);
            }
            "todo" | "1" => {
                let _ = tx.send(Action::SwitchTab(0));
            }
            "docker" | "2" => {
                let _ = tx.send(Action::SwitchTab(1));
            }
            "http" | "3" => {
                let _ = tx.send(Action::SwitchTab(2));
            }
            "git" | "4" => {
                let _ = tx.send(Action::SwitchTab(3));
            }
            "github" | "5" => {
                let _ = tx.send(Action::SwitchTab(TAB_GITHUB));
            }
            "utils" | "6" => {
                let _ = tx.send(Action::SwitchTab(TAB_UTILS));
            }
            "ssh" | "7" => {
                let _ = tx.send(Action::SwitchTab(TAB_SSH));
            }
            "help" | "h" => {
                self.open_help();
            }
            _ => {
                if self.http.handle_api_command(cmd, tx) {
                    return;
                }
                if !self.current_module_mut().handle_command(cmd, tx) {
                    let _ = tx.send(Action::Notify {
                        message: format!("E492: Not an editor command: :{cmd}"),
                        is_error: true,
                    });
                }
            }
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        // An embedded SSH terminal owns every key, including Ctrl+C / Ctrl+P / ':'.
        if self.active_tab == TAB_SSH && self.ssh.session.is_some() {
            let armed = self
                .ssh
                .session
                .as_ref()
                .is_some_and(|session| session.disconnect_armed);
            if terminal_help_key(armed, key) {
                if let Some(session) = &mut self.ssh.session {
                    session.disconnect_armed = false;
                }
                self.open_help();
                return;
            }
            self.ssh.handle_key(key, tx);
            return;
        }

        // Global Ctrl+C always quits
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            let _ = tx.send(Action::Quit);
            return;
        }

        // Telescope fuzzy finder (Ctrl+P)
        if self.telescope.active {
            match key.code {
                KeyCode::Esc => self.telescope.close(),
                KeyCode::Enter => {
                    if let Some(target) = self.telescope.selected_target() {
                        self.telescope.close();
                        self.apply_telescope_target(target, tx);
                    } else {
                        self.telescope.close();
                    }
                }
                KeyCode::Down => self.telescope.move_selection(1),
                KeyCode::Up => self.telescope.move_selection(-1),
                KeyCode::Char('j') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.telescope.move_selection(1);
                }
                KeyCode::Char('k') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.telescope.move_selection(-1);
                }
                KeyCode::Backspace => {
                    self.telescope.query.pop();
                    self.telescope.move_selection(0);
                }
                KeyCode::Char(c) => {
                    self.telescope.query.push(c);
                    self.telescope.move_selection(0);
                }
                _ => {}
            }
            return;
        }

        // Command-line mode (:)
        if self.command_mode {
            match key.code {
                KeyCode::Esc => {
                    self.command_mode = false;
                    self.command_buffer.clear();
                    self.history_index = None;
                }
                KeyCode::Enter => {
                    let cmd = self.command_buffer.clone();
                    if !cmd.trim().is_empty()
                        && self.command_history.last().map(String::as_str) != Some(cmd.trim())
                    {
                        self.command_history.push(cmd.trim().to_string());
                        if self.command_history.len() > 50 {
                            self.command_history.remove(0);
                        }
                    }
                    self.command_mode = false;
                    self.command_buffer.clear();
                    self.history_index = None;
                    self.execute_command(&cmd, tx);
                }
                KeyCode::Backspace => {
                    if self.command_buffer.pop().is_none() {
                        self.command_mode = false;
                        self.history_index = None;
                    }
                }
                KeyCode::Up => {
                    if !self.command_history.is_empty() {
                        let next = match self.history_index {
                            None => self.command_history.len() - 1,
                            Some(0) => 0,
                            Some(i) => i - 1,
                        };
                        self.history_index = Some(next);
                        self.command_buffer = self.command_history[next].clone();
                    }
                }
                KeyCode::Down => {
                    if let Some(i) = self.history_index {
                        if i + 1 < self.command_history.len() {
                            let next = i + 1;
                            self.history_index = Some(next);
                            self.command_buffer = self.command_history[next].clone();
                        } else {
                            self.history_index = None;
                            self.command_buffer.clear();
                        }
                    }
                }
                KeyCode::Char(c) => {
                    self.command_buffer.push(c);
                    self.history_index = None;
                }
                _ => {}
            }
            return;
        }

        // Help floating panel
        if self.show_help {
            if crate::config::get().keymap.help.matches(key)
                || matches!(key.code, KeyCode::Esc | KeyCode::Char('q'))
            {
                self.close_help();
            } else {
                match key.code {
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.help_scroll = self.help_scroll.saturating_add(HELP_SCROLL_STEP);
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.help_scroll = self.help_scroll.saturating_sub(HELP_SCROLL_STEP);
                    }
                    KeyCode::PageDown => {
                        self.help_scroll = self.help_scroll.saturating_add(HELP_PAGE_STEP);
                    }
                    KeyCode::PageUp => {
                        self.help_scroll = self.help_scroll.saturating_sub(HELP_PAGE_STEP);
                    }
                    _ => {}
                }
            }
            return;
        }

        // If active module is in INSERT / SEARCH / MODAL, delegate directly
        if self.current_module().is_capturing_input() {
            self.current_module_mut().handle_key(key, tx);
            return;
        }

        // Any visible error toast can be copied with `y` before module shortcuts.
        if copy_error_toast_if_requested(&mut self.toast, key, copy_to_clipboard) {
            return;
        }

        // Neovim Normal-mode global keys (overridable via config.json `keymap`)
        if let Some(global_action) = crate::config::get().keymap.resolve(key) {
            match global_action {
                GlobalAction::Telescope => self.open_telescope(),
                GlobalAction::Command => {
                    self.command_mode = true;
                    self.command_buffer.clear();
                    self.history_index = None;
                }
                GlobalAction::Help => self.open_help(),
                GlobalAction::Quit => {
                    let _ = tx.send(Action::Quit);
                }
                GlobalAction::SwitchTab(idx) => {
                    let _ = tx.send(Action::SwitchTab(idx));
                }
            }
            return;
        }

        self.current_module_mut().handle_key(key, tx);
    }

    pub fn handle_mouse(
        &mut self,
        mouse: crossterm::event::MouseEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        // Help is a modal overlay: any click dismisses it.
        if self.show_help {
            if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                self.show_help = false;
            }
            return;
        }

        if let Some((click, double)) = self.click_tracker.on_mouse(&mouse) {
            match click {
                Click::Tab(idx) => {
                    if !double {
                        let _ = tx.send(Action::SwitchTab(idx));
                    }
                }
                Click::CloseHelp => self.close_help(),
                Click::DismissToast => {
                    self.toast = None;
                    self.cli_toast = None;
                }
                Click::CommandMode => {
                    if !self.command_mode {
                        self.command_mode = true;
                        self.command_buffer.clear();
                        self.history_index = None;
                    }
                }
                Click::ModalOverlay => {}
                Click::Module(kind, a, b) => {
                    self.current_module_mut()
                        .handle_click(kind, a, b, double, tx);
                }
            }
        }

        // Modules that support drag-and-drop still receive raw mouse events.
        self.current_module_mut().handle_mouse(mouse, tx);
    }

    pub fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        match action {
            Action::Quit => {
                self.save_session();
                self.should_quit = true;
            }
            Action::Tick => {
                self.tick_count = self.tick_count.wrapping_add(1);
                self.current_module_mut().on_tick();
                if self.tick_count.is_multiple_of(self.session_save_ticks) {
                    self.save_session();
                }
                if let Some(toast) = &mut self.toast {
                    if toast.ttl_ticks == 0 {
                        self.toast = None;
                    } else {
                        toast.ttl_ticks -= 1;
                    }
                }
                if let Some(cli) = &mut self.cli_toast {
                    if cli.ttl_ticks == 0 {
                        self.cli_toast = None;
                    } else {
                        cli.ttl_ticks -= 1;
                    }
                }
            }
            Action::SwitchTab(idx) => {
                if *idx < TAB_COUNT {
                    self.active_tab = *idx;
                    self.save_session();
                }
            }
            Action::Notify { message, is_error } => {
                self.toast = Some(Toast {
                    message: message.clone(),
                    is_error: *is_error,
                    ttl_ticks: toast_ttl_ticks(*is_error),
                });
            }
            Action::CliCommand { command } => {
                self.cli_toast = Some(CliCommandToast {
                    command: command.clone(),
                    ttl_ticks: CLI_TOAST_TTL_TICKS,
                });
            }
            Action::ExecShell { .. }
            | Action::OpenCode { .. }
            | Action::Docker(_)
            | Action::Http(_)
            | Action::Git(_)
            | Action::GitHub(_)
            | Action::Todo(_)
            | Action::Utils(_)
            | Action::Ssh(_) => {}
        }

        self.docker.update(action, tx);
        self.http.update(action, tx);
        self.git.update(action, tx);
        self.github.update(action, tx);
        self.utils.update(action, tx);
        self.todo.update(action, tx);
        self.ssh.update(action, tx);
    }

    pub fn render(&mut self, frame: &mut Frame) {
        click::clear();
        let area = frame.area();
        // Paint TokyoNight base background
        frame.render_widget(Block::default().style(theme::base_style()), area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Bufferline
                Constraint::Min(0),    // Active buffer body
                Constraint::Length(1), // Lualine statusline
                Constraint::Length(1), // Command / message line
            ])
            .split(area);

        self.render_bufferline(frame, chunks[0]);
        self.current_module_mut().render(frame, chunks[1]);
        self.render_lualine(frame, chunks[2]);
        self.render_cmdline(frame, chunks[3]);

        if self.show_help {
            self.render_help_modal(frame, area);
        }

        if let Some(toast) = &self.toast {
            let bottom_offset = if self.cli_toast.is_some() {
                TOAST_HEIGHT
            } else {
                0
            };
            self.render_toast(frame, area, toast, bottom_offset);
        }

        if let Some(cli) = &self.cli_toast {
            self.render_cli_toast(frame, area, cli);
        }

        if self.telescope.active {
            self.telescope.render(frame, area);
        }
    }

    fn render_bufferline(&self, frame: &mut Frame, area: Rect) {
        let title_strs = [
            " 1:todo ",
            " 2:docker ",
            " 3:http ",
            " 4:git ",
            " 5:github ",
            " 6:utils ",
            " 7:ssh ",
        ];
        let titles: Vec<Line> = title_strs.iter().map(|s| Line::from(*s)).collect();

        // Match ratatui's Tabs layout: padding_left(" ") + title + padding_right(" ") + divider("│").
        let mut x = area.x;
        for (idx, title) in title_strs.iter().enumerate() {
            let width = (2 + title.len() as u16).min(area.right().saturating_sub(x));
            if width == 0 {
                break;
            }
            let is_last = idx + 1 == title_strs.len();
            let region_width = if is_last {
                area.right().saturating_sub(x)
            } else {
                (width + 1).min(area.right().saturating_sub(x))
            };
            click::add(
                Rect {
                    x,
                    y: area.y,
                    width: region_width,
                    height: area.height,
                },
                Click::Tab(idx),
            );
            x = x.saturating_add(width + 1);
        }

        let tabs = Tabs::new(titles)
            .select(self.active_tab)
            .style(
                Style::default()
                    .bg(theme::bg_surface())
                    .fg(theme::fg_muted()),
            )
            .highlight_style(
                Style::default()
                    .bg(theme::bg_highlight())
                    .fg(theme::blue())
                    .add_modifier(Modifier::BOLD),
            )
            .divider(Span::styled(
                "│",
                Style::default().fg(theme::border_inactive()),
            ));

        frame.render_widget(tabs, area);
    }

    fn render_lualine(&self, frame: &mut Frame, area: Rect) {
        let mode = self.current_vim_mode();
        let mod_title = self.current_module().title().to_lowercase();
        let ctx = self.current_module().status_context();

        let mut spans = vec![
            Span::styled(
                mode.label(),
                Style::default()
                    .bg(mode.bg_color())
                    .fg(theme::bg())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {mod_title} "),
                Style::default()
                    .bg(theme::bg_highlight())
                    .fg(theme::cyan())
                    .add_modifier(Modifier::BOLD),
            ),
        ];

        if !ctx.is_empty() {
            spans.push(Span::styled(
                format!(" {ctx} "),
                Style::default().bg(theme::bg_surface()).fg(theme::fg()),
            ));
        }

        let bar = Paragraph::new(Line::from(spans)).style(Style::default().bg(theme::bg_surface()));
        frame.render_widget(bar, area);
    }

    fn render_cmdline(&self, frame: &mut Frame, area: Rect) {
        click::add(area, Click::CommandMode);
        let line = if self.command_mode {
            Line::from(vec![
                Span::styled(
                    ":",
                    Style::default()
                        .fg(theme::yellow())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}▏", self.command_buffer),
                    Style::default().fg(theme::fg()),
                ),
            ])
        } else {
            Line::default()
        };

        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme::bg_surface())),
            area,
        );
    }

    fn render_toast(&self, frame: &mut Frame, area: Rect, toast: &Toast, bottom_offset: u16) {
        let mut width = toast_width(&toast.message, area.width);
        if toast.is_error {
            width = width.max(error_toast_min_width(area.width));
        }
        let toast_area = toast_rect(area, width, bottom_offset);

        let border_color = if toast.is_error {
            theme::red()
        } else {
            theme::green()
        };

        click::add(toast_area, Click::DismissToast);
        frame.render_widget(Clear, toast_area);
        let title = if toast.is_error {
            Line::from(vec![
                Span::styled(
                    TOAST_TITLE_ERROR,
                    Style::default()
                        .fg(border_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    TOAST_ERROR_COPY_HINT,
                    Style::default().fg(theme::fg_muted()),
                ),
            ])
        } else {
            Line::from(Span::styled(
                TOAST_TITLE_INFO,
                Style::default()
                    .fg(border_color)
                    .add_modifier(Modifier::BOLD),
            ))
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(theme::bg_float()))
            .title(title);
        let p = Paragraph::new(toast.message.as_str())
            .block(block)
            .style(Style::default().fg(theme::fg()));
        frame.render_widget(p, toast_area);
    }

    fn render_cli_toast(&self, frame: &mut Frame, area: Rect, cli: &CliCommandToast) {
        let width = toast_width(&cli.command, area.width);
        let toast_area = toast_rect(area, width, 0);
        let border_color = theme::cyan();

        click::add(toast_area, Click::DismissToast);
        frame.render_widget(Clear, toast_area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                CLI_TOAST_TITLE,
                Style::default()
                    .fg(border_color)
                    .add_modifier(Modifier::BOLD),
            ));
        let p = Paragraph::new(cli.command.as_str())
            .block(block)
            .style(Style::default().fg(theme::fg()));
        frame.render_widget(p, toast_area);
    }

    fn help_lines(&self) -> Vec<Line<'static>> {
        let km = &crate::config::get().keymap;
        let mut lines = vec![
            Line::from(Span::styled(
                HELP_SECTION_GLOBAL,
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            )),
            binding_line(&km.tabs_hint(), HELP_GLOBAL_TABS),
            binding_line(&km.telescope.label(), HELP_GLOBAL_TELESCOPE),
            binding_line(&km.command.label(), HELP_GLOBAL_COMMAND),
            binding_line(&km.help.label(), HELP_GLOBAL_HELP),
            binding_line(HELP_GLOBAL_ERROR_COPY_KEY, HELP_GLOBAL_ERROR_COPY),
            binding_line(
                &format!("{}{}", km.quit.label(), HELP_QUIT_FALLBACK),
                HELP_GLOBAL_QUIT,
            ),
            Line::from(HELP_SESSION_HINT),
            Line::default(),
        ];

        let title = match self.current_module().focus_context() {
            Some(ctx) => format!(
                " {} · {} {}",
                self.current_module().title(),
                ctx,
                HELP_MODULE_TITLE_SUFFIX
            ),
            None => format!(
                " {} {}",
                self.current_module().title(),
                HELP_MODULE_TITLE_SUFFIX
            ),
        };
        lines.push(Line::from(Span::styled(
            title,
            Style::default()
                .fg(theme::blue())
                .add_modifier(Modifier::BOLD),
        )));

        let (space, direct) = split_space_bindings(self.current_module().keybindings());
        if !space.is_empty() {
            lines.push(Line::from(Span::styled(
                HELP_SECTION_SPACE,
                Style::default()
                    .fg(theme::green())
                    .add_modifier(Modifier::BOLD),
            )));
            lines.extend(space.iter().map(|(k, d)| binding_line(k, d)));
        }
        if !direct.is_empty() {
            lines.push(Line::from(Span::styled(
                HELP_SECTION_MODULE,
                Style::default()
                    .fg(theme::magenta())
                    .add_modifier(Modifier::BOLD),
            )));
            lines.extend(direct.iter().map(|(k, d)| binding_line(k, d)));
        }
        lines
    }

    fn render_help_modal(&self, frame: &mut Frame, area: Rect) {
        let lines = self.help_lines();
        let panel = help_panel_rect(area, lines.len());

        click::add(area, Click::CloseHelp);
        frame.render_widget(Clear, panel);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme::blue()))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                format!(
                    "{}{}{}",
                    HELP_TITLE_PREFIX,
                    crate::config::get().keymap.help.label(),
                    HELP_TITLE_SUFFIX
                ),
                Style::default()
                    .fg(theme::blue())
                    .add_modifier(Modifier::BOLD),
            ));
        let p = Paragraph::new(lines)
            .block(block)
            .alignment(Alignment::Left)
            .scroll((self.help_scroll, 0));
        frame.render_widget(p, panel);
    }
}

fn toast_ttl_ticks(is_error: bool) -> u8 {
    if is_error {
        TOAST_TTL_ERROR_TICKS
    } else {
        TOAST_TTL_INFO_TICKS
    }
}

fn is_error_copy_key(key: KeyEvent) -> bool {
    key.code == KeyCode::Char(TOAST_COPY_KEY)
        && !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

/// Copy the visible error toast when `y` is pressed; returns `true` when the
/// key was consumed.
fn copy_error_toast_if_requested(
    toast: &mut Option<Toast>,
    key: KeyEvent,
    copy: impl FnOnce(&str) -> Result<(), String>,
) -> bool {
    if !is_error_copy_key(key) {
        return false;
    }
    let Some(current) = toast.as_ref() else {
        return false;
    };
    if !current.is_error {
        return false;
    }
    let message = current.message.clone();
    *toast = Some(match copy(&message) {
        Ok(()) => Toast {
            message: MSG_ERROR_COPIED.to_string(),
            is_error: false,
            ttl_ticks: toast_ttl_ticks(false),
        },
        Err(err) => Toast {
            message: format!("{MSG_ERROR_COPY_FAILED_PREFIX}{err}"),
            is_error: true,
            ttl_ticks: toast_ttl_ticks(true),
        },
    });
    true
}

/// Keep the error toast wide enough for its title including the `y` copy hint.
fn error_toast_min_width(area_width: u16) -> u16 {
    let title_width = UnicodeWidthStr::width(TOAST_TITLE_ERROR)
        .saturating_add(UnicodeWidthStr::width(TOAST_ERROR_COPY_HINT));
    let width = u16::try_from(title_width)
        .unwrap_or(u16::MAX)
        .saturating_add(TOAST_BORDER_WIDTH);
    width.min(area_width.saturating_sub(TOAST_HORIZONTAL_MARGIN.saturating_mul(2)))
}

fn toast_width(message: &str, area_width: u16) -> u16 {
    let text_width = u16::try_from(UnicodeWidthStr::width(message)).unwrap_or(u16::MAX);
    text_width
        .saturating_add(TOAST_HORIZONTAL_PADDING)
        .min(area_width.saturating_sub(TOAST_HORIZONTAL_MARGIN.saturating_mul(2)))
}

fn toast_rect(area: Rect, width: u16, bottom_offset: u16) -> Rect {
    Rect {
        x: area
            .right()
            .saturating_sub(width.saturating_add(TOAST_HORIZONTAL_MARGIN)),
        y: area
            .bottom()
            .saturating_sub(TOAST_BOTTOM_MARGIN.saturating_add(bottom_offset)),
        width,
        height: TOAST_HEIGHT,
    }
}

fn help_panel_rect(area: Rect, line_count: usize) -> Rect {
    let width =
        (area.width.saturating_mul(HELP_PANEL_WIDTH_PERCENT) / 100).max(HELP_PANEL_MIN_WIDTH);
    let height = (line_count as u16)
        .saturating_add(HELP_PANEL_BORDER_HEIGHT)
        .min(
            area.height
                .saturating_sub(HELP_PANEL_MARGIN_BOTTOM.saturating_add(1)),
        );
    theme::bottom_right_rect(
        area,
        width,
        height,
        HELP_PANEL_MARGIN_RIGHT,
        HELP_PANEL_MARGIN_BOTTOM,
    )
}

type Binding<'a> = (&'a str, &'a str);
type BindingGroups<'a> = (Vec<Binding<'a>>, Vec<Binding<'a>>);

fn split_space_bindings<'a>(bindings: &'a [Binding<'a>]) -> BindingGroups<'a> {
    bindings
        .iter()
        .copied()
        .partition(|(key, _)| key.starts_with(HELP_SPACE_PREFIX))
}

fn binding_line(key: &str, desc: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("  {:<width$}", key, width = HELP_KEY_WIDTH),
            Style::default().fg(theme::cyan()),
        ),
        Span::styled(desc.to_string(), Style::default().fg(theme::fg())),
    ])
}

fn terminal_help_key(armed: bool, key: KeyEvent) -> bool {
    armed
        && key.code == KeyCode::Char(crate::modules::ssh::constants::KEY_HELP)
        && !key.modifiers.contains(KeyModifiers::CONTROL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_bracket_question_mark_opens_help_only_when_armed() {
        let plain = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE);
        let ctrl = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::CONTROL);
        assert!(!terminal_help_key(false, plain));
        assert!(terminal_help_key(true, plain));
        assert!(!terminal_help_key(true, ctrl));
        assert!(!terminal_help_key(
            true,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
        ));
    }

    #[test]
    fn split_space_bindings_groups_space_first() {
        let entries: &[(&str, &str)] = &[
            ("j/k", "Move"),
            ("Space m", "Move item"),
            ("Space / Enter", "Checkout"),
            ("c", "Commit"),
        ];
        let (space, direct) = split_space_bindings(entries);
        assert_eq!(
            space,
            vec![("Space m", "Move item"), ("Space / Enter", "Checkout")]
        );
        assert_eq!(direct, vec![("j/k", "Move"), ("c", "Commit")]);
    }

    #[test]
    fn help_panel_anchors_bottom_right() {
        let area = Rect::new(0, 0, 120, 40);
        let panel = help_panel_rect(area, 20);
        assert_eq!(panel.width, area.width * HELP_PANEL_WIDTH_PERCENT / 100);
        assert_eq!(panel.height, 20 + HELP_PANEL_BORDER_HEIGHT);
        assert_eq!(panel.right(), area.right() - HELP_PANEL_MARGIN_RIGHT);
        assert_eq!(panel.bottom(), area.bottom() - HELP_PANEL_MARGIN_BOTTOM);
    }

    #[test]
    fn help_panel_clamps_to_small_terminal() {
        let area = Rect::new(0, 0, 40, 12);
        let panel = help_panel_rect(area, 100);
        assert!(panel.width > 0 && panel.height > 0);
        assert!(panel.right() <= area.right());
        assert!(panel.bottom() <= area.bottom() - HELP_PANEL_MARGIN_BOTTOM);
    }

    #[test]
    fn toast_rect_anchors_bottom_right_and_stacks_command_preview() {
        let area = Rect::new(0, 0, 120, 40);
        let width = toast_width("git status --porcelain=v1", area.width);
        let cli = toast_rect(area, width, 0);
        assert_eq!(cli.right(), area.right() - TOAST_HORIZONTAL_MARGIN);
        assert_eq!(cli.y, area.bottom() - TOAST_BOTTOM_MARGIN);
        assert_eq!(cli.height, TOAST_HEIGHT);

        let info = toast_rect(area, width, TOAST_HEIGHT);
        assert_eq!(info.right(), cli.right());
        assert_eq!(info.y + TOAST_HEIGHT, cli.y);
    }

    #[test]
    fn toast_width_uses_display_width_and_clamps_to_area() {
        assert_eq!(toast_width("命令", 120), 4 + TOAST_HORIZONTAL_PADDING);
        assert_eq!(toast_width("a long message", 12), 8);
    }

    #[test]
    fn error_toast_stays_longer_than_info_toast() {
        assert!(toast_ttl_ticks(true) > toast_ttl_ticks(false));
        assert_eq!(toast_ttl_ticks(true), TOAST_TTL_ERROR_TICKS);
        assert_eq!(toast_ttl_ticks(false), TOAST_TTL_INFO_TICKS);
    }

    fn plain_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn error_toast(message: &str) -> Toast {
        Toast {
            message: message.to_string(),
            is_error: true,
            ttl_ticks: TOAST_TTL_ERROR_TICKS,
        }
    }

    #[test]
    fn error_toast_copies_full_message_with_y_and_confirms() {
        let mut toast = Some(error_toast("fatal: a long error message"));
        let mut copied = None;
        let consumed =
            copy_error_toast_if_requested(&mut toast, plain_key(KeyCode::Char('y')), |text| {
                copied = Some(text.to_string());
                Ok(())
            });
        assert!(consumed);
        assert_eq!(copied.as_deref(), Some("fatal: a long error message"));
        let toast = toast.expect("confirmation toast");
        assert_eq!(toast.message, MSG_ERROR_COPIED);
        assert!(!toast.is_error);
        assert_eq!(toast.ttl_ticks, TOAST_TTL_INFO_TICKS);
    }

    #[test]
    fn error_toast_copy_reports_clipboard_failure() {
        let mut toast = Some(error_toast("boom"));
        let consumed =
            copy_error_toast_if_requested(&mut toast, plain_key(KeyCode::Char('y')), |_| {
                Err("no clipboard".to_string())
            });
        assert!(consumed);
        let toast = toast.expect("failure toast");
        assert!(toast.is_error);
        assert_eq!(
            toast.message,
            format!("{MSG_ERROR_COPY_FAILED_PREFIX}no clipboard")
        );
    }

    #[test]
    fn error_toast_copy_ignores_non_error_toast_and_other_keys() {
        let mut info = Some(Toast {
            message: "saved".to_string(),
            is_error: false,
            ttl_ticks: TOAST_TTL_INFO_TICKS,
        });
        assert!(!copy_error_toast_if_requested(
            &mut info,
            plain_key(KeyCode::Char('y')),
            |_| Ok(())
        ));
        assert_eq!(info.as_ref().unwrap().message, "saved");

        let mut error = Some(error_toast("boom"));
        assert!(!copy_error_toast_if_requested(
            &mut error,
            plain_key(KeyCode::Char('Y')),
            |_| Ok(())
        ));
        assert!(!copy_error_toast_if_requested(
            &mut error,
            KeyEvent::new(KeyCode::Char('y'), KeyModifiers::CONTROL),
            |_| Ok(())
        ));
        assert_eq!(error.as_ref().unwrap().message, "boom");

        let mut none: Option<Toast> = None;
        assert!(!copy_error_toast_if_requested(
            &mut none,
            plain_key(KeyCode::Char('y')),
            |_| Ok(())
        ));
    }

    #[test]
    fn error_toast_min_width_fits_title_hint() {
        assert!(error_toast_min_width(120) >= 20);
        assert_eq!(error_toast_min_width(10), 6);
        assert_eq!(error_toast_min_width(u16::MAX), error_toast_min_width(120));
    }
}
