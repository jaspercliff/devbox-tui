use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use tokio::sync::mpsc;

use crate::{action::Action, modules::Module, theme::VimMode};

use super::client;
use super::constants::*;
use super::pty;
use super::state::{
    CollectionNameMode, SshDialog, SshFocus, SshModule, TransferDirection, TransferSide,
};
use super::ui;

impl Module for SshModule {
    fn title(&self) -> &'static str {
        MODULE_TITLE
    }

    fn is_capturing_input(&self) -> bool {
        self.session.is_some() || self.filter_mode || !matches!(self.dialog, SshDialog::None)
    }

    fn vim_mode(&self) -> VimMode {
        if self.session.is_some() {
            return VimMode::Insert;
        }
        if self.filter_mode {
            VimMode::Search
        } else if let SshDialog::Transfer(ts) = &self.dialog {
            if ts.path_input.is_some() {
                VimMode::Search
            } else {
                VimMode::Normal
            }
        } else if matches!(self.dialog, SshDialog::None) {
            VimMode::Normal
        } else {
            VimMode::Insert
        }
    }

    fn status_context(&self) -> String {
        if let Some(session) = &self.session {
            return format!(
                "{FOCUS_LABEL_TERMINAL} ({}){}",
                session.alias,
                if session.disconnect_armed {
                    LABEL_TERMINAL_ESC_HINT
                } else {
                    LABEL_EMPTY
                }
            );
        }
        if matches!(self.dialog, SshDialog::Transfer(_)) {
            return LABEL_DIALOG_TRANSFER_CONTEXT.to_string();
        }
        let focus = match self.focus {
            SshFocus::Collections => FOCUS_LABEL_COLLECTIONS,
            SshFocus::Hosts => FOCUS_LABEL_HOSTS,
            SshFocus::Forwards => FOCUS_LABEL_FORWARDS,
            SshFocus::Terminal => FOCUS_LABEL_TERMINAL,
        };
        format!(
            "{focus} ({}) · forwards ({})",
            self.filtered_hosts().len(),
            self.forwards.len()
        )
    }

    fn focus_context(&self) -> Option<String> {
        if matches!(self.dialog, SshDialog::Transfer(_)) {
            return Some(format!(
                "{} · {}",
                MODULE_TITLE.to_ascii_lowercase(),
                LABEL_DIALOG_TRANSFER_CONTEXT
            ));
        }
        let focus = match self.focus {
            SshFocus::Collections => FOCUS_LABEL_COLLECTIONS,
            SshFocus::Hosts => FOCUS_LABEL_HOSTS,
            SshFocus::Forwards => FOCUS_LABEL_FORWARDS,
            SshFocus::Terminal => FOCUS_LABEL_TERMINAL,
        };
        let mut parts = vec![MODULE_TITLE.to_ascii_lowercase(), focus.to_string()];
        if self.filter_mode {
            parts.push("Filter".to_string());
        } else if !matches!(self.dialog, SshDialog::None) {
            parts.push("Insert".to_string());
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        KEY_BINDINGS
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        self.handle_update(action, tx);
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if self.session.is_some() {
            self.handle_terminal_key(key, tx);
            return;
        }
        if self.handle_dialog_key(key, tx) {
            return;
        }
        if self.filter_mode {
            self.handle_filter_key(key);
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('h') => {
                    self.focus = SshFocus::Collections;
                    return;
                }
                KeyCode::Char('j') => {
                    self.focus = SshFocus::Forwards;
                    return;
                }
                KeyCode::Char('l') => {
                    self.focus = SshFocus::Terminal;
                    return;
                }
                KeyCode::Char('d') => {
                    self.output_scroll = self.output_scroll.saturating_add(SCROLL_PAGE);
                    return;
                }
                KeyCode::Char('u') => {
                    self.output_scroll = self.output_scroll.saturating_sub(SCROLL_PAGE);
                    return;
                }
                _ => {}
            }
        }

        match key.code {
            KeyCode::Tab => {
                self.focus = match self.focus {
                    SshFocus::Collections => SshFocus::Hosts,
                    SshFocus::Hosts => SshFocus::Forwards,
                    SshFocus::Forwards => SshFocus::Terminal,
                    SshFocus::Terminal => SshFocus::Collections,
                };
            }
            KeyCode::Char('j') | KeyCode::Down => match self.focus {
                SshFocus::Collections => self.move_collection_selection(1),
                SshFocus::Hosts => self.move_host_selection(1),
                SshFocus::Forwards => self.move_forward_selection(1),
                SshFocus::Terminal => {
                    self.output_scroll = self.output_scroll.saturating_add(SCROLL_STEP)
                }
            },
            KeyCode::Char('k') | KeyCode::Up => match self.focus {
                SshFocus::Collections => self.move_collection_selection(-1),
                SshFocus::Hosts => self.move_host_selection(-1),
                SshFocus::Forwards => self.move_forward_selection(-1),
                SshFocus::Terminal => {
                    self.output_scroll = self.output_scroll.saturating_sub(SCROLL_STEP)
                }
            },
            KeyCode::Char('g') | KeyCode::Home => match self.focus {
                SshFocus::Collections => self.select_collection(0),
                SshFocus::Hosts => self.hosts_state.select(Some(0)),
                SshFocus::Forwards => self.forwards_state.select(Some(0)),
                SshFocus::Terminal => self.output_scroll = 0,
            },
            KeyCode::Char('G') | KeyCode::End => match self.focus {
                SshFocus::Collections => {
                    self.select_collection(self.collection_rows().len().saturating_sub(1));
                }
                SshFocus::Hosts => {
                    let len = self.filtered_hosts().len();
                    if len > 0 {
                        self.hosts_state.select(Some(len - 1));
                    }
                }
                SshFocus::Forwards => {
                    let len = self.forwards.len();
                    if len > 0 {
                        self.forwards_state.select(Some(len - 1));
                    }
                }
                SshFocus::Terminal => {
                    self.output_scroll = self.output_scroll.saturating_add(MAX_OUTPUT_LINES);
                }
            },
            KeyCode::Enter | KeyCode::Char('l') if self.focus == SshFocus::Collections => {
                self.focus = SshFocus::Hosts;
            }
            KeyCode::Enter => {
                if let Some(host) = self.selected_host() {
                    let alias = host.alias.clone();
                    self.connect_interactive(&alias, tx);
                } else {
                    notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                }
            }
            KeyCode::Char(KEY_ADD_HOST) => self.open_add_host_dialog(),
            KeyCode::Char(KEY_NEW_COLLECTION) => {
                self.open_collection_name_dialog(CollectionNameMode::Create);
            }
            KeyCode::Char(KEY_ADD_TO_COLLECTION) => self.open_collection_pick_dialog(tx),
            KeyCode::Char(KEY_REMOVE_FROM_COLLECTION) => {
                self.remove_host_from_collection(tx);
            }
            KeyCode::Char(KEY_HOST_NOTE) => self.open_host_note_dialog(tx),
            KeyCode::Char('c') => self.open_command_dialog(),
            KeyCode::Char(KEY_TRANSFER) => self.open_transfer(tx),
            KeyCode::Char('f') => self.open_forward_dialog(),
            KeyCode::Char('x') if self.focus == SshFocus::Collections => {
                self.delete_collection(tx);
            }
            KeyCode::Char('x') => self.stop_forward(tx),
            KeyCode::Char('r') if self.focus == SshFocus::Collections => {
                if self.active_collection.is_some() {
                    self.open_collection_name_dialog(CollectionNameMode::Rename);
                } else {
                    notify(tx, MSG_NO_COLLECTION_SELECTED.to_string(), true);
                }
            }
            KeyCode::Char('r') => self.reload_hosts(tx),
            KeyCode::Char('/') => self.filter_mode = true,
            KeyCode::Esc if !self.filter.is_empty() => {
                self.filter.clear();
                self.hosts_state.select(Some(0));
            }
            KeyCode::Char('y') => self.copy_selected_command(tx),
            _ => {}
        }
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if cmd == CMD_SSH || cmd.starts_with(&format!("{CMD_SSH}{CMD_ARG_SEPARATOR}")) {
            let arg = cmd.strip_prefix(CMD_SSH).unwrap_or("").trim();
            if arg.is_empty() {
                if let Some(host) = self.selected_host() {
                    let alias = host.alias.clone();
                    self.connect_interactive(&alias, tx);
                } else {
                    notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                }
            } else {
                self.connect_interactive(arg, tx);
            }
            return true;
        }
        if cmd == CMD_SSH_ADD {
            self.open_add_host_dialog();
            return true;
        }
        if cmd == CMD_SSH_RELOAD {
            self.reload_hosts(tx);
            return true;
        }
        if cmd == CMD_SSH_TRANSFER {
            self.open_transfer(tx);
            return true;
        }
        if let Some(rest) = cmd
            .strip_prefix(CMD_SSH_CMD)
            .and_then(|r| r.strip_prefix(CMD_ARG_SEPARATOR))
        {
            if let Some((alias, command)) = rest.trim().split_once(char::is_whitespace) {
                self.run_command(alias, command, tx);
            } else {
                if let Some(host) = self.selected_host() {
                    let alias = host.alias.clone();
                    self.run_command(&alias, rest.trim(), tx);
                } else {
                    notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                }
            }
            return true;
        }
        if let Some(rest) = cmd
            .strip_prefix(CMD_SSH_FORWARD)
            .and_then(|r| r.strip_prefix(CMD_ARG_SEPARATOR))
        {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() == 4
                && let (Some(local), Some(remote_port)) =
                    (client::parse_port(parts[1]), client::parse_port(parts[3]))
            {
                self.start_forward(parts[0], local, parts[2], remote_port, tx);
            } else {
                notify(tx, MSG_INVALID_PORT.to_string(), true);
            }
            return true;
        }
        false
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

    fn handle_mouse(&mut self, mouse: MouseEvent, _tx: &mpsc::UnboundedSender<Action>) {
        let delta = match mouse.kind {
            MouseEventKind::ScrollUp => -1,
            MouseEventKind::ScrollDown => 1,
            _ => return,
        };
        if self.session.is_some() {
            return;
        }
        let pick_max = self.collection_pick_rows().len().saturating_sub(1) as isize;
        match &mut self.dialog {
            SshDialog::Transfer(ts) => {
                if ts.path_input.is_none() {
                    ts.move_cursor(ts.side, delta);
                }
            }
            SshDialog::CollectionPick { cursor, .. } => {
                *cursor = (*cursor as isize + delta).clamp(0, pick_max) as usize;
            }
            SshDialog::None => match self.focus {
                SshFocus::Collections => self.move_collection_selection(delta),
                SshFocus::Hosts => self.move_host_selection(delta),
                SshFocus::Forwards => self.move_forward_selection(delta),
                SshFocus::Terminal => {
                    self.output_scroll = if delta > 0 {
                        self.output_scroll.saturating_add(SCROLL_STEP)
                    } else {
                        self.output_scroll.saturating_sub(SCROLL_STEP)
                    };
                }
            },
            _ => {}
        }
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_ssh(self, frame, area);
    }
}

