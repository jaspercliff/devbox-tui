use super::*;
use crate::modules::http::workspace::HttpWorkspace;
use crate::modules::utils::tools::extract_json_path;
use crate::ocgen::SyncOutcome;

const DEFAULT_ENV_NAME: &str = "dev";
const USAGE_EXTRACT: &str = "Usage: :extract <json.path> [env_var]";
const MSG_NO_RESPONSE: &str = "No response yet to extract from";

// --- `:api sync` command ---
const CMD_API: &str = "api";
const CMD_SYNC: &str = "sync";
const CMD_HELP: &str = "help";
const FLAG_HELP_SHORT: &str = "-h";
const FLAG_HELP: &str = "--help";
const FLAG_REPO_SHORT: &str = "-r";
const FLAG_REPO: &str = "--repo";
const MSG_API_USAGE: &str = "Usage: :api sync [-u url] [-f file] [-o dir] [-r repo] [-b url] [-m module] [--env name] [--name name] [--dry-run]";
const MSG_UNKNOWN_API_SUBCOMMAND: &str = "Unknown api command: ";
const MSG_API_SYNC_STARTED: &str = "Syncing OpenAPI → HTTP requests…";
const MSG_API_SYNC_RUNNING: &str = "API sync is already running";
const MSG_API_SYNC_DONE: &str =
    "Synced {operations} operations -> {requests} requests ({linked} linked) → {out}";
const MSG_API_SYNC_DRY_RUN: &str =
    "[dry-run] {operations} operations, {requests} requests ({linked} linked) → {out}";
const MSG_API_SYNC_RELOAD_FAILED: &str = "Synced requests but failed to reload workspace: ";

