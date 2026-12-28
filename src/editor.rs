//! External editor launching for source jumps.
//!
//! In a normal terminal `$EDITOR` runs as a suspended child process. When
//! xdeck is hosted inside a Neovim terminal buffer, the plugin passes its
//! RPC address via [`ENV_NVIM_SOCKET`] so files open in the host Neovim
//! instance instead of spawning a nested editor.

use tokio::process::Command;

pub const ENV_EDITOR: &str = "EDITOR";
pub const ENV_NVIM_SOCKET: &str = "XDECK_NVIM_SOCKET";
pub const DEFAULT_EDITOR: &str = "nvim";

const NVIM_BIN: &str = "nvim";
const NVIM_SERVER_FLAG: &str = "--server";
const NVIM_REMOTE_EXPR_FLAG: &str = "--remote-expr";
const LUA_OPEN_CALL: &str =
    "luaeval(\"require('xdeck.editor').open(_A[1], tonumber(_A[2]), _A[3])\", [{}, {}, {}])";
const MSG_EDITOR_LAUNCH: &str = "Failed to launch editor ";
const MSG_EDITOR_EXIT: &str = "Editor exited with status ";
const MSG_REMOTE_EDITOR_LAUNCH: &str = "Failed to launch Neovim RPC: ";
const MSG_REMOTE_EDITOR_FAILED: &str = "Neovim remote open failed: ";
const MSG_UNSUPPORTED_PATH: &str = "Editor path contains unsupported control characters";

/// Socket address exported by the `xdeck.nvim` plugin, when hosted by Neovim.
pub fn embedded_nvim_socket() -> Option<String> {
    std::env::var(ENV_NVIM_SOCKET)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Run the user's editor as a blocking child (`$EDITOR`, defaulting to nvim).
pub async fn open_external_editor(
    file: &str,
    line: Option<u32>,
    symbol: Option<&str>,
) -> Result<(), String> {
    let raw = std::env::var(ENV_EDITOR)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_EDITOR.to_string());
    let mut parts = raw.split_whitespace();
    let program = parts.next().unwrap_or(DEFAULT_EDITOR);
    let jump_args = crate::modules::http::code_link::editor_jump_args(line, symbol);
    let status = Command::new(program)
        .args(parts)
        .args(jump_args)
        .arg(file)
        .status()
        .await
        .map_err(|err| format!("{MSG_EDITOR_LAUNCH}{program}: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{MSG_EDITOR_EXIT}{status}"))
    }
}

/// Ask the host Neovim instance to open `file` at `line` / `symbol` through
/// the `xdeck.editor` Lua module.
pub async fn open_in_remote_nvim(
    socket: &str,
    file: &str,
    line: Option<u32>,
    symbol: Option<&str>,
) -> Result<(), String> {
    let expr = remote_open_expr(file, line, symbol)?;
    let output = Command::new(NVIM_BIN)
        .arg(NVIM_SERVER_FLAG)
        .arg(socket)
        .arg(NVIM_REMOTE_EXPR_FLAG)
        .arg(&expr)
        .output()
        .await
        .map_err(|err| format!("{MSG_REMOTE_EDITOR_LAUNCH}{NVIM_BIN}: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let detail = if stderr.is_empty() {
        output.status.to_string()
    } else {
        stderr
    };
    Err(format!("{MSG_REMOTE_EDITOR_FAILED}{detail}"))
}

/// Build the Vimscript expression evaluated by `nvim --remote-expr`.
///
/// Arguments travel as a Vim string list (`_A`) so paths containing spaces,
/// quotes or `|` stay data rather than being interpolated as Ex commands.
pub fn remote_open_expr(
    file: &str,
    line: Option<u32>,
    symbol: Option<&str>,
) -> Result<String, String> {
    validate_text(file)?;
    let symbol = symbol.unwrap_or("");
    validate_text(symbol)?;
    let line = line.filter(|value| *value > 0).unwrap_or(0).to_string();
    let args = format!(
        "[{}, {}, {}]",
        vim_single_quoted(file),
        vim_single_quoted(&line),
        vim_single_quoted(symbol)
    );
    Ok(LUA_OPEN_CALL.replacen("[{}, {}, {}]", &args, 1))
}

fn validate_text(value: &str) -> Result<(), String> {
    if value
        .chars()
        .any(|ch| ch == '\n' || ch == '\r' || ch == '\0' || ch.is_control())
    {
        return Err(MSG_UNSUPPORTED_PATH.to_string());
    }
    Ok(())
}

/// Vimscript single-quoted literal: only `'` is escaped by doubling.
fn vim_single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remote_open_expr_builds_vim_list() {
        let expr = remote_open_expr("/tmp/a b'c.rs", Some(42), Some("do_it")).unwrap();
        assert_eq!(
            expr,
            "luaeval(\"require('xdeck.editor').open(_A[1], tonumber(_A[2]), _A[3])\", \
             ['/tmp/a b''c.rs', '42', 'do_it'])"
        );
    }

    #[test]
    fn test_remote_open_expr_defaults_and_rejects_control_chars() {
        let expr = remote_open_expr("src/main.rs", Some(0), None).unwrap();
        assert!(expr.contains("['src/main.rs', '0', '']"));
        assert!(remote_open_expr("a\nb", None, None).is_err());
        assert!(remote_open_expr("ok", None, Some("bad\r")).is_err());
    }
}
