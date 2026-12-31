use super::constants::*;
use super::state::*;
use super::tools;
use super::ui;
use crate::{
    action::{Action, UtilsAction},
    external_edit::ExternalEdit,
    modules::Module,
    modules::utils::tools::{copy_error_to_clipboard, copy_to_clipboard},
    modules::utils::tools::{kill_pid, kill_port},
    theme::VimMode,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use ratatui::{Frame, layout::Rect};
use tokio::sync::mpsc;

fn is_open_editor_key(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char(KEY_OPEN_EDITOR)
}

impl UtilsModule {
    fn active_edit_target(&self) -> Option<UtilsEditTarget> {
        match (self.sub_tab, self.focus) {
            (UtilsSubTab::Json, UtilsFocus::InputA) => Some(UtilsEditTarget::Json),
            (UtilsSubTab::Base64, UtilsFocus::InputA) => Some(UtilsEditTarget::Base64),
            (UtilsSubTab::Jwt, UtilsFocus::InputA) => Some(UtilsEditTarget::Jwt),
            (UtilsSubTab::Diff, UtilsFocus::InputA) => Some(UtilsEditTarget::DiffLeft),
            (UtilsSubTab::Diff, UtilsFocus::InputBOrOutput) => Some(UtilsEditTarget::DiffRight),
            _ => None,
        }
    }

    fn edit_target_content(&self, target: UtilsEditTarget) -> String {
        match target {
            UtilsEditTarget::Json => self.json_input.lines().join("\n"),
            UtilsEditTarget::Base64 => self.b64_input.lines().join("\n"),
            UtilsEditTarget::Jwt => self.jwt_input.lines().join(""),
            UtilsEditTarget::DiffLeft => self.diff_left.lines().join("\n"),
            UtilsEditTarget::DiffRight => self.diff_right.lines().join("\n"),
        }
    }

    /// Hand the focused input over to the external editor (`Ctrl+E`).
    fn open_current_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(target) = self.active_edit_target() else {
            let _ = tx.send(Action::Notify {
                message: MSG_EDITOR_NO_TARGET.to_string(),
                is_error: true,
            });
            return;
        };
        let content = self.edit_target_content(target);
        match ExternalEdit::stage(target.file_name(), &content) {
            Ok(edit) => {
                edit.open(tx);
                self.external_edit = Some(UtilsExternalEdit::new(target, edit));
            }
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
            }
        }
    }

    fn poll_external_edit(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(session) = self.external_edit.as_mut() else {
            return;
        };
        let Some(text) = session.edit.poll() else {
            return;
        };
        let target = session.target;
        self.apply_external_edit(target, &text);
        let _ = tx.send(Action::Notify {
            message: format!(
                "{MSG_EDITOR_UPDATED_PREFIX}{}{MSG_EDITOR_UPDATED_SUFFIX}",
                target.label()
            ),
            is_error: false,
        });
    }

    fn apply_external_edit(&mut self, target: UtilsEditTarget, text: &str) {
        match target {
            UtilsEditTarget::Json => {
                self.json_input = Self::make_textarea(text);
                self.run_json_format(false);
            }
            UtilsEditTarget::Base64 => {
                self.b64_input = Self::make_textarea(text);
            }
            UtilsEditTarget::Jwt => {
                self.jwt_input = Self::make_textarea(text);
                self.run_jwt_decode();
            }
            UtilsEditTarget::DiffLeft => {
                self.diff_left = Self::make_textarea(text);
                self.recompute_diff();
            }
            UtilsEditTarget::DiffRight => {
                self.diff_right = Self::make_textarea(text);
                self.recompute_diff();
            }
        }
    }
}

impl UtilsModule {
    fn cycle_tool(&mut self, forward: bool, tx: &mpsc::UnboundedSender<Action>) {
        self.sub_tab = if forward {
            match self.sub_tab {
                UtilsSubTab::Json => UtilsSubTab::Base64,
                UtilsSubTab::Base64 => UtilsSubTab::Diff,
                UtilsSubTab::Diff => UtilsSubTab::Jwt,
                UtilsSubTab::Jwt => UtilsSubTab::KillPort,
                UtilsSubTab::KillPort => UtilsSubTab::Json,
            }
        } else {
            match self.sub_tab {
                UtilsSubTab::Json => UtilsSubTab::KillPort,
                UtilsSubTab::Base64 => UtilsSubTab::Json,
                UtilsSubTab::Diff => UtilsSubTab::Base64,
                UtilsSubTab::Jwt => UtilsSubTab::Diff,
                UtilsSubTab::KillPort => UtilsSubTab::Jwt,
            }
        };
        self.focus = UtilsFocus::InputA;
        if self.sub_tab == UtilsSubTab::KillPort {
            self.refresh_ports(tx);
        }
    }