impl HttpModule {
    pub(super) fn handle_command(&mut self, cmd: &str, tx: &mpsc::UnboundedSender<Action>) -> bool {
        if let Some(rest) = cmd.strip_prefix("env") {
            let arg = rest.trim();
            if arg.is_empty() {
                self.input_mode = InputMode::EnvModal {
                    var_idx: 0,
                    editing_kv: None,
                };
            } else if arg == "none" {
                self.set_active_env(None);
            } else if let Some(idx) = self
                .environments
                .iter()
                .position(|e| e.name.eq_ignore_ascii_case(arg))
            {
                self.set_active_env(Some(idx));
            } else {
                let _ = tx.send(Action::Notify {
                    message: format!("Unknown environment '{arg}'"),
                    is_error: true,
                });
            }
            return true;
        }
        if let Some(rest) = cmd.strip_prefix("extract ") {
            let mut parts = rest.split_whitespace();
            let Some(json_path) = parts.next() else {
                let _ = tx.send(Action::Notify {
                    message: USAGE_EXTRACT.to_string(),
                    is_error: true,
                });
                return true;
            };
            let var_name = parts
                .next()
                .unwrap_or_else(|| json_path.rsplit('.').next().unwrap_or(json_path));
            let Some(resp) = &self.response else {
                let _ = tx.send(Action::Notify {
                    message: MSG_NO_RESPONSE.to_string(),
                    is_error: true,
                });
                return true;
            };
            match extract_json_path(&resp.body, json_path) {
                Ok(val) => {
                    let env_idx = self.active_env.unwrap_or(0);
                    if self.environments.is_empty() {
                        self.environments.push(HttpEnvironment {
                            name: DEFAULT_ENV_NAME.to_string(),
                            vars: Vec::new(),
                        });
                    }
                    self.active_env = Some(env_idx);
                    let env = &mut self.environments[env_idx];
                    if let Some(existing) = env.vars.iter_mut().find(|v| v.key == var_name) {
                        existing.value = val.clone();
                        existing.disabled = false;
                    } else {
                        env.vars.push(KeyValuePair::new(var_name, val.clone()));
                    }
                    if let Err(err) = self.workspace.write_environment(env) {
                        let _ = tx.send(Action::Notify {
                            message: err,
                            is_error: true,
                        });
                        return true;
                    }
                    let env_name = self.environments[env_idx].name.clone();
                    let _ = tx.send(Action::Notify {
                        message: format!("Saved {{{{{var_name}}}}} = {val} in [{env_name}]"),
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
            return true;
        }
        if let Some(rest) = cmd
            .strip_prefix("workspace ")
            .or_else(|| cmd.strip_prefix("ws "))
        {
            self.open_workspace(rest, tx);
            return true;
        }
        if cmd == "reload" {
            self.reload_workspace(tx);
            return true;
        }
        if let Some(rest) = cmd.strip_prefix("rename") {
            let arg = rest.trim();
            if arg.is_empty() {
                self.input_mode = InputMode::RenamingRequest {
                    target_idx: None,
                    buffer: self.current.name.clone(),
                };
            } else {
                self.rename_request(None, arg, tx);
            }
            return true;
        }
        if cmd == "ai" {
            self.request_ai_analysis(tx);
            return true;
        }
        if cmd == "curl" || cmd.starts_with("curl ") {
            let arg = cmd.strip_prefix("curl").unwrap_or("").trim();
            if arg.is_empty() {
                self.copy_curl_command(tx);
            } else if super::ai::is_curl_import_flag(arg) {
                self.input_mode = InputMode::ImportCurl {
                    buffer: String::new(),
                };
            } else {
                self.import_curl_command(arg, tx);
            }
            return true;
        }
        if let Some(rest) = cmd
            .strip_prefix("mkdir")
            .or_else(|| cmd.strip_prefix("folder"))
        {
            let arg = rest.trim();
            if arg.is_empty() {
                self.input_mode = InputMode::NewFolder {
                    buffer: String::new(),
                };
            } else {
                self.create_folder(arg, tx);
            }
            return true;
        }

        match cmd {
            "workspace" | "workspaces" | "ws" => {
                self.open_workspace_picker();
                true
            }
            "w" | "write" => {
                let name = self.current.name.clone();
                self.save_current_to_collection(name, tx);
                true
            }
            "send" | "s" => {
                self.send_request(tx);
                true
            }
            "fmt" | "format" => {
                self.sync_body_from_editor();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&self.current.body)
                    && let Ok(pretty) = serde_json::to_string_pretty(&v)
                {
                    self.current.body = pretty;
                    self.body_editor = Self::make_textarea(&self.current.body);
                }
                true
            }
            "saveresponse" | "saveresp" => {
                self.input_mode = InputMode::SaveResponse {
                    buffer: self.suggested_response_filename(),
                };
                true
            }
            _ => false,
        }
    }
}

impl HttpModule {
    /// Handle `:api sync [options]` (forwarded by `App` so it works from any tab).
    pub(crate) fn handle_api_command(
        &mut self,
        cmd: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> bool {
        let Some(rest) = cmd.strip_prefix(CMD_API) else {
            return false;
        };
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return false;
        }
        let tokens: Vec<&str> = rest.split_whitespace().collect();
        let Some(&subcommand) = tokens.first() else {
            notify_api_usage(tx);
            return true;
        };
        if matches!(subcommand, CMD_HELP | FLAG_HELP_SHORT | FLAG_HELP) {
            notify_api_usage(tx);
            return true;
        }
        if subcommand != CMD_SYNC {
            let _ = tx.send(Action::Notify {
                message: format!(
                    "{}{subcommand} · {MSG_API_USAGE}",
                    MSG_UNKNOWN_API_SUBCOMMAND
                ),
                is_error: true,
            });
            return true;
        }

        let mut args: Vec<String> = tokens[1..]
            .iter()
            .map(|token| (*token).to_string())
            .collect();
        if args
            .iter()
            .any(|arg| matches!(arg.as_str(), FLAG_HELP_SHORT | FLAG_HELP))
        {
            notify_api_usage(tx);
            return true;
        }
        if self.api_syncing {
            let _ = tx.send(Action::Notify {
                message: MSG_API_SYNC_RUNNING.to_string(),
                is_error: true,
            });
            return true;
        }
        let has_repo = args
            .iter()
            .any(|arg| matches!(arg.as_str(), FLAG_REPO_SHORT | FLAG_REPO));
        if !has_repo
            && let Some(repo) = super::code_link::resolve_repo_root(
                &self.workspace.root,
                crate::config::get().code_repo.as_deref(),
            )
        {
            args.push(FLAG_REPO.to_string());
            args.push(repo.to_string_lossy().to_string());
        }

        self.api_syncing = true;
        let _ = tx.send(Action::Notify {
            message: MSG_API_SYNC_STARTED.to_string(),
            is_error: false,
        });
        let tx_clone = tx.clone();
        tokio::spawn(async move {
            let result = crate::ocgen::sync(&args)
                .await
                .map_err(|err| format!("{err:#}"));
            let _ = tx_clone.send(Action::Http(HttpAction::ApiSyncFinished { result }));
        });
        true
    }

    fn apply_api_sync_outcome(&mut self, outcome: SyncOutcome, tx: &mpsc::UnboundedSender<Action>) {
        let out_dir = outcome.out_dir.clone();
        let template = if outcome.dry_run {
            MSG_API_SYNC_DRY_RUN
        } else {
            MSG_API_SYNC_DONE
        };
        let message = format_sync_summary(template, &outcome);
        if outcome.dry_run {
            let _ = tx.send(Action::Notify {
                message,
                is_error: false,
            });
            return;
        }

        let current_root = self.workspace.root.clone();
        let target = if current_root == out_dir || out_dir.starts_with(&current_root) {
            current_root
        } else {
            out_dir
        };
        let previous_folder = self.current.folder.clone();
        let previous_name = self.current.name.clone();
        let previous_env = self.active_env_ref().map(|env| env.name.clone());
        match HttpWorkspace::load(target) {
            Ok(data) => {
                self.workspace = data.workspace;
                self.collections = data.requests;
                self.folders = data.folders;
                self.collapsed.clear();
                if data.environments.is_empty() {
                    self.environments.clear();
                    self.active_env = None;
                } else {
                    self.environments = data.environments;
                    let env_index = previous_env
                        .as_deref()
                        .and_then(|name| self.environments.iter().position(|env| env.name == name))
                        .unwrap_or(0);
                    self.active_env = Some(env_index);
                }
                let next = self
                    .collections
                    .iter()
                    .find(|spec| spec.folder == previous_folder && spec.name == previous_name)
                    .cloned()
                    .or_else(|| self.collections.first().cloned());
                if let Some(spec) = next {
                    self.load_request(spec);
                } else {
                    self.current = HttpRequestSpec::default();
                    self.body_editor = Self::make_textarea(&self.current.body);
                    self.doc_editor = Self::make_textarea(&self.current.docs);
                }
                self.clamp_sidebar_selection();
                let _ = tx.send(Action::Notify {
                    message,
                    is_error: false,
                });
            }
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: format!("{MSG_API_SYNC_RELOAD_FAILED}{err}"),
                    is_error: true,
                });
            }
        }
    }

