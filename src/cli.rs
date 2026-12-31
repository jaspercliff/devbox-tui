//! Top-level command-line parsing for `xdeck`.
//!
//! The CLI is intentionally small and alias-free: a TUI shortcut per module,
//! a single `update` command, and `api` for OpenAPI generation.

use anyhow::{Result, bail};

pub const NAME: &str = "xdeck";

// --- module tabs (must match `App::active_tab`) ---
const CMD_TODO: &str = "todo";
const CMD_DOCKER: &str = "docker";
const CMD_HTTP: &str = "http";
const CMD_GIT: &str = "git";
const CMD_GITHUB: &str = "github";
const CMD_UTILS: &str = "utils";
const CMD_SSH: &str = "ssh";
const TAB_TODO: usize = 0;
const TAB_DOCKER: usize = 1;
const TAB_HTTP: usize = 2;
const TAB_GIT: usize = 3;
const TAB_GITHUB: usize = 4;
const TAB_UTILS: usize = 5;
const TAB_SSH: usize = 6;

// --- commands ---
const CMD_UPDATE: &str = "update";
const CMD_API: &str = "api";

// --- flags ---
const FLAG_HELP_SHORT: &str = "-h";
const FLAG_HELP: &str = "--help";
const FLAG_VERSION_SHORT: &str = "-V";
const FLAG_VERSION: &str = "--version";
const FLAG_CHECK: &str = "--check";
const FLAG_FORCE: &str = "--force";

// --- hidden git editor flags (used inside `GIT_SEQUENCE_EDITOR` / `GIT_EDITOR`) ---
pub const CLI_GIT_EDITOR: &str = "--git-editor";
pub const CLI_GIT_EDITOR_SEQUENCE: &str = "sequence";
pub const CLI_GIT_EDITOR_MESSAGE: &str = "message";

// --- messages ---
const MSG_UNKNOWN_COMMAND: &str = "unknown command: ";
const MSG_UNKNOWN_UPDATE_OPTION: &str = "unknown option for update: ";
const MSG_UNEXPECTED_ARGUMENT: &str = "unexpected argument: ";
const MSG_UNKNOWN_GIT_EDITOR_MODE: &str = "unknown git editor mode: ";
const MSG_MISSING_GIT_EDITOR_MODE: &str = "missing git editor mode";
const HELP_HINT: &str = "\nRun `xdeck --help` for usage.";

const HELP_TEMPLATE: &str = "\
{name} {version} — All-in-one Neovim-style developer TUI

Usage:
  {name} [todo|docker|http|git|github|utils|ssh]
  {name} update [--check] [--force]
  {name} api sync [options]
  {name} -h | --help
  {name} -V | --version

Commands:
  todo|docker|http|git|github|utils|ssh  Open the TUI on a tab (default: restore last session)
  update                      Install the latest release (--check: check only, --force: reinstall)
  api sync                    Generate OpenCollection requests from OpenAPI

Options:
  -h, --help                  Show this help
  -V, --version               Print version

Aliases: `x` after installing with install.sh, Homebrew, apt, dnf or Docker.
";

/// Parsed top-level command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// Launch the TUI, optionally on a specific tab.
    Tui {
        tab: Option<usize>,
    },
    Help,
    Version,
    Update {
        check: bool,
        force: bool,
    },
    /// Arguments after `api`, forwarded to `crate::ocgen::run`.
    Api(Vec<String>),
}

/// Hidden Git editor mode (`--git-editor <sequence|message> <src> <dst>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitEditorMode {
    Sequence,
    Message,
}

/// Render the `--help` output with the running version.
pub fn help_text(version: &str) -> String {
    HELP_TEMPLATE
        .replace("{name}", NAME)
        .replace("{version}", version)
}

/// Parse the arguments after the program name.
pub fn parse(args: &[String]) -> Result<CliCommand> {
    let Some(first) = args.first().map(String::as_str) else {
        return Ok(CliCommand::Tui { tab: None });
    };
    match first {
        FLAG_HELP_SHORT | FLAG_HELP => Ok(CliCommand::Help),
        FLAG_VERSION_SHORT | FLAG_VERSION => Ok(CliCommand::Version),
        CMD_API => Ok(CliCommand::Api(args[1..].to_vec())),
        CMD_UPDATE => parse_update(&args[1..]),
        _ => match tab_for(first) {
            Some(tab) => {
                if let Some(extra) = args.get(1) {
                    bail!("{MSG_UNEXPECTED_ARGUMENT}{extra}{HELP_HINT}");
                }
                Ok(CliCommand::Tui { tab: Some(tab) })
            }
            None => bail!("{MSG_UNKNOWN_COMMAND}{first}{HELP_HINT}"),
        },
    }
}