    fn handle_leader_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        match key.code {
            KeyCode::Char('c') => self.clear_current(tx),
            KeyCode::Char('r') => match self.sub_tab {
                UtilsSubTab::Diff => self.recompute_diff(),
                UtilsSubTab::Jwt => self.run_jwt_decode(),
                UtilsSubTab::KillPort => self.refresh_ports(tx),
                UtilsSubTab::Json | UtilsSubTab::Base64 => {}
            },
            KeyCode::Char('m') if self.sub_tab == UtilsSubTab::Json => {
                self.run_json_format(true);
            }
            KeyCode::Char('e') if self.sub_tab == UtilsSubTab::Base64 => {
                self.run_b64(true);
            }
            KeyCode::Char('d') if self.sub_tab == UtilsSubTab::Base64 => {
                self.run_b64(false);
            }
            KeyCode::Char('u') if self.sub_tab == UtilsSubTab::Base64 => {
                self.b64_url_safe = !self.b64_url_safe;
            }
            KeyCode::Char('X') if self.sub_tab == UtilsSubTab::KillPort => {
                self.confirm_kill_pid(true);
            }
            KeyCode::Char('K') if self.sub_tab == UtilsSubTab::KillPort => {
                if let Ok(Some(port)) = self.parsed_port_filter() {
                    self.port_confirm = Some(PortConfirm::Port { port, force: false });
                } else {
                    let _ = tx.send(Action::Notify {
                        message: "Press / to enter a port number first".to_string(),
                        is_error: true,
                    });
                }
            }
            _ => {}
        }
    }

    fn confirm_kill_pid(&mut self, force: bool) {
        if let Some(idx) = self.port_table_state.selected()
            && let Some(proc_item) = self.port_processes.get(idx)
        {
            self.port_confirm = Some(PortConfirm::Pid {
                pid: proc_item.pid.clone(),
                command: proc_item.command.clone(),
                force,
            });
        }
    }

    fn clear_current(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        match (self.sub_tab, self.focus) {
            (UtilsSubTab::Json, _) => {
                self.json_input = Self::make_textarea("");
                self.json_output.clear();
                self.json_error = None;
            }
            (UtilsSubTab::Base64, _) => {
                self.b64_input = Self::make_textarea("");
                self.b64_output.clear();
                self.b64_error = None;
            }
            (UtilsSubTab::Jwt, _) => {
                self.jwt_input = Self::make_textarea("");
                self.jwt_decoded = None;
                self.jwt_error = None;
            }
            (UtilsSubTab::Diff, UtilsFocus::InputBOrOutput) => {
                self.diff_right = Self::make_textarea("");
                self.recompute_diff();
            }
            (UtilsSubTab::Diff, _) => {
                self.diff_left = Self::make_textarea("");
                self.recompute_diff();
            }
            (UtilsSubTab::KillPort, _) => {
                self.port_filter.clear();
                self.refresh_ports(tx);
            }
        }
    }
}

