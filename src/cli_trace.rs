//! Preview of native CLI commands about to be executed.
//!
//! Modules report a command right before spawning the underlying process;
//! the app renders it in a bottom-right toast so the user can see which
//! command is running (and copy it if needed).

use std::sync::OnceLock;

use tokio::sync::mpsc;

use crate::action::Action;

const CLI_ARG_SEPARATOR: &str = " ";
const CLI_SHELL_QUOTE: char = '\'';
const CLI_SHELL_QUOTE_ESCAPED: &str = "'\\''";
const CLI_EMPTY_QUOTED_ARG: &str = "''";
const CLI_CONTROL_REPLACEMENT: char = ' ';
const CLI_SAFE_ARG_SYMBOLS: &str = "-_./:=@,+%^~";

static ACTION_TX: OnceLock<mpsc::UnboundedSender<Action>> = OnceLock::new();

/// Register the action channel used to forward command previews to the app.
pub fn init(tx: &mpsc::UnboundedSender<Action>) {
    let _ = ACTION_TX.set(tx.clone());
}

/// Report a command that is about to be executed. No-op when the app has not
/// initialized a channel (for example in unit tests).
pub fn report(program: &str, args: &[&str]) {
    let Some(tx) = ACTION_TX.get() else {
        return;
    };
    let command = format_command(program, args);
    let _ = tx.send(Action::CliCommand { command });
}

/// Render `program args...` the way it would be typed in a shell, quoting
/// arguments with whitespace or special characters and flattening control
/// characters so the command fits on a single toast line.
pub fn format_command(program: &str, args: &[&str]) -> String {
    let mut out = String::from(program);
    for arg in args {
        out.push_str(CLI_ARG_SEPARATOR);
        out.push_str(&format_arg(arg));
    }
    out
}

fn format_arg(arg: &str) -> String {
    let sanitized: String = arg
        .chars()
        .map(|c| {
            if c.is_control() {
                CLI_CONTROL_REPLACEMENT
            } else {
                c
            }
        })
        .collect();
    if sanitized.is_empty() {
        return CLI_EMPTY_QUOTED_ARG.to_string();
    }
    let needs_quote = sanitized
        .chars()
        .any(|c| !(c.is_ascii_alphanumeric() || CLI_SAFE_ARG_SYMBOLS.contains(c)));
    if !needs_quote {
        return sanitized;
    }
    let escaped = sanitized.replace(CLI_SHELL_QUOTE, CLI_SHELL_QUOTE_ESCAPED);
    format!("{CLI_SHELL_QUOTE}{escaped}{CLI_SHELL_QUOTE}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_command_keeps_plain_args_unquoted() {
        assert_eq!(
            format_command("git", &["status", "--porcelain=v1", "-uall"]),
            "git status --porcelain=v1 -uall"
        );
        assert_eq!(
            format_command("git", &["diff", "--unified=3", "--", "src/main.rs"]),
            "git diff --unified=3 -- src/main.rs"
        );
    }

    #[test]
    fn test_format_command_quotes_args_with_spaces_and_quotes() {
        assert_eq!(
            format_command("git", &["commit", "-m", "fix: handle empty state"]),
            "git commit -m 'fix: handle empty state'"
        );
        assert_eq!(
            format_command("git", &["commit", "-m", "it's fine"]),
            "git commit -m 'it'\\''s fine'"
        );
        assert_eq!(format_command("git", &["add", ""]), "git add ''");
    }

    #[test]
    fn test_format_command_flattens_control_chars() {
        assert_eq!(
            format_command("git", &["commit", "-m", "line1\nline2\ttab"]),
            "git commit -m 'line1 line2 tab'"
        );
    }
}
