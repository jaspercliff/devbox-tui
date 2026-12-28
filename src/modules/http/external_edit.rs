//! External editor (`$EDITOR` / host Neovim) sessions for HTTP body, doc,
//! request `.yml` and response viewing.
//!
//! Body / doc edits are staged in temporary files and watched on `Tick`; YAML
//! edits happen in place on the real request file, and response viewing uses a
//! throwaway temp file.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use tokio::sync::mpsc;

use crate::action::Action;

use super::{
    HttpModule,
    client::BodyType,
    code_link::strip_doc_marker,
    oc_yaml::{is_oc_request_file, parse_oc_request_yml},
};

const TEMP_DIR_TEMPLATE: &str = "xdeck-http-edit-{pid}-{id}";
const BODY_FILE_PREFIX: &str = "body";
const DOC_FILE_NAME: &str = "doc.md";
const RESPONSE_FILE_PREFIX: &str = "response";
const REQUEST_YML_FALLBACK_STEM: &str = "request";
const EXT_JSON: &str = "json";
const EXT_XML: &str = "xml";
const EXT_SPARQL: &str = "sparql";
const EXT_TXT: &str = "txt";
const LF: char = '\n';
const CRLF_SUFFIX: &str = "\r\n";
const MSG_EDITOR_PREPARE_FAILED: &str = "Failed to prepare editor file: ";
const MSG_NO_RESPONSE_VIEW: &str = "No response to view";
const MSG_BODY_UPDATED: &str = "Updated body from editor";
const MSG_DOC_UPDATED: &str = "Updated doc from editor";
const MSG_YML_INVALID: &str = "Invalid request yml: ";
const MSG_YML_NOT_REQUEST: &str = "not an OpenCollection request file";
const MSG_YML_READ_FAILED: &str = "Failed to read request yml: ";
const MSG_YML_RELOADED: &str = "Reloaded request from yml: ";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ExternalEditKind {
    Body,
    Doc,
    RequestYml { folder: Option<String> },
}

#[derive(Debug, Clone)]
pub(super) struct ExternalEditSession {
    pub(super) kind: ExternalEditKind,
    pub(super) path: PathBuf,
    pub(super) last_seen: String,
    pub(super) stamp: Option<FileStamp>,
}

