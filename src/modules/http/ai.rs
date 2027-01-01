//! HTTP helpers: `curl` copy/import and streaming AI response analysis.

use super::*;
use crate::modules::ai::{self, AiViewer, prompts as ai_prompts};
use crate::modules::http::curl::{parse_curl, to_curl};
use crate::modules::utils::tools::copy_to_clipboard;

const MSG_CURL_COPIED: &str = "已复制 cURL 命令";
const MSG_CURL_IMPORTED: &str = "已从 cURL 导入请求";
const MSG_AI_NO_RESPONSE: &str = "没有可分析的响应，请先发送请求";
const MSG_AI_TITLE: &str = " AI 响应分析 ";
const CURL_IMPORT_FLAG: &str = "--import";
const CURL_IMPORT_FLAG_SHORT: &str = "-i";

impl HttpModule {
    fn resolved_current_spec(&mut self) -> HttpRequestSpec {
        self.sync_body_from_editor();
        let mut prepared = self.current.clone();
        prepared.auth = self.workspace.effective_auth(&prepared);
        resolve_spec(&prepared, self.active_env_ref())
    }

    /// Copy the current request (with active env substituted) as a `curl` command.
    pub(super) fn copy_curl_command(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let spec = self.resolved_current_spec();
        let command = to_curl(&spec);
        let notify = match copy_to_clipboard(&command) {
            Ok(()) => Action::Notify {
                message: MSG_CURL_COPIED.to_string(),
                is_error: false,
            },
            Err(err) => Action::Notify {
                message: err,
                is_error: true,
            },
        };
        let _ = tx.send(notify);
    }

    /// Parse a `curl` command into the current request buffer.
    pub(super) fn import_curl_command(
        &mut self,
        command: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match parse_curl(command) {
            Ok(mut spec) => {
                spec.folder = self.selected_folder();
                self.load_request(spec);
                self.focus = HttpFocus::UrlBar;
                self.input_mode = InputMode::Normal;
                let _ = tx.send(Action::Notify {
                    message: MSG_CURL_IMPORTED.to_string(),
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

    fn response_analysis_context(&self) -> Result<String, String> {
        if let Some(err) = &self.response_error {
            return Ok(format!(
                "请求：{} {}\n请求失败：{err}",
                self.current.method.as_str(),
                self.current.url
            ));
        }
        let Some(resp) = &self.response else {
            return Err(MSG_AI_NO_RESPONSE.to_string());
        };
        let body = resp.pretty_json.as_deref().unwrap_or(&resp.body);
        let headers = resp
            .headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(format!(
            "请求：{} {}\n状态：{} {}\n耗时：{} ms\n响应头：\n{headers}\n\n响应体：\n{body}",
            self.current.method.as_str(),
            self.current.url,
            resp.status,
            resp.status_text,
            resp.duration_ms
        ))
    }

    /// Ask the AI to analyze the latest response (or request error) with
    /// streamed output in the shared viewer.
    pub(super) fn request_ai_analysis(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let context = match self.response_analysis_context() {
            Ok(context) => context,
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
                return;
            }
        };
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        self.ai_seq = self.ai_seq.wrapping_add(1);
        let seq = self.ai_seq;
        self.ai_viewer = Some(AiViewer::new(MSG_AI_TITLE, seq));
        let cwd = self.workspace.root.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let prompt = ai_prompts::http_response_prompt(&context);
            let chunk_tx = tx.clone();
            let result = ai::generate_stream(&cwd, &prompt, move |chunk| {
                let _ = chunk_tx.send(Action::Http(HttpAction::AiChunk {
                    seq,
                    chunk: chunk.to_string(),
                }));
            })
            .await;
            let _ = tx.send(Action::Http(HttpAction::AiFinished { seq, result }));
        });
    }

    pub(super) fn handle_ai_viewer_key(
        &mut self,
        key: KeyEvent,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        let Some(mut viewer) = self.ai_viewer.take() else {
            return false;
        };
        if !viewer.handle_key(key, tx) {
            self.ai_viewer = Some(viewer);
        }
        true
    }
}

pub(crate) fn is_curl_import_flag(arg: &str) -> bool {
    matches!(arg, CURL_IMPORT_FLAG | CURL_IMPORT_FLAG_SHORT)
}
