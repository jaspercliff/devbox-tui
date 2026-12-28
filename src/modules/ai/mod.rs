//! AI helpers: run the configured AI CLI command (default `opencode run`)
//! as a subprocess and turn its output into plain text for git workflows.

pub mod constants;
pub mod prompts;

use std::path::Path;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::process::Command;

use constants::*;

/// Run one prompt through the configured AI command and return its text.
///
/// The command template comes from [`crate::config::Config::ai_command`]
/// (default `opencode run --format json ...`); `{prompt}` / `{model}`
/// placeholders are substituted per call. The child process is bounded by
/// [`AI_TIMEOUT_SECS`] and killed on timeout or when the caller drops the
/// future. Prompts must not require tool use; the diff titled input is
/// embedded directly so the model answers in one step.
///
/// For the default OpenCode command each run creates a top-level session; the
/// session id is read back from the JSONL stream and deleted afterward so
/// these one-shot calls do not pile up in the user's session list. Output
/// parsing accepts both OpenCode JSONL events and plain-text stdout from other
/// CLI tools.
pub async fn generate(cwd: &Path, prompt: &str) -> Result<String, String> {
    let config = crate::config::get();
    let (program, args) = build_command(&config.ai_command, prompt, config.ai_model.as_deref())?;
    let child = Command::new(&program)
        .args(&args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| format!("{ERR_AI_SPAWN_PREFIX}{program}{ERR_AI_DETAIL_SEPARATOR}{err}"))?;

    let output = match tokio::time::timeout(
        Duration::from_secs(AI_TIMEOUT_SECS),
        child.wait_with_output(),
    )
    .await
    {
        Ok(Ok(output)) => output,
        Ok(Err(err)) => return Err(format!("{ERR_AI_WAIT_PREFIX}{err}")),
        Err(_) => return Err(ERR_AI_TIMEOUT.to_string()),
    };

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let archived = args.iter().any(|arg| arg == OPENCODE_ARCHIVED_FLAG);
    if !archived
        && is_opencode_program(&program)
        && let Some(session_id) = parse_session_id(&stdout)
    {
        // Cleanup must never delay handing the reply back to the UI: run the
        // second `opencode session delete` process in the background.
        let program = program.clone();
        let cwd = cwd.to_path_buf();
        tokio::spawn(async move {
            cleanup_session(&program, &cwd, &session_id).await;
        });
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = stdout.trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(format!("{ERR_AI_FAILED}{detail}"));
    }

    let text = extract_output(&stdout);
    if text.trim().is_empty() {
        return Err(ERR_AI_EMPTY.to_string());
    }
    Ok(text)
}

/// Resolve a command template into `(program, args)` for one call.
///
/// - First non-empty token is the executable (leading `~/` expanded).
/// - Tokens containing `{prompt}` get the prompt substituted; when no token
///   contains it the prompt is appended as the final argument.
/// - Tokens containing `{model}` get `ai_model` substituted; when no model is
///   configured, a standalone `{model}` token is dropped together with its
///   preceding flag (e.g. `--model`), and any other token containing `{model}`
///   is dropped entirely.
pub fn build_command(
    template: &[String],
    prompt: &str,
    model: Option<&str>,
) -> Result<(String, Vec<String>), String> {
    let model = model.map(str::trim).filter(|m| !m.is_empty());
    let mut program: Option<String> = None;
    let mut args: Vec<String> = Vec::new();
    let mut has_prompt = false;
    for raw in template {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        if program.is_none() {
            program = Some(expand_program_path(token));
            continue;
        }
        let mut token = token.to_string();
        if token.contains(AI_MODEL_PLACEHOLDER) {
            match model {
                Some(model) => token = token.replace(AI_MODEL_PLACEHOLDER, model),
                None => {
                    if token == AI_MODEL_PLACEHOLDER
                        && args.last().is_some_and(|prev| is_flag_token(prev))
                    {
                        args.pop();
                    }
                    continue;
                }
            }
        }
        if token.contains(AI_PROMPT_PLACEHOLDER) {
            has_prompt = true;
            token = token.replace(AI_PROMPT_PLACEHOLDER, prompt);
        }
        args.push(token);
    }
    let program = program.ok_or_else(|| ERR_AI_NO_COMMAND.to_string())?;
    if !has_prompt {
        args.push(prompt.to_string());
    }
    Ok((program, args))
}