impl ExternalEditSession {
    fn new(kind: ExternalEditKind, path: PathBuf, baseline: String) -> Self {
        let stamp = file_stamp(&path);
        Self {
            kind,
            path,
            last_seen: baseline,
            stamp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FileStamp {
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

fn body_extension(body_type: BodyType) -> &'static str {
    match body_type {
        BodyType::Json => EXT_JSON,
        BodyType::Xml => EXT_XML,
        BodyType::Sparql => EXT_SPARQL,
        _ => EXT_TXT,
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

fn prepare_temp_file(file_name: &str, content: &str) -> Result<(PathBuf, String), String> {
    let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir_name = TEMP_DIR_TEMPLATE
        .replace("{pid}", &std::process::id().to_string())
        .replace("{id}", &id.to_string());
    let dir = std::env::temp_dir().join(dir_name);
    fs::create_dir_all(&dir).map_err(|err| format!("{MSG_EDITOR_PREPARE_FAILED}{err}"))?;
    let path = dir.join(file_name);
    let payload = editor_file_content(content);
    fs::write(&path, &payload).map_err(|err| format!("{MSG_EDITOR_PREPARE_FAILED}{err}"))?;
    Ok((path, payload))
}

fn send_open_editor(path: &Path, tx: &mpsc::UnboundedSender<Action>) {
    let _ = tx.send(Action::OpenCode {
        file: path.to_string_lossy().into_owned(),
        line: None,
        symbol: None,
        reload_git: false,
    });
}

fn notify(tx: &mpsc::UnboundedSender<Action>, message: impl Into<String>, is_error: bool) {
    let _ = tx.send(Action::Notify {
        message: message.into(),
        is_error,
    });
}

impl HttpModule {
    /// Edit the current request body in the external editor.
    pub(super) fn edit_body_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.sync_body_from_editor();
        let file_name = format!(
            "{BODY_FILE_PREFIX}.{}",
            body_extension(self.current.body_type)
        );
        let (path, baseline) = match prepare_temp_file(&file_name, &self.current.body) {
            Ok(prepared) => prepared,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        self.external_edit = Some(ExternalEditSession::new(
            ExternalEditKind::Body,
            path.clone(),
            baseline,
        ));
        send_open_editor(&path, tx);
    }

    /// Edit the current request's visible doc text in the external editor.
    pub(super) fn edit_doc_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let visible_docs = strip_doc_marker(&self.current.docs);
        let (path, baseline) = match prepare_temp_file(DOC_FILE_NAME, &visible_docs) {
            Ok(prepared) => prepared,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        self.external_edit = Some(ExternalEditSession::new(
            ExternalEditKind::Doc,
            path.clone(),
            baseline,
        ));
        send_open_editor(&path, tx);
    }

    /// Open the current request's backing `.yml` file in the external editor.
    /// Unsaved requests are written to the workspace first.
    pub(super) fn open_request_yml_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.sync_body_from_editor();
        let path = match self.workspace.write_request(&self.current) {
            Ok(path) => path,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        if !self
            .collections
            .iter()
            .any(|c| c.name == self.current.name && c.folder == self.current.folder)
        {
            self.collections.push(self.current.clone());
            self.clamp_sidebar_selection();
        }
        let baseline = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(err) => {
                notify(tx, format!("{MSG_YML_READ_FAILED}{err}"), true);
                return;
            }
        };
        self.external_edit = Some(ExternalEditSession::new(
            ExternalEditKind::RequestYml {
                folder: self.current.folder.clone(),
            },
            path.clone(),
            baseline,
        ));
        send_open_editor(&path, tx);
    }

    /// View the latest response body in the external editor through a
    /// temporary file; edits made there are never written back.
    pub(super) fn view_response_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(content) = self.response_content().map(str::to_string) else {
            notify(tx, MSG_NO_RESPONSE_VIEW, true);
            return;
        };
        let file_name = format!("{RESPONSE_FILE_PREFIX}.{}", self.response_extension());
        let path = match prepare_temp_file(&file_name, &content) {
            Ok((path, _)) => path,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        send_open_editor(&path, tx);
    }

    /// Poll the active external edit file; apply changes after the editor
    /// writes the file. Called from [`HttpModule::update`] on every `Tick`.
    pub(super) fn poll_external_edit(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(session) = self.external_edit.as_mut() else {
            return;
        };
        let stamp = file_stamp(&session.path);
        if stamp == session.stamp {
            return;
        }
        session.stamp = stamp;
        let path = session.path.clone();
        let Ok(raw) = fs::read_to_string(&path) else {
            return;
        };
        if raw == session.last_seen {
            return;
        }
        session.last_seen = raw.clone();
        let kind = session.kind.clone();
        match kind {
            ExternalEditKind::Body => self.apply_external_body(&raw, tx),
            ExternalEditKind::Doc => self.apply_external_doc(&raw, tx),
            ExternalEditKind::RequestYml { folder } => {
                self.apply_external_request_yml(&path, folder.as_deref(), &raw, tx);
            }
        }
    }

    fn apply_external_body(&mut self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let text = normalize_edited_text(raw);
        if text == self.current.body {
            return;
        }
        self.current.body = text;
        self.body_editor = Self::make_textarea(&self.current.body);
        notify(tx, MSG_BODY_UPDATED, false);
    }

    fn apply_external_doc(&mut self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let text = normalize_edited_text(raw);
        let previous = self.current.docs.clone();
        self.set_docs_text(&text);
        if self.current.docs != previous {
            notify(tx, MSG_DOC_UPDATED, false);
        }
    }

    fn apply_external_request_yml(
        &mut self,
        path: &Path,
        folder: Option<&str>,
        raw: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if !is_oc_request_file(raw) {
            notify(tx, format!("{MSG_YML_INVALID}{MSG_YML_NOT_REQUEST}"), true);
            return;
        }
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(REQUEST_YML_FALLBACK_STEM);
        let mut spec = match parse_oc_request_yml(raw, stem) {
            Ok(spec) => spec,
            Err(err) => {
                notify(tx, format!("{MSG_YML_INVALID}{err}"), true);
                return;
            }
        };
        let old_key = self
            .workspace
            .file_map
            .iter()
            .find(|(_, mapped)| mapped.as_path() == path)
            .map(|(key, _)| key.clone());
        let target_folder = old_key
            .as_ref()
            .and_then(|key| key.0.clone())
            .or_else(|| folder.map(str::to_string));
        spec.folder = target_folder.clone();
        let new_key = (target_folder, spec.name.clone());
        let was_current = match &old_key {
            Some(key) => self.current.folder == key.0 && self.current.name == key.1,
            None => self.current.folder == spec.folder && self.current.name == spec.name,
        };
        if let Some(old_key) = &old_key
            && old_key != &new_key
        {
            self.workspace.file_map.remove(old_key);
        }
        self.workspace.file_map.insert(new_key, path.to_path_buf());

        let existing_index = old_key
            .as_ref()
            .and_then(|key| {
                self.collections
                    .iter()
                    .position(|item| item.folder == key.0 && item.name == key.1)
            })
            .or_else(|| {
                self.collections
                    .iter()
                    .position(|item| item.folder == spec.folder && item.name == spec.name)
            });
        if let Some(index) = existing_index {
            self.collections[index] = spec.clone();
        } else {
            self.collections.push(spec.clone());
        }
        if was_current {
            self.load_request(spec.clone());
        }
        notify(tx, format!("{MSG_YML_RELOADED}{}", spec.name), false);
    }
}
