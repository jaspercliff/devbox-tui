use super::state::*;
use super::tools;
use crate::{
    action::{Action, UtilsAction},
    modules::utils::tools::{
        base64_decode, base64_encode, compute_line_diff, decode_jwt, format_json,
        list_listening_ports, minify_json,
    },
};
use ratatui::widgets::TableState;
use tokio::sync::mpsc;
use tui_textarea::TextArea;

impl UtilsModule {
    pub fn new() -> Self {
        let json_sample =
            r#"{"name":"xdeck","features":["docker","http","git","utils"],"nvim":true}"#;
        let json_output = format_json(json_sample).unwrap_or_default();

        let b64_sample = "Hello Neovim + Ratatui!";
        let b64_output = base64_encode(b64_sample, false);

        let diff_a = "server {\n  listen 80;\n  server_name example.com;\n}";
        let diff_b = "server {\n  listen 443 ssl;\n  server_name api.example.com;\n  http2 on;\n}";
        let diff_lines = compute_line_diff(diff_a, diff_b);

        let jwt_sample = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6ImRldmJveC10dWkiLCJpYXQiOjE3MDAwMDAwMDAsImV4cCI6NDEwMjQ0NDgwMH0.signature_here";
        let (jwt_decoded, jwt_error) = match decode_jwt(jwt_sample) {
            Ok(d) => (Some(d), None),
            Err(e) => (None, Some(e)),
        };

        Self {
            sub_tab: UtilsSubTab::Json,
            focus: UtilsFocus::InputA,
            insert_mode: false,
            json_input: Self::make_textarea(json_sample),
            json_output,
            json_error: None,
            json_scroll: 0,
            b64_input: Self::make_textarea(b64_sample),
            b64_output,
            b64_error: None,
            b64_url_safe: false,
            b64_scroll: 0,
            diff_left: Self::make_textarea(diff_a),
            diff_right: Self::make_textarea(diff_b),
            diff_lines,
            diff_scroll: 0,
            jwt_input: Self::make_textarea(jwt_sample),
            jwt_decoded,
            jwt_error,
            jwt_scroll: 0,
            port_filter: String::new(),
            port_filter_mode: false,
            port_processes: Vec::new(),
            port_table_state: TableState::default(),
            port_confirm: None,
            external_edit: None,
            pending_g: false,
            pending_ctrl_w: false,
            space_pending: false,
        }
    }

