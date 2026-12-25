use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Tabs},
};
use tokio::sync::mpsc;

use crate::{
    action::Action,
    click::{self, Click, ClickTracker},
    modules::{
        Module, docker::DockerModule, git::GitModule, http::HttpModule, todo::TodoModule,
        utils::UtilsModule,
    },
    telescope::{TelescopeEntry, TelescopeState, TelescopeTarget},
    theme::{self, VimMode},
};

struct Toast {
    message: String,
    is_error: bool,
    ttl_ticks: u8,
}

pub struct App {
    pub should_quit: bool,
    pub active_tab: usize,
    pub show_help: bool,
    pub command_mode: bool,
    pub command_buffer: String,
    toast: Option<Toast>,
    command_history: Vec<String>,
    history_index: Option<usize>,
    docker: DockerModule,
    http: HttpModule,
    git: GitModule,
    utils: UtilsModule,
    todo: TodoModule,
    tick_count: u32,
    session_save_ticks: u32,
    click_tracker: ClickTracker,
    telescope: TelescopeState,
}

impl App {
    pub fn new(tx: &mpsc::UnboundedSender<Action>) -> Self {
        let session = crate::session::load();
        let mut docker = DockerModule::new(tx);
        docker.restore_session(
            session.docker_container_id.clone(),
            session.docker_sub_tab.as_deref(),
            session.docker_group_compose,
            session.docker_connection.as_deref(),
        );
        let mut http = HttpModule::new();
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
        if let Some(path) = session.git_repo_path.as_deref()
            && crate::modules::git::client::is_git_repo(std::path::Path::new(path))
        {
            crate::modules::git::client::set_repo_dir(std::path::PathBuf::from(path));
        }
        let mut git = GitModule::new(tx);
        git.restore_session(session.git_sub_tab.as_deref(), session.git_focus.as_deref());
        git.restore_repos(session.git_repos.clone());
        let current_repo = crate::modules::git::client::repo_dir()
            .to_string_lossy()
            .to_string();
        git.register_repo(current_repo);
        let utils = UtilsModule::new();
        let mut todo = TodoModule::new();
        todo.restore_session(
            session.todo_collection.as_deref(),
            session.todo_focus.as_deref(),
            session.todo_board_column.as_deref(),
            session.todo_list_selected,
            session.todo_board_selected,
        );
        let active_tab = if session.active_tab < 5 {
            session.active_tab
        } else {
            0
        };

        Self {
            should_quit: false,
            active_tab,
            show_help: false,
            command_mode: false,
            command_buffer: String::new(),
            toast: None,
            command_history: session.command_history,
            history_index: None,
            docker,
            http,
            git,
            utils,
            todo,
            tick_count: 0,
            session_save_ticks: (crate::config::get().session_save_secs * 1000
                / crate::config::get().tick_ms)
                .max(1) as u32,
            click_tracker: ClickTracker::new(),
            telescope: TelescopeState::new(),
        }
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
        let (git_sub_tab, git_focus) = self.git.session_snapshot();
        let session = crate::session::Session {
            active_tab: self.active_tab,
            docker_container_id: self.docker.session_container_id(),
            docker_sub_tab: Some(self.docker.sub_tab_key().to_string()),
            docker_group_compose: self.docker.group_by_compose,
            docker_connection: Some(self.docker.active_connection.clone()),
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
            git_sub_tab: Some(git_sub_tab),
            git_focus: Some(git_focus),
            git_repo_path: Some(
                crate::modules::git::client::repo_dir()
                    .to_string_lossy()
                    .to_string(),
            ),
            git_repos: self.git.registered_repos.clone(),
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
            _ => &self.utils,
        }
    }

