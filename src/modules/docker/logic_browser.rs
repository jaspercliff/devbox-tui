use super::*;

impl DockerModule {
    pub(super) fn open_file_browser(
        &mut self,
        start_path: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(c) = self.selected_container().cloned() else {
            let _ = tx.send(Action::Notify {
                message: "Select a container first".to_string(),
                is_error: true,
            });
            return;
        };
        let path = match normalize_container_path(&start_path) {
            Ok(path) => path,
            Err(e) => {
                let _ = tx.send(Action::Notify {
                    message: e.to_string(),
                    is_error: true,
                });
                return;
            }
        };
        let request_id = self.file_browser_request + 1;
        self.file_browser_request = request_id;
        self.file_browser = Some(FileBrowserState {
            container_id: c.id.clone(),
            container_name: c.name.clone(),
            current_dir: path.clone(),
            entries: Vec::new(),
            selected: 0,
            marked: HashSet::new(),
            status: None,
            loading: true,
            dest_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            request_id,
        });
        self.modal = DockerModal::FileBrowser;
        self.load_file_browser_dir(path, tx);
    }

    pub(super) fn load_file_browser_dir(
        &mut self,
        path: String,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let path = match normalize_container_path(&path) {
            Ok(path) => path,
            Err(e) => {
                if let Some(browser) = &mut self.file_browser {
                    browser.loading = false;
                    browser.status = Some(e.to_string());
                }
                return;
            }
        };
        let Some(client) = self.client.clone() else {
            if let Some(browser) = &mut self.file_browser {
                browser.loading = false;
                browser.status = Some("Docker daemon not connected".to_string());
            }
            return;
        };
        let Some(browser) = &mut self.file_browser else {
            return;
        };
        browser.current_dir = path.clone();
        browser.entries.clear();
        browser.selected = 0;
        browser.status = None;
        browser.loading = true;
        let request_id = self.file_browser_request + 1;
        self.file_browser_request = request_id;
        browser.request_id = request_id;
        let container_id = browser.container_id.clone();
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = client
                .list_container_dir(&container_id, &path)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Action::Docker(DockerAction::FileListLoaded {
                request_id,
                result,
            }));
        });
    }

    pub(super) fn browser_move(&mut self, delta: isize) {
        if let Some(browser) = &mut self.file_browser {
            let len = browser.entries.len();
            if len == 0 {
                browser.selected = 0;
            } else {
                let current = browser.selected as isize;
                browser.selected = (current + delta).clamp(0, len as isize - 1) as usize;
            }
        }
    }

    pub(super) fn browser_enter(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(entry) = self.file_browser.as_ref().and_then(|b| b.selected_entry()) else {
            return;
        };
        if entry.is_dir {
            let path = entry.path.clone();
            self.load_file_browser_dir(path, tx);
        } else {
            self.browser_toggle_mark();
        }
    }

    pub(super) fn browser_parent(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(current) = self.file_browser.as_ref().map(|b| b.current_dir.clone()) else {
            return;
        };
        let parent = parent_container_path(&current);
        if parent != current {
            self.load_file_browser_dir(parent, tx);
        }
    }

    pub(super) fn browser_toggle_mark(&mut self) {
        if let Some(browser) = &mut self.file_browser
            && let Some(entry) = browser.selected_entry()
        {
            let path = entry.path.clone();
            if !browser.marked.insert(path.clone()) {
                browser.marked.remove(&path);
            }
        }
    }

    pub(super) fn browser_mark_all(&mut self) {
        if let Some(browser) = &mut self.file_browser {
            let all_marked = browser
                .entries
                .iter()
                .all(|e| browser.marked.contains(&e.path));
            if all_marked {
                for e in &browser.entries {
                    browser.marked.remove(&e.path);
                }
            } else {
                for e in &browser.entries {
                    browser.marked.insert(e.path.clone());
                }
            }
        }
    }

    pub(super) fn browser_start_copy(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(browser) = self.file_browser.as_ref() else {
            return;
        };
        let targets = browser.copy_targets();
        if targets.is_empty() {
            let _ = tx.send(Action::Notify {
                message: "No file selected".to_string(),
                is_error: true,
            });
            return;
        }
        self.copy_paths(targets, tx);
    }

    pub(super) fn copy_paths(&mut self, paths: Vec<String>, tx: &mpsc::UnboundedSender<Action>) {
        let Some(client) = self.client.clone() else {
            let _ = tx.send(Action::Notify {
                message: "Docker daemon not connected".to_string(),
                is_error: true,
            });
            return;
        };
        let Some(browser) = self.file_browser.as_ref() else {
            return;
        };
        let container_id = browser.container_id.clone();
        let container_name = browser.container_name.clone();
        let dest_dir = browser.dest_dir.clone();
        let label = if paths.len() == 1 {
            paths[0].clone()
        } else {
            format!("{} paths", paths.len())
        };
        let tx = tx.clone();
        let _ = tx.send(Action::Notify {
            message: format!("Copying {label} from {container_name}..."),
            is_error: false,
        });
        tokio::spawn(async move {
            match client
                .download_container_paths(&container_id, &paths, &dest_dir)
                .await
            {
                Ok(count) => {
                    let _ = tx.send(Action::Notify {
                        message: format!("Copied {count} file(s) to {}", dest_dir.display()),
                        is_error: false,
                    });
                }
                Err(e) => {
                    let _ = tx.send(Action::Notify {
                        message: format!("Copy failed: {e}"),
                        is_error: true,
                    });
                }
            }
        });
    }

    pub(super) fn close_file_browser(&mut self) {
        self.file_browser = None;
        self.modal = DockerModal::None;
    }
}