fn is_flag_token(token: &str) -> bool {
    token.starts_with(FLAG_PREFIX) && token.chars().count() > 1
}

fn expand_program_path(program: &str) -> String {
    let Some(rest) = program.strip_prefix(TILDE_PREFIX) else {
        return program.to_string();
    };
    match std::env::var_os(HOME_ENV) {
        Some(home) if !rest.is_empty() => {
            Path::new(&home).join(rest).to_string_lossy().into_owned()
        }
        _ => program.to_string(),
    }
}

/// Whether the configured program is OpenCode itself (by file name), which is
/// the only case where the session-list cleanup subcommand applies.
pub fn is_opencode_program(program: &str) -> bool {
    Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        == Some(OPENCODE_BIN)
}

/// Best-effort removal of the one-shot session created by `opencode run`.
/// Failures are ignored: leaving a session behind must not fail generation.
async fn cleanup_session(program: &str, cwd: &Path, session_id: &str) {
    let Ok(mut child) = Command::new(program)
        .arg(OPENCODE_SESSION_SUBCOMMAND)
        .arg(OPENCODE_SESSION_DELETE_SUBCOMMAND)
        .arg(session_id)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        return;
    };
    let _ = tokio::time::timeout(
        Duration::from_secs(AI_SESSION_CLEANUP_TIMEOUT_SECS),
        child.wait(),
    )
    .await;
}

/// Extract the session id from OpenCode's JSONL events (`sessionID` field).
pub fn parse_session_id(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        if let Some(id) = value.get(FIELD_SESSION_ID).and_then(|v| v.as_str())
            && !id.is_empty()
        {
            return Some(id.to_string());
        }
    }
    None
}

/// `Ctrl+G` in an input modal asks the AI to fill the buffer.
pub fn is_trigger_key(key: &KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char(AI_TRIGGER_KEY)
}

/// Extract assistant text parts from OpenCode's `--format json` JSONL stream.
/// Non-JSON lines, step markers and tool events are ignored.
pub fn parse_run_output(stdout: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for line in stdout.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        if value.get(FIELD_TYPE).and_then(|v| v.as_str()) != Some(EVENT_TEXT) {
            continue;
        }
        if let Some(text) = value.pointer(POINTER_PART_TEXT).and_then(|v| v.as_str())
            && !text.trim().is_empty()
        {
            parts.push(text.trim().to_string());
        }
    }
    parts.join(TEXT_JOINER)
}

/// Extract the assistant reply from stdout: use OpenCode JSONL text events
/// when present, otherwise fall back to plain-text stdout for other CLI tools.
/// A pure JSONL event stream without any text event yields an empty string
/// (instead of leaking raw event JSON into the draft).
pub fn extract_output(stdout: &str) -> String {
    let parsed = parse_run_output(stdout);
    if !parsed.trim().is_empty() {
        return parsed;
    }
    if stdout.lines().any(is_event_line) {
        return String::new();
    }
    stdout.trim().to_string()
}