/// Recognise the hidden Git editor invocation, returning the mode and the
/// remaining path arguments. Returns `None` unless `args` starts with
/// [`CLI_GIT_EDITOR`].
pub fn parse_git_editor(args: &[String]) -> Option<Result<(GitEditorMode, &[String])>> {
    if args.first().map(String::as_str) != Some(CLI_GIT_EDITOR) {
        return None;
    }
    let rest = args.get(1..).unwrap_or(&[]);
    let parsed = match rest.first().map(String::as_str) {
        Some(CLI_GIT_EDITOR_SEQUENCE) => Ok((GitEditorMode::Sequence, &rest[1..])),
        Some(CLI_GIT_EDITOR_MESSAGE) => Ok((GitEditorMode::Message, &rest[1..])),
        Some(other) => Err(anyhow::anyhow!(
            "{MSG_UNKNOWN_GIT_EDITOR_MODE}{other}{HELP_HINT}"
        )),
        None => Err(anyhow::anyhow!("{MSG_MISSING_GIT_EDITOR_MODE}{HELP_HINT}")),
    };
    Some(parsed)
}

fn parse_update(args: &[String]) -> Result<CliCommand> {
    let mut check = false;
    let mut force = false;
    for arg in args {
        match arg.as_str() {
            FLAG_CHECK => check = true,
            FLAG_FORCE => force = true,
            other => bail!("{MSG_UNKNOWN_UPDATE_OPTION}{other}{HELP_HINT}"),
        }
    }
    Ok(CliCommand::Update { check, force })
}

fn tab_for(arg: &str) -> Option<usize> {
    match arg {
        CMD_TODO => Some(TAB_TODO),
        CMD_DOCKER => Some(TAB_DOCKER),
        CMD_HTTP => Some(TAB_HTTP),
        CMD_GIT => Some(TAB_GIT),
        CMD_GITHUB => Some(TAB_GITHUB),
        CMD_UTILS => Some(TAB_UTILS),
        CMD_SSH => Some(TAB_SSH),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_no_args_restores_session() {
        assert_eq!(parse(&[]).unwrap(), CliCommand::Tui { tab: None });
    }

    #[test]
    fn test_module_shortcuts() {
        for (name, tab) in [
            (CMD_TODO, TAB_TODO),
            (CMD_DOCKER, TAB_DOCKER),
            (CMD_HTTP, TAB_HTTP),
            (CMD_GIT, TAB_GIT),
            (CMD_GITHUB, TAB_GITHUB),
            (CMD_UTILS, TAB_UTILS),
            (CMD_SSH, TAB_SSH),
        ] {
            assert_eq!(
                parse(&args(&[name])).unwrap(),
                CliCommand::Tui { tab: Some(tab) }
            );
        }
        // Numeric shortcuts and unknown commands are rejected.
        assert!(parse(&args(&["4"])).is_err());
        assert!(parse(&args(&["unknown"])).is_err());
        assert!(parse(&args(&["git", "extra"])).is_err());
    }

    #[test]
    fn test_help_and_version() {
        assert_eq!(parse(&args(&["-h"])).unwrap(), CliCommand::Help);
        assert_eq!(parse(&args(&["--help"])).unwrap(), CliCommand::Help);
        assert_eq!(parse(&args(&["-V"])).unwrap(), CliCommand::Version);
        assert_eq!(parse(&args(&["--version"])).unwrap(), CliCommand::Version);
        assert!(parse(&args(&["version"])).is_err());
    }

    #[test]
    fn test_update_flags() {
        assert_eq!(
            parse(&args(&["update"])).unwrap(),
            CliCommand::Update {
                check: false,
                force: false
            }
        );
        assert_eq!(
            parse(&args(&["update", "--check"])).unwrap(),
            CliCommand::Update {
                check: true,
                force: false
            }
        );
        assert_eq!(
            parse(&args(&["update", "--check", "--force"])).unwrap(),
            CliCommand::Update {
                check: true,
                force: true
            }
        );
        assert!(parse(&args(&["update", "--check-only"])).is_err());
        assert!(parse(&args(&["self-update"])).is_err());
        assert!(parse(&args(&["--check-update"])).is_err());
    }

    #[test]
    fn test_api_passthrough() {
        let command = parse(&args(&["api", "sync", "--dry-run"])).unwrap();
        assert_eq!(
            command,
            CliCommand::Api(vec!["sync".to_string(), "--dry-run".to_string()])
        );
    }

    #[test]
    fn test_git_editor_detection() {
        let sequence = args(&[CLI_GIT_EDITOR, CLI_GIT_EDITOR_SEQUENCE, "src", "dst"]);
        let (mode, rest) = parse_git_editor(&sequence).unwrap().unwrap();
        assert_eq!(mode, GitEditorMode::Sequence);
        assert_eq!(rest, ["src", "dst"]);
        assert!(parse_git_editor(&args(&["--help"])).is_none());
        let unknown = args(&[CLI_GIT_EDITOR, "other"]);
        assert!(parse_git_editor(&unknown).unwrap().is_err());
        let missing = args(&[CLI_GIT_EDITOR]);
        assert!(parse_git_editor(&missing).unwrap().is_err());
    }

    #[test]
    fn test_help_mentions_every_command() {
        let text = help_text("1.2.3");
        for expected in [
            NAME,
            "1.2.3",
            "todo|docker|http|git|github|utils|ssh",
            "update [--check] [--force]",
            "api sync",
            "--version",
        ] {
            assert!(text.contains(expected), "help missing: {expected}");
        }
    }
}
