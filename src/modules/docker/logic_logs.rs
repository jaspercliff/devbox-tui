use super::*;

const LOG_FILE_PREFIX: &str = "xdeck-logs";
const LOG_FILE_EXTENSION: &str = "log";
const LOG_FILE_TIMESTAMP_FORMAT: &str = "%Y%m%d-%H%M%S";
const LOG_FILE_FALLBACK_NAME: &str = "logs";
const LOG_FILE_MAX_NAME_LEN: usize = 60;
const LOG_FILE_UNSAFE_CHARS: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
const LOG_FILE_REPLACEMENT: char = '_';
const LOG_LINE_SEPARATOR: &str = "\n";
const MSG_NO_LOGS_TO_SAVE: &str = "No logs to save";
const MSG_SAVED_LOGS_TO: &str = "Saved logs to";
const MSG_SAVE_LOGS_FAILED: &str = "Failed to save logs:";
const MSG_AI_NO_LOGS: &str = "没有可总结的日志，请先打开日志";
const MSG_AI_SUMMARY_TITLE: &str = " AI 日志总结 ";

/// Sanitize a container / compose project name for use in a log filename.
pub(super) fn sanitize_log_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .take(LOG_FILE_MAX_NAME_LEN)
        .map(|c| {
            if LOG_FILE_UNSAFE_CHARS.contains(&c) || c.is_control() {
                LOG_FILE_REPLACEMENT
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        LOG_FILE_FALLBACK_NAME.to_string()
    } else {
        trimmed.to_string()
    }
}

impl DockerModule {
    /// Stream an AI summary of the currently buffered container / Compose logs.
    pub(super) fn request_ai_log_summary(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let logs: &VecDeque<String> = if self.sub_tab == DockerSubTab::Compose {
            &self.compose_logs
        } else {
            &self.logs
        };
        if logs.is_empty() {
            let _ = tx.send(Action::Notify {
                message: MSG_AI_NO_LOGS.to_string(),
                is_error: true,
            });
            return;
        }
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        let text = logs
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(LOG_LINE_SEPARATOR);
        let source = self.log_source_name();
        self.ai_seq = self.ai_seq.wrapping_add(1);
        let seq = self.ai_seq;
        self.ai_viewer = Some(crate::modules::ai::AiViewer::new(MSG_AI_SUMMARY_TITLE, seq));
        let tx = tx.clone();
        tokio::spawn(async move {
            use crate::modules::ai::{self, prompts as ai_prompts};
            let prompt = ai_prompts::logs_prompt(&source, &text);
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let chunk_tx = tx.clone();
            let result = ai::generate_stream(&cwd, &prompt, move |chunk| {
                let _ = chunk_tx.send(Action::Docker(DockerAction::AiChunk {
                    seq,
                    chunk: chunk.to_string(),
                }));
            })
            .await;
            let _ = tx.send(Action::Docker(DockerAction::AiFinished { seq, result }));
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

    /// Name of the container or Compose project whose logs are currently shown.
    fn log_source_name(&self) -> String {
        if self.sub_tab == DockerSubTab::Compose {
            self.active_compose_project
                .clone()
                .or_else(|| self.selected_compose_project().map(|p| p.name))
                .unwrap_or_else(|| LOG_FILE_FALLBACK_NAME.to_string())
        } else {
            self.active_log_container
                .as_deref()
                .and_then(|id| {
                    self.containers
                        .iter()
                        .find(|c| c.id == id)
                        .map(|c| c.name.clone())
                })
                .or_else(|| self.selected_container().map(|c| c.name.clone()))
                .unwrap_or_else(|| LOG_FILE_FALLBACK_NAME.to_string())
        }
    }

    pub(super) fn suggested_log_filename(&self) -> String {
        let stamp = chrono::Local::now().format(LOG_FILE_TIMESTAMP_FORMAT);
        format!(
            "{LOG_FILE_PREFIX}-{}-{stamp}.{LOG_FILE_EXTENSION}",
            sanitize_log_name(&self.log_source_name())
        )
    }

    /// Open the save-logs prompt pre-filled with a timestamped filename.
    pub(super) fn open_save_logs(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let empty = if self.sub_tab == DockerSubTab::Compose {
            self.compose_logs.is_empty()
        } else {
            self.logs.is_empty()
        };
        if empty {
            let _ = tx.send(Action::Notify {
                message: MSG_NO_LOGS_TO_SAVE.to_string(),
                is_error: true,
            });
            return;
        }
        self.modal = DockerModal::SaveLogs {
            buffer: self.suggested_log_filename(),
        };
    }

    /// Write the currently buffered container or Compose project logs to disk.
    pub(super) fn save_logs_to_file(&self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let path = raw.trim();
        if path.is_empty() {
            return;
        }
        let lines: &VecDeque<String> = if self.sub_tab == DockerSubTab::Compose {
            &self.compose_logs
        } else {
            &self.logs
        };
        if lines.is_empty() {
            let _ = tx.send(Action::Notify {
                message: MSG_NO_LOGS_TO_SAVE.to_string(),
                is_error: true,
            });
            return;
        }
        let mut content = lines
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(LOG_LINE_SEPARATOR);
        content.push_str(LOG_LINE_SEPARATOR);

        let expanded = crate::modules::http::workspace::expand_work_dir(path);
        match crate::storage::write_atomic(&expanded, content.as_bytes()) {
            Ok(()) => {
                let _ = tx.send(Action::Notify {
                    message: format!(
                        "{MSG_SAVED_LOGS_TO} {} ({} lines)",
                        expanded.display(),
                        lines.len()
                    ),
                    is_error: false,
                });
            }
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: format!("{MSG_SAVE_LOGS_FAILED} {err}"),
                    is_error: true,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_log_name() {
        assert_eq!(sanitize_log_name("web/api:1"), "web_api_1");
        assert_eq!(sanitize_log_name("  "), LOG_FILE_FALLBACK_NAME);
        assert_eq!(sanitize_log_name(".."), LOG_FILE_FALLBACK_NAME);
        assert_eq!(
            sanitize_log_name(&"a".repeat(LOG_FILE_MAX_NAME_LEN + 10)).len(),
            LOG_FILE_MAX_NAME_LEN
        );
    }

    #[tokio::test]
    async fn test_save_logs_to_file_writes_container_and_compose_logs() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut module = DockerModule::new(&tx);

        module.logs.push_back("line one".to_string());
        module.logs.push_back("line two".to_string());
        let dir = std::env::temp_dir().join(format!("xdeck-log-test-{}", std::process::id()));
        let path = dir.join("container.log");
        module.save_logs_to_file(path.to_str().unwrap(), &tx);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "line one\nline two\n"
        );
        let notify = rx.try_recv().unwrap();
        assert!(matches!(
            notify,
            Action::Notify {
                is_error: false,
                ..
            }
        ));

        module.sub_tab = DockerSubTab::Compose;
        module.active_compose_project = Some("blog".to_string());
        module.compose_logs.push_back("web | ready".to_string());
        let compose_path = dir.join("compose.log");
        let suggested = module.suggested_log_filename();
        assert!(suggested.starts_with("xdeck-logs-blog-"));
        assert!(suggested.ends_with(".log"));
        module.save_logs_to_file(compose_path.to_str().unwrap(), &tx);
        assert_eq!(
            std::fs::read_to_string(&compose_path).unwrap(),
            "web | ready\n"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