    pub(super) fn make_textarea(text: &str) -> TextArea<'static> {
        let lines: Vec<String> = if text.is_empty() {
            vec![String::new()]
        } else {
            text.lines().map(String::from).collect()
        };
        TextArea::new(lines)
    }

    pub(super) fn run_json_format(&mut self, minify: bool) {
        let raw = self.json_input.lines().join("\n");
        let res = if minify {
            minify_json(&raw)
        } else {
            format_json(&raw)
        };
        match res {
            Ok(out) => {
                self.json_output = out;
                self.json_error = None;
                self.json_scroll = 0;
            }
            Err(err) => {
                self.json_error = Some(err);
            }
        }
    }

    pub(super) fn run_b64(&mut self, encode: bool) {
        let raw = self.b64_input.lines().join("\n");
        if encode {
            self.b64_output = base64_encode(&raw, self.b64_url_safe);
            self.b64_error = None;
            self.b64_scroll = 0;
        } else {
            match base64_decode(&raw, self.b64_url_safe) {
                Ok(out) => {
                    self.b64_output = out;
                    self.b64_error = None;
                    self.b64_scroll = 0;
                }
                Err(err) => {
                    self.b64_error = Some(err);
                }
            }
        }
    }

    pub(super) fn recompute_diff(&mut self) {
        let a = self.diff_left.lines().join("\n");
        let b = self.diff_right.lines().join("\n");
        self.diff_lines = compute_line_diff(&a, &b);
    }

    pub(super) fn run_jwt_decode(&mut self) {
        let raw = self.jwt_input.lines().join("");
        match decode_jwt(&raw) {
            Ok(d) => {
                self.jwt_decoded = Some(d);
                self.jwt_error = None;
                self.jwt_scroll = 0;
            }
            Err(e) => {
                self.jwt_decoded = None;
                self.jwt_error = Some(e);
            }
        }
    }

    pub(super) fn active_output_text(&self) -> String {
        match self.sub_tab {
            UtilsSubTab::Json => self.json_output.clone(),
            UtilsSubTab::Base64 => self.b64_output.clone(),
            UtilsSubTab::Diff => self
                .diff_lines
                .iter()
                .map(|l| {
                    let prefix = match l.kind {
                        tools::DiffKind::Same => " ",
                        tools::DiffKind::Added => "+",
                        tools::DiffKind::Removed => "-",
                    };
                    format!("{prefix} {}", l.text)
                })
                .collect::<Vec<_>>()
                .join("\n"),
            UtilsSubTab::Jwt => self
                .jwt_decoded
                .as_ref()
                .map(|d| {
                    format!(
                        "// Header\n{}\n\n// Payload\n{}",
                        d.header_pretty, d.payload_pretty
                    )
                })
                .unwrap_or_default(),
            UtilsSubTab::KillPort => self
                .port_table_state
                .selected()
                .and_then(|i| self.port_processes.get(i))
                .map(|p| p.pid.clone())
                .unwrap_or_default(),
        }
    }

    /// Error message currently displayed by the active tool pane, if any.
    pub(super) fn active_error_text(&self) -> Option<&str> {
        match self.sub_tab {
            UtilsSubTab::Json => self.json_error.as_deref(),
            UtilsSubTab::Base64 => self.b64_error.as_deref(),
            UtilsSubTab::Jwt => self.jwt_error.as_deref(),
            UtilsSubTab::Diff | UtilsSubTab::KillPort => None,
        }
    }

    pub(super) fn parsed_port_filter(&self) -> Result<Option<u16>, String> {
        let t = self.port_filter.trim();
        if t.is_empty() {
            return Ok(None);
        }
        let port: u16 = t
            .parse()
            .map_err(|_| format!("Invalid port '{t}' (must be 1..65535)"))?;
        if port == 0 {
            return Err("Invalid port 0 (must be 1..65535)".to_string());
        }
        Ok(Some(port))
    }

    pub(super) fn refresh_ports(&self, tx: &mpsc::UnboundedSender<Action>) {
        match self.parsed_port_filter() {
            Ok(port) => {
                let tx = tx.clone();
                tokio::spawn(async move {
                    let res = list_listening_ports(port).await;
                    let _ = tx.send(Action::Utils(UtilsAction::PortsLoaded(res)));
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

    pub(super) fn active_scroll_mut(&mut self) -> &mut u16 {
        match self.sub_tab {
            UtilsSubTab::Json => &mut self.json_scroll,
            UtilsSubTab::Base64 => &mut self.b64_scroll,
            UtilsSubTab::Diff => &mut self.diff_scroll,
            UtilsSubTab::Jwt => &mut self.jwt_scroll,
            UtilsSubTab::KillPort => &mut self.jwt_scroll,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_error_text_follows_selected_tool() {
        let mut module = UtilsModule::new();
        module.json_error = Some("json boom".to_string());
        module.b64_error = Some("b64 boom".to_string());
        module.jwt_error = Some("jwt boom".to_string());
        module.sub_tab = UtilsSubTab::Json;
        assert_eq!(module.active_error_text(), Some("json boom"));
        module.sub_tab = UtilsSubTab::Base64;
        assert_eq!(module.active_error_text(), Some("b64 boom"));
        module.sub_tab = UtilsSubTab::Jwt;
        assert_eq!(module.active_error_text(), Some("jwt boom"));
        module.sub_tab = UtilsSubTab::Diff;
        assert_eq!(module.active_error_text(), None);
        module.sub_tab = UtilsSubTab::KillPort;
        assert_eq!(module.active_error_text(), None);
    }
}