impl SshModule {
    fn handle_terminal_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char(KEY_ESC_PREFIX) | KeyCode::Null) {
            if let Some(session) = &mut self.session {
                session.disconnect_armed = !session.disconnect_armed;
            }
            return;
        }
        let armed = self.session.as_ref().is_some_and(|s| s.disconnect_armed);
        if armed {
            match key.code {
                KeyCode::Char(KEY_DISCONNECT) if !ctrl => {
                    self.disconnect_terminal();
                    notify(tx, MSG_TERMINAL_DISCONNECTED.to_string(), false);
                    return;
                }
                KeyCode::Char(KEY_TRANSFER) if !ctrl => {
                    self.disconnect_terminal();
                    self.open_transfer(tx);
                    return;
                }
                KeyCode::Esc | KeyCode::Enter => {
                    if let Some(session) = &mut self.session {
                        session.disconnect_armed = false;
                    }
                    return;
                }
                _ => {
                    if let Some(session) = &mut self.session {
                        session.disconnect_armed = false;
                    }
                }
            }
        }
        let application_cursor = self
            .session
            .as_ref()
            .is_some_and(|session| session.application_cursor());
        let bytes = pty::encode_key(key, application_cursor);
        if bytes.is_empty() {
            return;
        }
        let result = self.session.as_mut().map(|session| session.write(&bytes));
        if let Some(Err(err)) = result {
            self.disconnect_terminal();
            notify(tx, format!("{MSG_TERMINAL_INPUT_FAILED}{err}"), true);
        }
    }

    fn handle_filter_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Enter => {
                self.filter_mode = false;
            }
            KeyCode::Backspace => {
                self.filter.pop();
                self.hosts_state.select(Some(0));
            }
            KeyCode::Char(c) if !c.is_control() => {
                self.filter.push(c);
                self.hosts_state.select(Some(0));
            }
            _ => {}
        }
    }

    fn handle_dialog_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if matches!(self.dialog, SshDialog::Transfer(_)) {
            self.handle_transfer_key(key, tx);
            return true;
        }
        if matches!(self.dialog, SshDialog::None) {
            return false;
        }
        match key.code {
            KeyCode::Esc => {
                self.cancel_dialog();
                return true;
            }
            KeyCode::Enter => {
                self.submit_dialog(tx);
                return true;
            }
            _ => {}
        }
        let parent_options = self.parent_options();
        let pick_max = self.collection_pick_rows().len().saturating_sub(1);
        match &mut self.dialog {
            SshDialog::None | SshDialog::Transfer(_) => true,
            SshDialog::Command { buffer } => {
                match key.code {
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) if !c.is_control() => buffer.push(c),
                    _ => {}
                }
                true
            }
            SshDialog::Forward {
                local_port,
                remote_host,
                remote_port,
                field,
            } => {
                match key.code {
                    KeyCode::Tab | KeyCode::BackTab => {
                        *field = if key.code == KeyCode::Tab {
                            (*field + 1) % DIALOG_FIELD_COUNT
                        } else {
                            (*field + DIALOG_FIELD_COUNT - 1) % DIALOG_FIELD_COUNT
                        };
                    }
                    KeyCode::Backspace => match *field {
                        DIALOG_FIELD_LOCAL => {
                            local_port.pop();
                        }
                        DIALOG_FIELD_REMOTE_HOST => {
                            remote_host.pop();
                        }
                        _ => {
                            remote_port.pop();
                        }
                    },
                    KeyCode::Char(c) if !c.is_control() => match *field {
                        DIALOG_FIELD_LOCAL
                            if c.is_ascii_digit() && local_port.len() < PORT_INPUT_MAX_LEN =>
                        {
                            local_port.push(c);
                        }
                        DIALOG_FIELD_REMOTE_HOST
                            if client::is_valid_remote_host(&format!("{remote_host}{c}")) =>
                        {
                            remote_host.push(c);
                        }
                        DIALOG_FIELD_REMOTE_PORT
                            if c.is_ascii_digit() && remote_port.len() < PORT_INPUT_MAX_LEN =>
                        {
                            remote_port.push(c);
                        }
                        _ => {}
                    },
                    _ => {}
                }
                true
            }
            SshDialog::CollectionName {
                mode,
                buffer,
                parent,
            } => {
                match key.code {
                    KeyCode::Tab if *mode == CollectionNameMode::Create => {
                        let current = parent_options
                            .iter()
                            .position(|item| item.as_deref() == parent.as_deref())
                            .unwrap_or(0);
                        *parent = parent_options[(current + 1) % parent_options.len()].clone();
                    }
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c)
                        if !c.is_control() && buffer.len() < MAX_COLLECTION_NAME_LEN =>
                    {
                        buffer.push(c);
                    }
                    _ => {}
                }
                true
            }
            SshDialog::CollectionPick { cursor, .. } => {
                match key.code {
                    KeyCode::Char('j') | KeyCode::Down => {
                        *cursor = (*cursor + 1).min(pick_max);
                    }
                    KeyCode::Char('k') | KeyCode::Up => {
                        *cursor = cursor.saturating_sub(1);
                    }
                    _ => {}
                }
                true
            }
            SshDialog::HostNote { buffer, .. } => {
                match key.code {
                    KeyCode::Backspace => {
                        buffer.pop();
                    }
                    KeyCode::Char(c) if !c.is_control() && buffer.len() < MAX_HOST_NOTE_LEN => {
                        buffer.push(c);
                    }
                    _ => {}
                }
                true
            }
            SshDialog::HostAdd {
                alias,
                hostname,
                user,
                port,
                identity_file,
                field,
            } => {
                match key.code {
                    KeyCode::Tab | KeyCode::BackTab => {
                        *field = if key.code == KeyCode::Tab {
                            (*field + 1) % DIALOG_HOST_FIELD_COUNT
                        } else {
                            (*field + DIALOG_HOST_FIELD_COUNT - 1) % DIALOG_HOST_FIELD_COUNT
                        };
                    }
                    KeyCode::Backspace => match *field {
                        DIALOG_HOST_FIELD_ALIAS => {
                            alias.pop();
                        }
                        DIALOG_HOST_FIELD_HOSTNAME => {
                            hostname.pop();
                        }
                        DIALOG_HOST_FIELD_USER => {
                            user.pop();
                        }
                        DIALOG_HOST_FIELD_PORT => {
                            port.pop();
                        }
                        _ => {
                            identity_file.pop();
                        }
                    },
                    KeyCode::Char(c) if !c.is_control() => match *field {
                        DIALOG_HOST_FIELD_ALIAS
                            if client::is_valid_alias(&format!("{alias}{c}")) =>
                        {
                            alias.push(c);
                        }
                        DIALOG_HOST_FIELD_HOSTNAME
                            if client::is_valid_remote_host(&format!("{hostname}{c}")) =>
                        {
                            hostname.push(c);
                        }
                        DIALOG_HOST_FIELD_USER
                            if client::validate_username(&format!("{user}{c}")).is_ok() =>
                        {
                            user.push(c);
                        }
                        DIALOG_HOST_FIELD_PORT
                            if c.is_ascii_digit() && port.len() < PORT_INPUT_MAX_LEN =>
                        {
                            port.push(c);
                        }
                        DIALOG_HOST_FIELD_IDENTITY
                            if client::validate_identity_file(&format!("{identity_file}{c}"))
                                .is_ok() =>
                        {
                            identity_file.push(c);
                        }
                        _ => {}
                    },
                    _ => {}
                }
                true
            }
        }
    }

    fn handle_transfer_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        let SshDialog::Transfer(ts) = &mut self.dialog else {
            return;
        };
        if ts.path_input.is_some() {
            match key.code {
                KeyCode::Esc => ts.path_input = None,
                KeyCode::Enter => ts.apply_path_input(tx),
                KeyCode::Backspace => {
                    if let Some(input) = &mut ts.path_input {
                        input.pop();
                    }
                }
                KeyCode::Char(c) if !c.is_control() => {
                    if let Some(input) = &mut ts.path_input
                        && input.len() < PATH_MAX_LEN
                    {
                        input.push(c);
                    }
                }
                _ => {}
            }
            return;
        }
        if key.code == KeyCode::Esc {
            self.dialog = SshDialog::None;
            return;
        }
        if ts.busy {
            return;
        }
        match key.code {
            KeyCode::Tab | KeyCode::BackTab => {
                ts.side = match ts.side {
                    TransferSide::Local => TransferSide::Remote,
                    TransferSide::Remote => TransferSide::Local,
                };
            }
            KeyCode::Left => ts.side = TransferSide::Local,
            KeyCode::Right => ts.side = TransferSide::Remote,
            KeyCode::Char('j') | KeyCode::Down => ts.move_cursor(ts.side, 1),
            KeyCode::Char('k') | KeyCode::Up => ts.move_cursor(ts.side, -1),
            KeyCode::Char('g') | KeyCode::Home => ts.cursor_to_edge(ts.side, true),
            KeyCode::Char('G') | KeyCode::End => ts.cursor_to_edge(ts.side, false),
            KeyCode::Char(' ') => ts.toggle_selection(ts.side),
            KeyCode::Enter => {
                let side = ts.side;
                let Some(entry) = ts.entries(side).get(ts.cursor(side)).cloned() else {
                    return;
                };
                if entry.is_dir {
                    ts.navigate(side, &entry.name, tx);
                } else {
                    ts.toggle_selection(side);
                }
            }
            KeyCode::Backspace | KeyCode::Char('u') => {
                let side = ts.side;
                ts.go_parent(side, tx);
            }
            KeyCode::Char('/') => {
                let current = ts.path(ts.side).to_string();
                ts.path_input = Some(current);
            }
            KeyCode::Char('r') => ts.refresh(tx),
            KeyCode::Char('l') => ts.start_transfer(TransferDirection::Upload, tx),
            KeyCode::Char('h') => ts.start_transfer(TransferDirection::Download, tx),
            _ => {}
        }
    }
}

fn notify(tx: &mpsc::UnboundedSender<Action>, message: String, is_error: bool) {
    let _ = tx.send(Action::Notify { message, is_error });
}