impl Module for UtilsModule {
    fn title(&self) -> &'static str {
        "Utils"
    }

    fn is_capturing_input(&self) -> bool {
        self.insert_mode || self.port_filter_mode || self.port_confirm.is_some()
    }

    fn vim_mode(&self) -> VimMode {
        if self.insert_mode {
            VimMode::Insert
        } else if self.port_filter_mode {
            VimMode::Search
        } else if self.port_confirm.is_some() {
            VimMode::Command
        } else {
            VimMode::Normal
        }
    }

    fn status_context(&self) -> String {
        match self.sub_tab {
            UtilsSubTab::Json => "json".to_string(),
            UtilsSubTab::Base64 => {
                if self.b64_url_safe {
                    "base64 (url-safe)".to_string()
                } else {
                    "base64 (std)".to_string()
                }
            }
            UtilsSubTab::Diff => {
                let added = self
                    .diff_lines
                    .iter()
                    .filter(|d| d.kind == tools::DiffKind::Added)
                    .count();
                let removed = self
                    .diff_lines
                    .iter()
                    .filter(|d| d.kind == tools::DiffKind::Removed)
                    .count();
                format!("diff +{added} -{removed}")
            }
            UtilsSubTab::Jwt => "jwt".to_string(),
            UtilsSubTab::KillPort => {
                if self.port_filter.trim().is_empty() {
                    format!("ports ({})", self.port_processes.len())
                } else {
                    format!(
                        "port:{} ({})",
                        self.port_filter.trim(),
                        self.port_processes.len()
                    )
                }
            }
        }
    }

    fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if let Some(rest) = cmd.strip_prefix("killport") {
            let arg = rest.trim();
            self.sub_tab = UtilsSubTab::KillPort;
            if arg.is_empty() {
                self.refresh_ports(tx);
                return true;
            }
            match arg.parse::<u16>() {
                Ok(port) if port > 0 => {
                    self.port_filter = port.to_string();
                    let tx = tx.clone();
                    tokio::spawn(async move {
                        let res = kill_port(port, false).await;
                        let _ = tx.send(Action::Utils(UtilsAction::KillFinished(res)));
                    });
                }
                _ => {
                    let _ = tx.send(Action::Notify {
                        message: format!("Invalid port: {arg}"),
                        is_error: true,
                    });
                }
            }
            return true;
        }

        match cmd {
            "fmt" | "json" => {
                self.sub_tab = UtilsSubTab::Json;
                self.run_json_format(false);
                true
            }
            "min" => {
                self.sub_tab = UtilsSubTab::Json;
                self.run_json_format(true);
                true
            }
            "enc" => {
                self.sub_tab = UtilsSubTab::Base64;
                self.run_b64(true);
                true
            }
            "dec" => {
                self.sub_tab = UtilsSubTab::Base64;
                self.run_b64(false);
                true
            }
            "diff" => {
                self.sub_tab = UtilsSubTab::Diff;
                self.recompute_diff();
                true
            }
            "jwt" => {
                self.sub_tab = UtilsSubTab::Jwt;
                self.run_jwt_decode();
                true
            }
            "port" | "ports" => {
                self.sub_tab = UtilsSubTab::KillPort;
                self.refresh_ports(tx);
                true
            }
            _ => false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, tx: &mpsc::UnboundedSender<Action>) {
        if let Some(confirm) = self.port_confirm.clone() {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.port_confirm = None;
                    let tx = tx.clone();
                    tokio::spawn(async move {
                        let res = match confirm {
                            PortConfirm::Pid { pid, force, .. } => kill_pid(&pid, force).await,
                            PortConfirm::Port { port, force } => kill_port(port, force).await,
                        };
                        let _ = tx.send(Action::Utils(UtilsAction::KillFinished(res)));
                    });
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.port_confirm = None;
                }
                _ => {}
            }
            return;
        }

        if self.port_filter_mode {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.port_filter_mode = false;
                    self.refresh_ports(tx);
                }
                KeyCode::Backspace => {
                    self.port_filter.pop();
                }
                KeyCode::Char(c) if c.is_ascii_digit() => {
                    self.port_filter.push(c);
                }
                _ => {}
            }
            return;
        }
        if is_open_editor_key(&key) {
            self.open_current_in_editor(tx);
            return;
        }
        if self.insert_mode {
            if key.code == KeyCode::Esc {
                self.insert_mode = false;
                match self.sub_tab {
                    UtilsSubTab::Json => self.run_json_format(false),
                    UtilsSubTab::Base64 => {}
                    UtilsSubTab::Diff => self.recompute_diff(),
                    UtilsSubTab::Jwt => self.run_jwt_decode(),
                    UtilsSubTab::KillPort => {}
                }
                return;
            }
            match (self.sub_tab, self.focus) {
                (UtilsSubTab::Json, UtilsFocus::InputA) => {
                    self.json_input.input(key);
                }
                (UtilsSubTab::Base64, UtilsFocus::InputA) => {
                    self.b64_input.input(key);
                }
                (UtilsSubTab::Diff, UtilsFocus::InputA) => {
                    self.diff_left.input(key);
                }
                (UtilsSubTab::Diff, UtilsFocus::InputBOrOutput) => {
                    self.diff_right.input(key);
                }
                (UtilsSubTab::Jwt, UtilsFocus::InputA) => {
                    self.jwt_input.input(key);
                }
                _ => {}
            }
            return;
        }

        // Ctrl+w pane navigation
        if self.pending_ctrl_w {
            self.pending_ctrl_w = false;
            match key.code {
                KeyCode::Char('h') => self.focus = UtilsFocus::InputA,
                KeyCode::Char('l') => self.focus = UtilsFocus::InputBOrOutput,
                KeyCode::Char('j') if self.sub_tab == UtilsSubTab::Diff => {
                    self.focus = UtilsFocus::DiffOutput;
                }
                KeyCode::Char('k') if self.sub_tab == UtilsSubTab::Diff => {
                    self.focus = UtilsFocus::InputA;
                }
                KeyCode::Char('w') => {
                    self.focus = match (self.sub_tab, self.focus) {
                        (UtilsSubTab::Diff, UtilsFocus::InputA) => UtilsFocus::InputBOrOutput,
                        (UtilsSubTab::Diff, UtilsFocus::InputBOrOutput) => UtilsFocus::DiffOutput,
                        (UtilsSubTab::Diff, UtilsFocus::DiffOutput) => UtilsFocus::InputA,
                        (_, UtilsFocus::InputA) => UtilsFocus::InputBOrOutput,
                        _ => UtilsFocus::InputA,
                    };
                }
                _ => {}
            }
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('w') {
            self.pending_ctrl_w = true;
            self.pending_g = false;
            self.space_pending = false;
            return;
        }

        // Ctrl+h/j/k/l direct window navigation
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('h') => {
                    self.focus = UtilsFocus::InputA;
                    return;
                }
                KeyCode::Char('l') => {
                    self.focus = UtilsFocus::InputBOrOutput;
                    return;
                }
                KeyCode::Char('j') if self.sub_tab == UtilsSubTab::Diff => {
                    self.focus = UtilsFocus::DiffOutput;
                    return;
                }
                KeyCode::Char('k') if self.sub_tab == UtilsSubTab::Diff => {
                    self.focus = UtilsFocus::InputA;
                    return;
                }
                _ => {}
            }
        }

        // Ctrl+d / Ctrl+u half-page scroll
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') => {
                    let s = self.active_scroll_mut();
                    *s = s.saturating_add(12);
                    return;
                }
                KeyCode::Char('u') => {
                    let s = self.active_scroll_mut();
                    *s = s.saturating_sub(12);
                    return;
                }
                _ => {}
            }
        }

        // `Space` leader: tool operations.
        if self.space_pending {
            self.space_pending = false;
            self.handle_leader_key(key, tx);
            return;
        }

        // gg motion
        if self.pending_g {
            self.pending_g = false;
            if key.code == KeyCode::Char('g') {
                *self.active_scroll_mut() = 0;
                return;
            }
        }

        match key.code {
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => {
                let s = self.active_scroll_mut();
                *s = s.saturating_add(500);
            }
            KeyCode::Char(' ') => self.space_pending = true,
            KeyCode::Char('=') if self.sub_tab == UtilsSubTab::Json => {
                self.run_json_format(false);
            }
            KeyCode::Tab => {
                self.focus = match (self.sub_tab, self.focus) {
                    (UtilsSubTab::Diff, UtilsFocus::InputA) => UtilsFocus::InputBOrOutput,
                    (UtilsSubTab::Diff, UtilsFocus::InputBOrOutput) => UtilsFocus::DiffOutput,
                    (UtilsSubTab::Diff, UtilsFocus::DiffOutput) => UtilsFocus::InputA,
                    (_, UtilsFocus::InputA) => UtilsFocus::InputBOrOutput,
                    _ => UtilsFocus::InputA,
                };
            }
            KeyCode::Char('[') => self.cycle_tool(false, tx),
            KeyCode::Char(']') => self.cycle_tool(true, tx),
            KeyCode::Char('/') if self.sub_tab == UtilsSubTab::KillPort => {
                self.port_filter_mode = true;
            }
            KeyCode::Esc
                if self.sub_tab == UtilsSubTab::KillPort && !self.port_filter.is_empty() =>
            {
                self.port_filter.clear();
                self.refresh_ports(tx);
            }
            KeyCode::Char('i') | KeyCode::Enter => {
                if self.sub_tab == UtilsSubTab::KillPort {
                    self.port_filter_mode = true;
                    return;
                }
                let can_edit = matches!(
                    (self.sub_tab, self.focus),
                    (UtilsSubTab::Json, UtilsFocus::InputA)
                        | (UtilsSubTab::Base64, UtilsFocus::InputA)
                        | (UtilsSubTab::Jwt, UtilsFocus::InputA)
                        | (
                            UtilsSubTab::Diff,
                            UtilsFocus::InputA | UtilsFocus::InputBOrOutput
                        )
                );
                if can_edit {
                    self.insert_mode = true;
                }
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if self.sub_tab == UtilsSubTab::KillPort {
                    if !self.port_processes.is_empty() {
                        let cur = self.port_table_state.selected().unwrap_or(0);
                        let next = (cur + 1).min(self.port_processes.len() - 1);
                        self.port_table_state.select(Some(next));
                    }
                } else {
                    let s = self.active_scroll_mut();
                    *s = s.saturating_add(3);
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.sub_tab == UtilsSubTab::KillPort {
                    if !self.port_processes.is_empty() {
                        let cur = self.port_table_state.selected().unwrap_or(0);
                        self.port_table_state.select(Some(cur.saturating_sub(1)));
                    }
                } else {
                    let s = self.active_scroll_mut();
                    *s = s.saturating_sub(3);
                }
            }
            KeyCode::Char('x') | KeyCode::Delete if self.sub_tab == UtilsSubTab::KillPort => {
                self.confirm_kill_pid(false);
            }
            KeyCode::Char('y') => {
                if let Some(err) = self.active_error_text() {
                    copy_error_to_clipboard(err, tx);
                } else {
                    let out = self.active_output_text();
                    match copy_to_clipboard(&out) {
                        Ok(()) => {
                            let _ = tx.send(Action::Notify {
                                message: "Copied output to clipboard".to_string(),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.send(Action::Notify {
                                message: err,
                                is_error: true,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        if matches!(action, Action::Tick) {
            self.poll_external_edit(tx);
            return;
        }
        let Action::Utils(u_action) = action else {
            return;
        };

        match u_action {
            UtilsAction::PortsLoaded(Ok(list)) => {
                self.port_processes = list.clone();
                if self.port_processes.is_empty() {
                    self.port_table_state.select(None);
                } else {
                    let cur = self.port_table_state.selected().unwrap_or(0);
                    self.port_table_state
                        .select(Some(cur.min(self.port_processes.len() - 1)));
                }
            }
            UtilsAction::PortsLoaded(Err(err)) => {
                let _ = tx.send(Action::Notify {
                    message: err.clone(),
                    is_error: true,
                });
            }
            UtilsAction::KillFinished(Ok(msg)) => {
                let _ = tx.send(Action::Notify {
                    message: msg.clone(),
                    is_error: false,
                });
                self.refresh_ports(tx);
            }
            UtilsAction::KillFinished(Err(err)) => {
                let _ = tx.send(Action::Notify {
                    message: err.clone(),
                    is_error: true,
                });
            }
        }
    }

    fn render(&mut self, frame: &mut Frame, area: Rect) {
        ui::render_utils(self, frame, area);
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
        let _ = b;
        self.handle_click_event(kind, a, double, tx);
    }

    fn focus_context(&self) -> Option<String> {
        let tool = match self.sub_tab {
            UtilsSubTab::Json => "json",
            UtilsSubTab::Base64 => "base64",
            UtilsSubTab::Diff => "diff",
            UtilsSubTab::Jwt => "jwt",
            UtilsSubTab::KillPort => "killport",
        };
        let mut parts = vec![tool.to_string()];
        if self.insert_mode {
            parts.push("Insert".to_string());
        } else if self.port_filter_mode {
            parts.push("Search".to_string());
        } else {
            parts.push(
                match self.focus {
                    UtilsFocus::InputA => "InputA",
                    UtilsFocus::InputBOrOutput => "InputB/Output",
                    UtilsFocus::DiffOutput => "DiffOutput",
                }
                .to_string(),
            );
        }
        Some(parts.join(" · "))
    }

    fn keybindings(&self) -> &'static [(&'static str, &'static str)] {
        match self.sub_tab {
            UtilsSubTab::Json => &[
                ("[/]", "Tool"),
                ("i", "Edit"),
                ("C-e", "External editor"),
                ("=", "Format"),
                ("Space m", "Minify"),
                ("Space c", "Clear"),
                ("y", "Copy"),
                ("C-hjkl", "Pane"),
            ],
            UtilsSubTab::Base64 => &[
                ("[/]", "Tool"),
                ("i", "Edit"),
                ("C-e", "External editor"),
                ("Space e/d", "Encode/Decode"),
                ("Space u", "URL-safe"),
                ("Space c", "Clear"),
                ("y", "Copy"),
            ],
            UtilsSubTab::Diff => &[
                ("[/]", "Tool"),
                ("i", "Edit"),
                ("C-e", "External editor"),
                ("Space r", "Re-diff"),
                ("Space c", "Clear"),
                ("C-hjkl", "Pane"),
                ("j/k/gg/G", "Scroll"),
                ("y", "Copy Diff"),
            ],
            UtilsSubTab::Jwt => &[
                ("[/]", "Tool"),
                ("i", "Edit"),
                ("C-e", "External editor"),
                ("Space r", "Decode"),
                ("Space c", "Clear"),
                ("C-hjkl", "Pane"),
                ("j/k/gg/G", "Scroll"),
                ("y", "Copy JSON"),
            ],
            UtilsSubTab::KillPort => &[
                ("[/]", "Tool"),
                ("/", "Port filter"),
                ("Space r", "Refresh"),
                ("x", "Kill"),
                ("Space X", "Force kill"),
                ("Space K", "Kill port"),
                ("j/k", "Move"),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::utils::tools::{MSG_ERROR_COPIED, MSG_ERROR_COPY_FAILED_PREFIX};

    #[test]
    fn y_copies_active_tool_error_and_keeps_it_visible() {
        let mut module = UtilsModule::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        module.sub_tab = UtilsSubTab::Json;
        module.json_error = Some("JSON parse error: boom".to_string());
        module.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE), &tx);
        assert_eq!(module.json_error.as_deref(), Some("JSON parse error: boom"));
        match rx.try_recv() {
            Ok(Action::Notify { message, .. }) => assert!(
                message == MSG_ERROR_COPIED || message.starts_with(MSG_ERROR_COPY_FAILED_PREFIX),
                "unexpected notification: {message}"
            ),
            other => panic!("expected copy notification, got {other:?}"),
        }
    }

    #[test]
    fn ctrl_e_edits_json_in_external_editor_and_applies_on_tick() {
        let mut module = UtilsModule::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        module.sub_tab = UtilsSubTab::Json;
        module.focus = UtilsFocus::InputA;
        module.json_input = UtilsModule::make_textarea("{\"a\":1}");

        let open_key = KeyEvent::new(KeyCode::Char(KEY_OPEN_EDITOR), KeyModifiers::CONTROL);
        module.handle_key(open_key, &tx);
        match rx.try_recv() {
            Ok(Action::OpenCode { file, .. }) => assert!(file.ends_with(EDIT_FILE_JSON)),
            other => panic!("expected OpenCode, got {other:?}"),
        }
        let path = module
            .external_edit
            .as_ref()
            .unwrap()
            .edit
            .path()
            .to_path_buf();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"a\":1}\n");

        std::fs::write(&path, "{\"b\":2}\n").unwrap();
        module.update(&Action::Tick, &tx);
        assert_eq!(module.json_input.lines().join("\n"), "{\"b\":2}");
        assert!(module.json_output.contains("\"b\""));
        match rx.try_recv() {
            Ok(Action::Notify { message, is_error }) => {
                assert!(!is_error);
                assert!(message.contains(EDIT_LABEL_JSON));
            }
            other => panic!("expected notify, got {other:?}"),
        }
    }

    #[test]
    fn ctrl_e_on_read_only_pane_reports_without_opening_editor() {
        let mut module = UtilsModule::new();
        let (tx, mut rx) = mpsc::unbounded_channel();
        module.sub_tab = UtilsSubTab::Diff;
        module.focus = UtilsFocus::DiffOutput;

        let open_key = KeyEvent::new(KeyCode::Char(KEY_OPEN_EDITOR), KeyModifiers::CONTROL);
        module.handle_key(open_key, &tx);
        assert!(module.external_edit.is_none());
        match rx.try_recv() {
            Ok(Action::Notify { message, is_error }) => {
                assert!(is_error);
                assert_eq!(message, MSG_EDITOR_NO_TARGET);
            }
            other => panic!("expected notify, got {other:?}"),
        }
    }
}
