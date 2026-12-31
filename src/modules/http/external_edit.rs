//! External editor (`$EDITOR` / host Neovim) sessions for HTTP body, doc,
//! request `.yml` and response viewing.
//!
//! Body / doc edits are staged in temporary files and watched on `Tick`; YAML
//! edits happen in place on the real request file, and response viewing uses a
//! throwaway temp file.

use std::{fs, path::Path};

use tokio::sync::mpsc;

use crate::{action::Action, external_edit::ExternalEdit};

use super::{
    HttpModule,
    client::BodyType,
    code_link::strip_doc_marker,
    oc_yaml::{is_oc_request_file, parse_oc_request_yml},
};

const BODY_FILE_PREFIX: &str = "body";
const DOC_FILE_NAME: &str = "doc.md";
const RESPONSE_FILE_PREFIX: &str = "response";
const REQUEST_YML_FALLBACK_STEM: &str = "request";
const EXT_JSON: &str = "json";
const EXT_XML: &str = "xml";
const EXT_SPARQL: &str = "sparql";
const EXT_TXT: &str = "txt";
const MSG_NO_RESPONSE_VIEW: &str = "No response to view";
const MSG_BODY_UPDATED: &str = "Updated body from editor";
const MSG_DOC_UPDATED: &str = "Updated doc from editor";
const MSG_YML_INVALID: &str = "Invalid request yml: ";
const MSG_YML_NOT_REQUEST: &str = "not an OpenCollection request file";
const MSG_YML_READ_FAILED: &str = "Failed to read request yml: ";
const MSG_YML_RELOADED: &str = "Reloaded request from yml: ";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ExternalEditKind {
    Body,
    Doc,
    RequestYml { folder: Option<String> },
}

#[derive(Debug, Clone)]
pub(super) struct ExternalEditSession {
    pub(super) kind: ExternalEditKind,
    pub(super) edit: ExternalEdit,
}

impl ExternalEditSession {
    fn new(kind: ExternalEditKind, edit: ExternalEdit) -> Self {
        Self { kind, edit }
    }
}

fn body_extension(body_type: BodyType) -> &'static str {
    match body_type {
        BodyType::Json => EXT_JSON,
        BodyType::Xml => EXT_XML,
        BodyType::Sparql => EXT_SPARQL,
        _ => EXT_TXT,
    }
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
        let edit = match ExternalEdit::stage(&file_name, &self.current.body) {
            Ok(edit) => edit,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        edit.open(tx);
        self.external_edit = Some(ExternalEditSession::new(ExternalEditKind::Body, edit));
    }

    /// Edit the current request's visible doc text in the external editor.
    pub(super) fn edit_doc_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let visible_docs = strip_doc_marker(&self.current.docs);
        let edit = match ExternalEdit::stage(DOC_FILE_NAME, &visible_docs) {
            Ok(edit) => edit,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        edit.open(tx);
        self.external_edit = Some(ExternalEditSession::new(ExternalEditKind::Doc, edit));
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
        let edit = ExternalEdit::watch(path, baseline);
        edit.open(tx);
        self.external_edit = Some(ExternalEditSession::new(
            ExternalEditKind::RequestYml {
                folder: self.current.folder.clone(),
            },
            edit,
        ));
    }

    /// View the latest response body in the external editor through a
    /// temporary file; edits made there are never written back.
    pub(super) fn view_response_in_editor(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(content) = self.response_content().map(str::to_string) else {
            notify(tx, MSG_NO_RESPONSE_VIEW, true);
            return;
        };
        let file_name = format!("{RESPONSE_FILE_PREFIX}.{}", self.response_extension());
        if let Err(err) = ExternalEdit::open_once(&file_name, &content, tx) {
            notify(tx, err, true);
        }
    }

    /// Poll the active external edit file; apply changes after the editor
    /// writes the file. Called from [`HttpModule::update`] on every `Tick`.
    pub(super) fn poll_external_edit(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(session) = self.external_edit.as_mut() else {
            return;
        };
        let Some(text) = session.edit.poll() else {
            return;
        };
        let kind = session.kind.clone();
        let path = session.edit.path().to_path_buf();
        match kind {
            ExternalEditKind::Body => self.apply_external_body(&text, tx),
            ExternalEditKind::Doc => self.apply_external_doc(&text, tx),
            ExternalEditKind::RequestYml { folder } => {
                self.apply_external_request_yml(&path, folder.as_deref(), &text, tx);
            }
        }
    }

    fn apply_external_body(&mut self, text: &str, tx: &mpsc::UnboundedSender<Action>) {
        if text == self.current.body {
            return;
        }
        self.current.body = text.to_string();
        self.body_editor = Self::make_textarea(&self.current.body);
        notify(tx, MSG_BODY_UPDATED, false);
    }

    fn apply_external_doc(&mut self, text: &str, tx: &mpsc::UnboundedSender<Action>) {
        let previous = self.current.docs.clone();
        self.set_docs_text(text);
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
