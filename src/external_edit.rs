//! Shared staging and polling for editing multi-line drafts in an external
//! editor (`$EDITOR`, default `nvim`) or the host Neovim instance.
//!
//! A module stages its draft into a unique temporary file, calls
//! [`ExternalEdit::open`] (which sends [`Action::OpenCode`]), and polls the
//! file on every `Action::Tick` through [`ExternalEdit::poll`]. When the
//! editor writes the file, `poll` returns the normalized text and the module
//! applies it to its own draft. The same path works for a suspended `$EDITOR`
//! and for the `xdeck.nvim` host channel (`XDECK_NVIM_SOCKET`).

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use tokio::sync::mpsc;

use crate::action::Action;

const TEMP_DIR_TEMPLATE: &str = "xdeck-edit-{pid}-{id}";
const LF: char = '\n';
const CRLF_SUFFIX: &str = "\r\n";
const MSG_PREPARE_FAILED: &str = "Failed to prepare editor file: ";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    modified: Option<SystemTime>,
    len: u64,
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let meta = fs::metadata(path).ok()?;
    Some(FileStamp {
        modified: meta.modified().ok(),
        len: meta.len(),
    })
}

/// One staged draft: the temporary file, the last content seen in it, and the
/// file stamp used to detect editor writes.
#[derive(Debug, Clone)]
pub struct ExternalEdit {
    path: PathBuf,
    last_seen: String,
    stamp: Option<FileStamp>,
}

impl ExternalEdit {
    /// Write `content` to a fresh temporary file named `file_name`.
    ///
    /// The staged file always ends with a newline so editors do not report a
    /// missing final newline; [`ExternalEdit::poll`] strips that terminator
    /// again.
    pub fn stage(file_name: &str, content: &str) -> Result<Self, String> {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir_name = TEMP_DIR_TEMPLATE
            .replace("{pid}", &std::process::id().to_string())
            .replace("{id}", &id.to_string());
        let dir = std::env::temp_dir().join(dir_name);
        fs::create_dir_all(&dir).map_err(|err| format!("{MSG_PREPARE_FAILED}{err}"))?;
        let path = dir.join(file_name);
        let payload = editor_file_content(content);
        fs::write(&path, &payload).map_err(|err| format!("{MSG_PREPARE_FAILED}{err}"))?;
        let stamp = file_stamp(&path);
        Ok(Self {
            path,
            last_seen: payload,
            stamp,
        })
    }

    /// Watch an existing file (for in-place edits such as request `.yml`).
    pub fn watch(path: PathBuf, baseline: String) -> Self {
        let stamp = file_stamp(&path);
        Self {
            path,
            last_seen: baseline,
            stamp,
        }
    }

    /// Stage `content` into a throwaway file and open it without tracking
    /// write-back (for read-only viewing).
    pub fn open_once(
        file_name: &str,
        content: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> Result<(), String> {
        let edit = Self::stage(file_name, content)?;
        edit.open(tx);
        Ok(())
    }

    /// Ask the main loop to open the staged file in `$EDITOR` / host Neovim.
    pub fn open(&self, tx: &mpsc::UnboundedSender<Action>) {
        let _ = tx.send(Action::OpenCode {
            file: self.path.to_string_lossy().into_owned(),
            line: None,
            symbol: None,
            reload_git: false,
        });
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Return the edited text when the editor saved a new revision since the
    /// last call, otherwise `None`.
    pub fn poll(&mut self) -> Option<String> {
        let stamp = file_stamp(&self.path);
        if stamp == self.stamp {
            return None;
        }
        self.stamp = stamp;
        let raw = fs::read_to_string(&self.path).ok()?;
        if raw == self.last_seen {
            return None;
        }
        self.last_seen = raw.clone();
        Some(normalize_edited_text(&raw))
    }
}

fn editor_file_content(text: &str) -> String {
    if text.is_empty() || text.ends_with(LF) {
        text.to_string()
    } else {
        format!("{text}{LF}")
    }
}

fn normalize_edited_text(raw: &str) -> String {
    raw.strip_suffix(CRLF_SUFFIX)
        .or_else(|| raw.strip_suffix(LF))
        .unwrap_or(raw)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_appends_newline_and_poll_returns_normalized_text() {
        let mut edit = ExternalEdit::stage("draft.txt", "first").unwrap();
        assert_eq!(fs::read_to_string(edit.path()).unwrap(), "first\n");
        assert_eq!(edit.poll(), None);

        fs::write(edit.path(), "second\r\n").unwrap();
        assert_eq!(edit.poll().as_deref(), Some("second"));
        // Same content a second time is not reported again.
        assert_eq!(edit.poll(), None);

        fs::write(edit.path(), "third").unwrap();
        assert_eq!(edit.poll().as_deref(), Some("third"));
    }

    #[test]
    fn stage_keeps_existing_trailing_newline_and_empty_content() {
        let edit = ExternalEdit::stage("empty.txt", "").unwrap();
        assert_eq!(fs::read_to_string(edit.path()).unwrap(), "");
        let edit = ExternalEdit::stage("doc.md", "line\n").unwrap();
        assert_eq!(fs::read_to_string(edit.path()).unwrap(), "line\n");
    }

    #[test]
    fn watch_reports_external_write_on_existing_file() {
        let path =
            std::env::temp_dir().join(format!("xdeck_edit_watch_{}.txt", std::process::id()));
        fs::write(&path, "old\n").unwrap();
        let mut edit = ExternalEdit::watch(path.clone(), "old\n".to_string());
        assert_eq!(edit.poll(), None);

        fs::write(&path, "new\n").unwrap();
        assert_eq!(edit.poll().as_deref(), Some("new"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn open_once_sends_open_code_and_does_not_need_session() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        ExternalEdit::open_once("view.json", "{}", &tx).unwrap();
        match rx.try_recv() {
            Ok(Action::OpenCode { file, line, .. }) => {
                assert!(file.ends_with("view.json"));
                assert_eq!(line, None);
            }
            other => panic!("expected OpenCode, got {other:?}"),
        }
    }
}