fn is_event_line(line: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(line.trim())
        .ok()
        .is_some_and(|value| value.get(FIELD_TYPE).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_parts_and_ignores_other_events() {
        let stream = concat!(
            "{\"type\":\"step_start\",\"part\":{\"type\":\"step-start\"}}\n",
            "{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"feat: 添加功能\"}}\n",
            "{\"type\":\"tool\",\"part\":{\"type\":\"tool\",\"text\":\"ignored\"}}\n",
            "not json\n",
            "{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"正文\"}}\n",
        );
        assert_eq!(parse_run_output(stream), "feat: 添加功能\n正文");
    }

    fn default_template() -> Vec<String> {
        default_ai_command()
    }

    #[test]
    fn build_command_default_passes_model_before_prompt() {
        let (program, args) = build_command(
            &default_template(),
            "draft it",
            Some("magpie/grok/grok-4.7"),
        )
        .unwrap();
        assert_eq!(program, OPENCODE_BIN);
        assert_eq!(
            args.first().map(String::as_str),
            Some(OPENCODE_RUN_SUBCOMMAND)
        );
        let flag = args
            .iter()
            .position(|arg| arg == OPENCODE_MODEL_FLAG)
            .expect("model flag missing");
        assert_eq!(args[flag + 1], "magpie/grok/grok-4.7");
        assert_eq!(args.last().map(String::as_str), Some("draft it"));
    }

    #[test]
    fn build_command_default_omits_model_when_unset_or_blank() {
        for model in [None, Some(""), Some("   ")] {
            let (program, args) = build_command(&default_template(), "draft it", model).unwrap();
            assert_eq!(program, OPENCODE_BIN);
            assert!(!args.iter().any(|arg| arg == OPENCODE_MODEL_FLAG));
            assert_eq!(args.last().map(String::as_str), Some("draft it"));
        }
    }

    #[test]
    fn build_command_custom_cli_appends_prompt_when_placeholder_missing() {
        let template = vec!["claude".to_string(), "-p".to_string()];
        let (program, args) = build_command(&template, "draft it", None).unwrap();
        assert_eq!(program, "claude");
        assert_eq!(args, vec!["-p".to_string(), "draft it".to_string()]);
    }

    #[test]
    fn build_command_substitutes_placeholders_inside_tokens() {
        let template = vec![
            "my-ai".to_string(),
            "--model={model}".to_string(),
            "--prompt={prompt}".to_string(),
        ];
        let (_, args) = build_command(&template, "hello", Some("gpt-x")).unwrap();
        assert_eq!(
            args,
            vec!["--model=gpt-x".to_string(), "--prompt=hello".to_string()]
        );
    }

    #[test]
    fn build_command_drops_model_token_and_flag_when_model_absent() {
        let template = vec![
            "my-ai".to_string(),
            "--model={model}".to_string(),
            "run".to_string(),
            "{model}".to_string(),
            "{prompt}".to_string(),
        ];
        let (_, args) = build_command(&template, "hello", None).unwrap();
        assert_eq!(args, vec!["run".to_string(), "hello".to_string()]);
    }

    #[test]
    fn build_command_rejects_empty_template() {
        assert_eq!(
            build_command(&[], "hello", None).unwrap_err(),
            ERR_AI_NO_COMMAND
        );
        assert_eq!(
            build_command(&["   ".to_string()], "hello", None).unwrap_err(),
            ERR_AI_NO_COMMAND
        );
    }

    #[test]
    fn extract_output_falls_back_to_plain_text_stdout() {
        assert_eq!(extract_output("  feat: add login  \n"), "feat: add login");
        assert!(extract_output("{\"type\":\"step_finish\"}\n").is_empty());
        let stream = "{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"feat: x\"}}\n";
        assert_eq!(extract_output(stream), "feat: x");
    }

    #[test]
    fn opencode_program_detection_uses_file_name() {
        assert!(is_opencode_program("opencode"));
        assert!(is_opencode_program("/usr/local/bin/opencode"));
        assert!(!is_opencode_program("claude"));
        assert!(!is_opencode_program("/opt/opencode-wrapper"));
    }

    #[test]
    fn empty_output_yields_empty_string() {
        assert!(parse_run_output("{\"type\":\"step_finish\"}\n").is_empty());
    }

    #[test]
    fn parses_session_id_from_first_valid_event() {
        let stream = concat!(
            "{\"type\":\"error\",\"sessionID\":\"\"}\n",
            "not json\n",
            "{\"type\":\"step_start\",\"sessionID\":\"ses_abc123\",\"part\":{}}\n",
            "{\"type\":\"text\",\"sessionID\":\"ses_abc123\",\"part\":{\"text\":\"hi\"}}\n",
        );
        assert_eq!(parse_session_id(stream).as_deref(), Some("ses_abc123"));
    }

    #[test]
    fn missing_session_id_returns_none() {
        assert!(parse_session_id("{\"type\":\"step_finish\"}\n").is_none());
        assert!(parse_session_id("").is_none());
    }

    #[test]
    fn trigger_key_requires_ctrl_g() {
        let ctrl_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);
        let plain_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(is_trigger_key(&ctrl_g));
        assert!(!is_trigger_key(&plain_g));
        assert!(!is_trigger_key(&ctrl_c));
    }
}