    fn current_module_mut(&mut self) -> &mut dyn Module {
        match self.active_tab {
            0 => &mut self.todo,
            1 => &mut self.docker,
            2 => &mut self.http,
            3 => &mut self.git,
            _ => &mut self.utils,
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

    fn open_telescope(&mut self) {
        let mut entries = vec![
            TelescopeEntry {
                category: "Tab",
                label: "1:todo".to_string(),
                target: TelescopeTarget::Tab(0),
            },
            TelescopeEntry {
                category: "Tab",
                label: "2:docker".to_string(),
                target: TelescopeTarget::Tab(1),
            },
            TelescopeEntry {
                category: "Tab",
                label: "3:http".to_string(),
                target: TelescopeTarget::Tab(2),
            },
            TelescopeEntry {
                category: "Tab",
                label: "4:git".to_string(),
                target: TelescopeTarget::Tab(3),
            },
            TelescopeEntry {
                category: "Tab",
                label: "5:utils".to_string(),
                target: TelescopeTarget::Tab(4),
            },
            TelescopeEntry {
                category: "Utils",
                label: "JSON Formatter".to_string(),
                target: TelescopeTarget::UtilsTool("json"),
            },
            TelescopeEntry {
                category: "Utils",
                label: "Base64 Encode/Decode".to_string(),
                target: TelescopeTarget::UtilsTool("enc"),
            },
            TelescopeEntry {
                category: "Utils",
                label: "Text Diff".to_string(),
                target: TelescopeTarget::UtilsTool("diff"),
            },
            TelescopeEntry {
                category: "Utils",
                label: "JWT Decoder".to_string(),
                target: TelescopeTarget::UtilsTool("jwt"),
            },
            TelescopeEntry {
                category: "Utils",
                label: "KillPort".to_string(),
                target: TelescopeTarget::UtilsTool("port"),
            },
        ];

        for (idx, req) in self.http.collections.iter().enumerate() {
            entries.push(TelescopeEntry {
                category: "HTTP",
                label: format!("{} {}", req.method.as_str(), req.name),
                target: TelescopeTarget::HttpCollection(idx),
            });
        }
        for c in &self.docker.containers {
            entries.push(TelescopeEntry {
                category: "Docker",
                label: format!("{} ({})", c.name, c.state),
                target: TelescopeTarget::DockerContainer(c.id.clone()),
            });
        }
        for b in &self.git.branches {
            entries.push(TelescopeEntry {
                category: "Git",
                label: format!("branch: {}", b.name),
                target: TelescopeTarget::GitBranch(b.name.clone()),
            });
        }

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
            TelescopeTarget::DockerContainer(id) => {
                self.active_tab = 1;
                self.docker
                    .restore_session(Some(id), Some("containers"), false, None);
            }
            TelescopeTarget::GitBranch(_name) => {
                self.active_tab = 3;
                self.git.restore_session(Some("branches"), None);
            }
            TelescopeTarget::UtilsTool(cmd) => {
                self.active_tab = 4;
                self.utils.handle_command(cmd, tx);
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
            "utils" | "5" => {
                let _ = tx.send(Action::SwitchTab(4));
            }
            "help" | "h" => {
                self.show_help = true;
            }
            _ => {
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

        // Help floating window
        if self.show_help {
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')
            ) {
                self.show_help = false;
            }
            return;
        }

        // If active module is in INSERT / SEARCH / MODAL, delegate directly
        if self.current_module().is_capturing_input() {
            self.current_module_mut().handle_key(key, tx);
            return;
        }

        // Neovim Normal-mode global keys
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('p') {
            self.open_telescope();
            return;
        }
        match key.code {
            KeyCode::Char(':') => {
                self.command_mode = true;
                self.command_buffer.clear();
                self.history_index = None;
                return;
            }
            KeyCode::Char('q') => {
                let _ = tx.send(Action::Quit);
                return;
            }
            KeyCode::Char('?') => {
                self.show_help = true;
                return;
            }
            KeyCode::Char('1') => {
                let _ = tx.send(Action::SwitchTab(0));
                return;
            }
            KeyCode::Char('2') => {
                let _ = tx.send(Action::SwitchTab(1));
                return;
            }
            KeyCode::Char('3') => {
                let _ = tx.send(Action::SwitchTab(2));
                return;
            }
            KeyCode::Char('4') => {
                let _ = tx.send(Action::SwitchTab(3));
                return;
            }
            KeyCode::Char('5') => {
                let _ = tx.send(Action::SwitchTab(4));
                return;
            }
            _ => {}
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
                Click::CloseHelp => self.show_help = false,
                Click::DismissToast => self.toast = None,
                Click::ToggleHelp => self.show_help = !self.show_help,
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
            }
            Action::SwitchTab(idx) => {
                if *idx < 5 {
                    self.active_tab = *idx;
                    self.save_session();
                }
            }
            Action::Notify { message, is_error } => {
                self.toast = Some(Toast {
                    message: message.clone(),
                    is_error: *is_error,
                    ttl_ticks: 12,
                });
            }
            Action::ExecShell { .. }
            | Action::Docker(_)
            | Action::Http(_)
            | Action::Git(_)
            | Action::Utils(_) => {}
        }

        self.docker.update(action, tx);
        self.http.update(action, tx);
        self.git.update(action, tx);
        self.utils.update(action, tx);
        self.todo.update(action, tx);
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

        if let Some(toast) = &self.toast {
            self.render_toast(frame, area, toast);
        }

        if self.show_help {
            self.render_help_modal(frame, area);
        }

        if self.telescope.active {
            self.telescope.render(frame, area);
        }
    }

    fn render_bufferline(&self, frame: &mut Frame, area: Rect) {
        let title_strs = [" 1:todo ", " 2:docker ", " 3:http ", " 4:git ", " 5:utils "];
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

        let prefix_width: u16 = spans
            .iter()
            .map(|s| {
                s.content
                    .chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum::<usize>()
            })
            .sum::<usize>() as u16;
        let hints = "  │  ?:help  ::cmd  1-5:buf  q:quit";
        click::add(
            Rect {
                x: area.x + prefix_width.saturating_add(5).min(area.width),
                y: area.y,
                width: 6,
                height: area.height,
            },
            Click::ToggleHelp,
        );
        click::add(
            Rect {
                x: area.x + prefix_width.saturating_add(13).min(area.width),
                y: area.y,
                width: 5,
                height: area.height,
            },
            Click::CommandMode,
        );

        spans.push(Span::styled(
            hints,
            Style::default()
                .bg(theme::bg_surface())
                .fg(theme::fg_muted()),
        ));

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
            let mut spans = Vec::new();
            for (i, (key, desc)) in self
                .current_module()
                .keybindings()
                .iter()
                .take(7)
                .enumerate()
            {
                if i > 0 {
                    spans.push(Span::styled("  ", Style::default().fg(theme::fg_muted())));
                }
                spans.push(Span::styled(
                    *key,
                    Style::default()
                        .fg(theme::magenta())
                        .add_modifier(Modifier::BOLD),
                ));
                spans.push(Span::styled(
                    format!(":{desc}"),
                    Style::default().fg(theme::fg_muted()),
                ));
            }
            Line::from(spans)
        };

        frame.render_widget(
            Paragraph::new(line).style(Style::default().bg(theme::bg_surface())),
            area,
        );
    }

    fn render_toast(&self, frame: &mut Frame, area: Rect, toast: &Toast) {
        let width = (toast.message.len() as u16 + 6).min(area.width.saturating_sub(4));
        let toast_area = Rect {
            x: area.width.saturating_sub(width + 2),
            y: area.height.saturating_sub(5),
            width,
            height: 3,
        };

        let border_color = if toast.is_error {
            theme::red()
        } else {
            theme::green()
        };

        click::add(toast_area, Click::DismissToast);
        frame.render_widget(Clear, toast_area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                if toast.is_error {
                    " ⚠ Error "
                } else {
                    " ● Info "
                },
                Style::default()
                    .fg(border_color)
                    .add_modifier(Modifier::BOLD),
            ));
        let p = Paragraph::new(toast.message.as_str())
            .block(block)
            .style(Style::default().fg(theme::fg()));
        frame.render_widget(p, toast_area);
    }

