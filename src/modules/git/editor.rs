//! Hidden CLI modes used as Git's sequence and commit-message editors.
//!
//! Git invokes `$GIT_SEQUENCE_EDITOR <todo-file>` and `$GIT_EDITOR <msg-file>`.
//! Pointing both at the binary itself avoids launching an external editor while
//! the TUI is running, and works on macOS, Linux and Windows.

use std::path::Path;

use crate::cli::{
    CLI_GIT_EDITOR, CLI_GIT_EDITOR_MESSAGE, CLI_GIT_EDITOR_SEQUENCE, GitEditorMode,
    parse_git_editor,
};

use super::{constants::*, rebase::decode_editor_queue};

/// Returns `Some(result)` when `args` requests one of the hidden editor modes.
pub fn run_hidden_editor_mode(args: &[String]) -> Option<Result<(), String>> {
    let parsed = parse_git_editor(args)?;
    Some(match parsed {
        Ok((GitEditorMode::Sequence, rest)) => run_sequence_editor(rest),
        Ok((GitEditorMode::Message, rest)) => run_message_editor(rest),
        Err(err) => Err(err.to_string()),
    })
}

fn run_sequence_editor(args: &[String]) -> Result<(), String> {
    let (src, dst) = editor_paths(args)?;
    std::fs::copy(src, dst).map(|_| ()).map_err(|e| {
        format!(
            "Failed to copy rebase todo from {} to {}: {e}",
            src.display(),
            dst.display()
        )
    })
}

fn run_message_editor(args: &[String]) -> Result<(), String> {
    let (queue_path, msg_path) = editor_paths(args)?;
    let text = std::fs::read_to_string(queue_path)
        .map_err(|e| format!("Failed to read reword queue: {e}"))?;
    let mut queue = decode_editor_queue(&text);
    let next = queue.pop_front().flatten();
    std::fs::write(
        queue_path,
        serde_json::to_string(&queue).unwrap_or_default(),
    )
    .map_err(|e| format!("Failed to update reword queue: {e}"))?;
    if let Some(message) = next {
        std::fs::write(msg_path, message)
            .map_err(|e| format!("Failed to write commit message: {e}"))?;
    }
    Ok(())
}

fn editor_paths(args: &[String]) -> Result<(&Path, &Path), String> {
    let src = args
        .first()
        .ok_or_else(|| MSG_MISSING_EDITOR_SOURCE.to_string())?;
    let dst = args
        .get(1)
        .ok_or_else(|| MSG_MISSING_EDITOR_TARGET.to_string())?;
    Ok((Path::new(src), Path::new(dst)))
}

pub fn sequence_editor_command(todo_src: &Path) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate executable: {e}"))?;
    Ok(format!(
        "\"{}\" {} {} \"{}\"",
        exe.display(),
        CLI_GIT_EDITOR,
        CLI_GIT_EDITOR_SEQUENCE,
        todo_src.display()
    ))
}

pub fn message_editor_command(map_path: &Path) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate executable: {e}"))?;
    Ok(format!(
        "\"{}\" {} {} \"{}\"",
        exe.display(),
        CLI_GIT_EDITOR,
        CLI_GIT_EDITOR_MESSAGE,
        map_path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_editor_paths_validation() {
        let args = vec!["/tmp/src".to_string(), "/tmp/dst".to_string()];
        let (src, dst) = editor_paths(&args).unwrap();
        assert_eq!(src, Path::new("/tmp/src"));
        assert_eq!(dst, Path::new("/tmp/dst"));
        assert!(editor_paths(&args[..1]).is_err());
    }

    #[test]
    fn test_hidden_mode_detection() {
        assert!(run_hidden_editor_mode(&["--help".to_string()]).is_none());
        let sequence = vec![
            CLI_GIT_EDITOR.to_string(),
            CLI_GIT_EDITOR_SEQUENCE.to_string(),
            "/tmp/src".to_string(),
            "/tmp/dst".to_string(),
        ];
        assert!(run_hidden_editor_mode(&sequence).is_some());
        let message = vec![
            CLI_GIT_EDITOR.to_string(),
            CLI_GIT_EDITOR_MESSAGE.to_string(),
            "/tmp/map".to_string(),
            "/tmp/msg".to_string(),
        ];
        assert!(run_hidden_editor_mode(&message).is_some());
    }
}
