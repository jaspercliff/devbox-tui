use super::*;

impl HttpModule {
    pub(super) fn import_path(&mut self, path: &str, tx: &mpsc::UnboundedSender<Action>) {
        if path.trim_start().starts_with("curl ") {
            match crate::modules::http::export::parse_curl(path) {
                Ok(spec) => {
                    self.load_request(spec);
                    let _ = tx.send(Action::Notify {
                        message: "Imported cURL into editor".to_string(),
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
            return;
        }

        let bundle = match import_from_path(path) {
            Ok(bundle) => bundle,
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
                return;
            }
        };

        let target = self.selected_folder();
        let mut bundle = bundle;
        for item in &mut bundle.requests {
            if item.folder.is_none() {
                item.folder = target.clone();
            }
        }

        let mut conflicts = Vec::new();
        for (incoming_idx, item) in bundle.requests.iter().enumerate() {
            if let Some(existing_idx) = self
                .collections
                .iter()
                .position(|c| c.name == item.name && c.folder == item.folder)
            {
                conflicts.push(ImportConflictEntry {
                    existing_idx,
                    incoming_idx,
                    resolution: None,
                });
            }
        }

        if conflicts.is_empty() {
            self.apply_import(&bundle, &[], tx);
        } else {
            self.pending_import = Some(PendingImport {
                bundle,
                conflicts,
                selected: 0,
            });
            self.input_mode = InputMode::ImportConflict;
        }
    }

    /// Merge imported environments into the persisted environment list.
    pub(super) fn merge_imported_environments(&mut self, envs: Vec<HttpEnvironment>) -> usize {
        let mut added = 0usize;
        for env in envs {
            if let Some(existing) = self
                .environments
                .iter_mut()
                .find(|e| e.name.eq_ignore_ascii_case(&env.name))
            {
                for kv in env.vars {
                    if let Some(found) = existing.vars.iter_mut().find(|v| v.key == kv.key) {
                        found.value = kv.value;
                        found.enabled = kv.enabled;
                    } else {
                        existing.vars.push(kv);
                    }
                }
            } else {
                self.environments.push(env);
                if self.active_env.is_none() {
                    self.active_env = Some(self.environments.len() - 1);
                    save_active_env(self.active_env);
                }
                added += 1;
            }
        }
        if added > 0 {
            save_environments(&self.environments);
        }
        added
    }

    pub(super) fn apply_import(
        &mut self,
        bundle: &ImportBundle,
        conflicts: &[ImportConflictEntry],
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let folders_before = self.all_folder_paths().len();
        for f in &bundle.folders {
            self.ensure_folder(f);
        }
        let conflict_for = |incoming_idx: usize| -> Option<ConflictResolution> {
            conflicts
                .iter()
                .find(|c| c.incoming_idx == incoming_idx)
                .and_then(|c| c.resolution)
        };

        let mut first: Option<HttpRequestSpec> = None;
        let mut imported = 0usize;
        let mut overwritten = 0usize;
        let mut skipped = 0usize;

        for (incoming_idx, item) in bundle.requests.iter().enumerate() {
            let mut item = item.clone();
            if let Some(folder) = &item.folder {
                self.ensure_folder(folder);
            }
            let resolution = conflict_for(incoming_idx);
            if resolution == Some(ConflictResolution::Skip) {
                skipped += 1;
                continue;
            }
            if resolution == Some(ConflictResolution::Overwrite)
                && let Some(idx) = self
                    .collections
                    .iter()
                    .position(|c| c.name == item.name && c.folder == item.folder)
            {
                self.collections[idx] = item.clone();
                overwritten += 1;
            } else {
                if resolution == Some(ConflictResolution::KeepBoth) {
                    let mut suffix = 2usize;
                    let mut candidate = format!("{} (imported)", item.name);
                    while self
                        .collections
                        .iter()
                        .any(|c| c.name == candidate && c.folder == item.folder)
                    {
                        candidate = format!("{} (imported {suffix})", item.name);
                        suffix += 1;
                    }
                    item.name = candidate;
                }
                self.collections.push(item.clone());
                imported += 1;
            }
            if first.is_none() {
                first = Some(item);
            }
        }

        let folders_after = self.all_folder_paths().len();
        let new_envs = self.merge_imported_environments(bundle.environments.clone());
        save_collections(&self.collections);
        save_folders(&self.folders);
        self.pending_import = None;
        self.clamp_sidebar_selection();

        if let Some(first) = first {
            self.load_request(first.clone());
            if let Some(folder) = &first.folder {
                self.expand_folder(folder);
            }
            if let Some(idx) = self
                .collections
                .iter()
                .position(|c| c.name == first.name && c.folder == first.folder)
            {
                self.select_collection_item(idx);
            }
        }

        let new_folders = folders_after.saturating_sub(folders_before);
        let mut message = format!("Imported {imported} request(s)");
        if overwritten > 0 {
            message.push_str(&format!(", overwrote {overwritten}"));
        }
        if skipped > 0 {
            message.push_str(&format!(", skipped {skipped}"));
        }
        if new_folders > 0 {
            message.push_str(&format!(", {new_folders} folder(s)"));
        }
        if new_envs > 0 {
            message.push_str(&format!(", {new_envs} environment(s)"));
        }
        let _ = tx.send(Action::Notify {
            message,
            is_error: false,
        });
    }

    pub(super) fn suggested_response_filename(&self) -> String {
        let name: String = self
            .current
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let base = name.trim_matches('_');
        let base = if base.is_empty() { "response" } else { base };
        let content_type = self
            .response
            .as_ref()
            .and_then(|r| {
                r.headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            })
            .map(|(_, v)| v.to_lowercase())
            .unwrap_or_default();
        let ext = if content_type.contains("json") {
            "json"
        } else if content_type.contains("xml") {
            "xml"
        } else if content_type.contains("html") {
            "html"
        } else if content_type.contains("image/png") {
            "png"
        } else if content_type.contains("image/jpeg") {
            "jpg"
        } else {
            "txt"
        };
        format!("{base}.{ext}")
    }

    pub(super) fn save_response_to_file(&self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(resp) = &self.response else {
            let _ = tx.send(Action::Notify {
                message: "No response to save".to_string(),
                is_error: true,
            });
            return;
        };
        let path = raw.trim();
        if path.is_empty() {
            return;
        }
        let expanded = if let Some(rest) = path.strip_prefix("~/")
            && let Some(home) = std::env::var_os("HOME")
        {
            std::path::PathBuf::from(home).join(rest)
        } else {
            std::path::PathBuf::from(path)
        };
        match std::fs::write(&expanded, &resp.raw_bytes) {
            Ok(()) => {
                let _ = tx.send(Action::Notify {
                    message: format!(
                        "Saved response to {} ({} bytes)",
                        expanded.display(),
                        resp.size_bytes
                    ),
                    is_error: false,
                });
            }
            Err(e) => {
                let _ = tx.send(Action::Notify {
                    message: format!("Write failed: {e}"),
                    is_error: true,
                });
            }
        }
    }

    pub(super) fn export_to_file(&self, format: ExportFormat, tx: &mpsc::UnboundedSender<Action>) {
        let content = render_export(&self.current, format);
        let safe_name: String = self
            .current
            .name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let base = safe_name.trim_matches('_');
        let base = if base.is_empty() { "request" } else { base };
        let filename = format!("{base}.{}", format.default_extension());
        match std::fs::write(&filename, content) {
            Ok(()) => {
                let _ = tx.send(Action::Notify {
                    message: format!("Exported to {filename}"),
                    is_error: false,
                });
            }
            Err(e) => {
                let _ = tx.send(Action::Notify {
                    message: format!("Write failed: {e}"),
                    is_error: true,
                });
            }
        }
    }
}