    pub(super) fn update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        if matches!(action, Action::Tick) {
            self.poll_external_edit(tx);
            return;
        }
        let Action::Http(http_action) = action else {
            return;
        };

        match http_action {
            HttpAction::ApiSyncFinished { result } => {
                self.api_syncing = false;
                match result {
                    Ok(outcome) => self.apply_api_sync_outcome(outcome.clone(), tx),
                    Err(err) => {
                        let _ = tx.send(Action::Notify {
                            message: err.clone(),
                            is_error: true,
                        });
                    }
                }
            }
            HttpAction::AiChunk { seq, chunk } => {
                if let Some(viewer) = &mut self.ai_viewer
                    && viewer.seq == *seq
                    && viewer.loading
                {
                    viewer.append_chunk(chunk);
                }
            }
            HttpAction::AiFinished { seq, result } => {
                if let Some(viewer) = &mut self.ai_viewer
                    && viewer.seq == *seq
                {
                    viewer.finish(result.clone());
                }
            }
            HttpAction::ResponseReceived { request_id, result } => {
                if *request_id != self.active_request_id {
                    return;
                }
                self.is_sending = false;
                self.cancel_token = None;
                let spec_for_hist = self
                    .pending_request_spec
                    .take()
                    .unwrap_or_else(|| self.current.clone());

                match result {
                    Ok(data) => {
                        self.record_history(
                            Some(data.status),
                            Some(data.duration_ms),
                            None,
                            spec_for_hist,
                        );
                        self.response = Some(data.clone());
                        self.response_error = None;
                        self.response_scroll = 0;
                        self.response_match_pos = None;
                    }
                    Err(err) => {
                        self.record_history(None, None, Some(err.clone()), spec_for_hist);
                        self.response_error = Some(err.clone());
                    }
                }
            }
        }
    }
}

fn notify_api_usage(tx: &mpsc::UnboundedSender<Action>) {
    let _ = tx.send(Action::Notify {
        message: MSG_API_USAGE.to_string(),
        is_error: false,
    });
}

fn format_sync_summary(template: &str, outcome: &SyncOutcome) -> String {
    template
        .replace("{operations}", &outcome.operation_count.to_string())
        .replace("{requests}", &outcome.request_count.to_string())
        .replace("{linked}", &outcome.linked_count.to_string())
        .replace("{out}", &outcome.out_dir.display().to_string())
}