    fn render_help_modal(&self, frame: &mut Frame, area: Rect) {
        let modal_area = theme::centered_rect(area, 68, 30);

        let mut lines = vec![
            Line::from(Span::styled(
                " Global Neovim Keybindings",
                Style::default()
                    .fg(theme::yellow())
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from("  1 - 5         Switch buffer (todo/docker/http/git/utils)"),
            Line::from("  :             Command mode (:q, :w, :send, :refresh, :http)"),
            Line::from("  ?             Toggle this floating help"),
            Line::from("  q / Ctrl+C    Quit"),
            Line::from("  Session (tab + selections) is saved automatically"),
            Line::from(""),
            Line::from(Span::styled(
                match self.current_module().focus_context() {
                    Some(ctx) => {
                        format!(" {} · {} Keybindings", self.current_module().title(), ctx)
                    }
                    None => format!(" {} Keybindings", self.current_module().title()),
                },
                Style::default()
                    .fg(theme::blue())
                    .add_modifier(Modifier::BOLD),
            )),
        ];

        for (k, d) in self.current_module().keybindings() {
            lines.push(Line::from(vec![
                Span::styled(format!("  {:<14}", k), Style::default().fg(theme::cyan())),
                Span::styled(*d, Style::default().fg(theme::fg())),
            ]));
        }

        frame.render_widget(Clear, modal_area);
        click::add(area, Click::CloseHelp);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(Style::default().fg(theme::blue()))
            .style(Style::default().bg(theme::bg_float()))
            .title(Span::styled(
                " ? Help (Esc / ? to close) ",
                Style::default()
                    .fg(theme::blue())
                    .add_modifier(Modifier::BOLD),
            ));
        let p = Paragraph::new(lines)
            .block(block)
            .alignment(Alignment::Left);
        frame.render_widget(p, modal_area);
    }
}
