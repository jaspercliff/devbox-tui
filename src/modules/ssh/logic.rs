use std::collections::{HashMap, HashSet};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::{
    action::{Action, SshAction},
    modules::utils::tools::copy_to_clipboard,
};

use super::client;
use super::constants::*;
use super::pty;
use super::state::{
    CollectionNameMode, CollectionRow, ManualHost, PortForward, SshCollection, SshDialog, SshFocus,
    SshHost, SshModule, SshOutput, SshSessionSnapshot, TransferDirection, TransferSide,
    TransferState, click_kind,
};
use super::transfer;

impl SshModule {
    pub fn new() -> Self {
        let hosts = client::load_hosts();
        let mut hosts_state = ratatui::widgets::TableState::default();
        hosts_state.select((!hosts.is_empty()).then_some(0));
        Self {
            hosts,
            hosts_state,
            filter: String::new(),
            filter_mode: false,
            focus: SshFocus::Hosts,
            dialog: SshDialog::None,
            output: None,
            output_scroll: 0,
            forwards: Vec::new(),
            forwards_state: ratatui::widgets::TableState::default(),
            recent_hosts: Vec::new(),
            next_forward_id: 0,
            collections: Vec::new(),
            host_notes: HashMap::new(),
            active_collection: None,
            collections_state: {
                let mut state = ratatui::widgets::TableState::default();
                state.select(Some(0));
                state
            },
            session: None,
            next_session_id: 0,
        }
    }

    pub fn restore_session(
        &mut self,
        selected: Option<&str>,
        recent: &[String],
        collections: &[SshCollection],
        notes: &HashMap<String, String>,
        active_collection: Option<&str>,
    ) {
        self.recent_hosts = recent
            .iter()
            .filter(|alias| client::is_valid_alias(alias))
            .take(MAX_RECENT_HOSTS)
            .cloned()
            .collect();
        self.collections = collections
            .iter()
            .filter(|c| validate_collection_name(&c.name).is_ok())
            .take(MAX_COLLECTIONS)
            .map(|c| SshCollection {
                name: c.name.clone(),
                hosts: c
                    .hosts
                    .iter()
                    .filter(|alias| client::is_valid_alias(alias))
                    .cloned()
                    .collect(),
                parent: c.parent.clone(),
            })
            .collect();
        let names: HashSet<String> = self.collections.iter().map(|c| c.name.clone()).collect();
        for idx in 0..self.collections.len() {
            let name = self.collections[idx].name.clone();
            let valid = self.collections[idx]
                .parent
                .as_ref()
                .is_some_and(|parent| names.contains(parent) && !self.is_descendant(parent, &name));
            if !valid {
                self.collections[idx].parent = None;
            }
        }
        self.host_notes = notes
            .iter()
            .filter(|(alias, _)| client::is_valid_alias(alias))
            .map(|(alias, note)| (alias.clone(), clean_note(note)))
            .filter(|(_, note)| !note.is_empty())
            .collect();
        self.active_collection = active_collection
            .filter(|name| self.collections.iter().any(|c| &c.name == name))
            .map(str::to_string);
        if let Some(active) = &self.active_collection {
            let row = self
                .collection_rows()
                .iter()
                .position(|r| &r.name == active)
                .unwrap_or(0);
            self.collections_state.select(Some(row));
        }
        if let Some(alias) = selected {
            self.select_host(alias);
        }
    }

    pub fn session_snapshot(&self) -> SshSessionSnapshot {
        SshSessionSnapshot {
            selected_host: self.selected_host().map(|h| h.alias.clone()),
            recent_hosts: self.recent_hosts.clone(),
            collections: self.collections.clone(),
            active_collection: self.active_collection.clone(),
            host_notes: self.host_notes.clone(),
        }
    }

    pub fn filtered_hosts(&self) -> Vec<&SshHost> {
        let allowed: Option<Vec<String>> = self
            .active_collection
            .as_ref()
            .map(|name| self.collection_hosts(name));
        let tokens: Vec<String> = self
            .filter
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        self.hosts
            .iter()
            .filter(|host| {
                if let Some(aliases) = &allowed
                    && !aliases.contains(&host.alias)
                {
                    return false;
                }
                if tokens.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {}",
                    host.alias,
                    host.display_target(),
                    host.source.label(),
                    self.host_notes
                        .get(&host.alias)
                        .map(String::as_str)
                        .unwrap_or_default()
                )
                .to_ascii_lowercase();
                tokens.iter().all(|t| hay.contains(t))
            })
            .collect()
    }

    pub fn selected_host(&self) -> Option<&SshHost> {
        let idx = self.hosts_state.selected()?;
        self.filtered_hosts().get(idx).copied()
    }

    pub fn select_host(&mut self, alias: &str) {
        let idx = self.filtered_hosts().iter().position(|h| h.alias == alias);
        self.hosts_state.select(idx);
    }

    pub fn move_host_selection(&mut self, delta: isize) {
        let len = self.filtered_hosts().len();
        if len == 0 {
            self.hosts_state.select(None);
            return;
        }
        let cur = self.hosts_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        self.hosts_state.select(Some(next));
    }

    pub fn move_forward_selection(&mut self, delta: isize) {
        let len = self.forwards.len();
        if len == 0 {
            self.forwards_state.select(None);
            return;
        }
        let cur = self.forwards_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        self.forwards_state.select(Some(next));
    }

    pub fn reload_hosts(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let selected = self.selected_host().map(|h| h.alias.clone());
        let hosts = client::load_hosts();
        self.hosts = hosts;
        self.hosts_state.select(None);
        if let Some(alias) = selected {
            self.select_host(&alias);
        }
        if self.hosts_state.selected().is_none() && !self.hosts.is_empty() {
            self.hosts_state.select(Some(0));
        }
        let _ = tx.send(Action::Notify {
            message: MSG_HOSTS_RELOADED.to_string(),
            is_error: false,
        });
    }

    pub fn add_manual_host(&mut self, host: ManualHost, tx: &mpsc::UnboundedSender<Action>) {
        let host = match client::normalize_manual_host(&host) {
            Some(host) => host,
            None => {
                notify(tx, MSG_INVALID_ALIAS.to_string(), true);
                return;
            }
        };
        if self
            .hosts
            .iter()
            .any(|existing| existing.alias == host.alias)
        {
            notify(tx, MSG_HOST_ALREADY_EXISTS.to_string(), true);
            return;
        }
        if self.hosts.len() >= MAX_HOSTS {
            notify(tx, MSG_HOST_LIMIT.to_string(), true);
            return;
        }
        let mut manual = client::load_manual_hosts();
        if manual.iter().any(|existing| existing.alias == host.alias) {
            notify(tx, MSG_HOST_ALREADY_EXISTS.to_string(), true);
            return;
        }
        manual.push(host.clone());
        if let Err(err) = client::save_manual_hosts(&manual) {
            notify(tx, err, true);
            return;
        }
        self.hosts = client::load_hosts();
        self.filter.clear();
        self.select_collection(0);
        self.select_host(&host.alias);
        notify(tx, format!("{MSG_HOST_ADDED}{}", host.alias), false);
    }

    fn record_recent(&mut self, alias: &str) {
        self.recent_hosts.retain(|a| a != alias);
        self.recent_hosts.insert(0, alias.to_string());
        self.recent_hosts.truncate(MAX_RECENT_HOSTS);
    }

    pub fn connect_interactive(&mut self, alias: &str, tx: &mpsc::UnboundedSender<Action>) {
        let alias = match client::validate_alias(alias) {
            Ok(alias) => alias,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        self.disconnect_terminal();
        self.record_recent(&alias);
        let session_id = self.next_session_id;
        self.next_session_id = self.next_session_id.wrapping_add(1);
        match pty::PtySession::spawn(
            session_id,
            alias.clone(),
            TERMINAL_DEFAULT_ROWS,
            TERMINAL_DEFAULT_COLS,
            tx,
        ) {
            Ok(session) => {
                self.session = Some(session);
                self.focus = SshFocus::Terminal;
                notify(tx, format!("{MSG_TERMINAL_CONNECTED}{alias}"), false);
            }
            Err(err) => notify(tx, err, true),
        }
    }

    pub fn disconnect_terminal(&mut self) {
        self.session = None;
    }

    pub fn move_collection_selection(&mut self, delta: isize) {
        let len = self.collection_rows().len();
        let cur = self.collections_state.selected().unwrap_or(0) as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        self.select_collection(next);
    }

    pub fn select_collection(&mut self, index: usize) {
        let rows = self.collection_rows();
        let clamped = index.min(rows.len().saturating_sub(1));
        self.collections_state.select(Some(clamped));
        self.active_collection = rows
            .get(clamped)
            .filter(|row| row.name != LABEL_ALL_COLLECTION)
            .map(|row| row.name.clone());
        self.filter.clear();
        self.hosts_state.select(Some(0));
    }

    pub fn collection_by_name(&self, name: &str) -> Option<&SshCollection> {
        self.collections.iter().find(|c| c.name == name)
    }

    fn collection_by_name_mut(&mut self, name: &str) -> Option<&mut SshCollection> {
        self.collections.iter_mut().find(|c| c.name == name)
    }

    /// Whether `candidate` is `ancestor` or lives anywhere below it in the tree.
    fn is_descendant(&self, candidate: &str, ancestor: &str) -> bool {
        let mut current = Some(candidate.to_string());
        let mut seen = HashSet::new();
        while let Some(name) = current {
            if name == ancestor {
                return true;
            }
            if !seen.insert(name.clone()) {
                return false;
            }
            current = self
                .collection_by_name(&name)
                .and_then(|collection| collection.parent.clone());
        }
        false
    }

    fn collection_host_count(&self, name: &str) -> usize {
        self.collection_hosts(name)
            .iter()
            .filter(|alias| self.hosts.iter().any(|host| &host.alias == *alias))
            .count()
    }

    /// All hosts belonging to `name` or any of its descendant collections.
    pub fn collection_hosts(&self, name: &str) -> Vec<String> {
        let mut subtree: Vec<String> = vec![name.to_string()];
        let mut seen: HashSet<String> = HashSet::from([name.to_string()]);
        let mut idx = 0;
        while idx < subtree.len() {
            let parent = subtree[idx].clone();
            for collection in &self.collections {
                if collection.parent.as_deref() == Some(parent.as_str())
                    && seen.insert(collection.name.clone())
                {
                    subtree.push(collection.name.clone());
                }
            }
            idx += 1;
        }
        let mut hosts = Vec::new();
        for member in subtree {
            if let Some(collection) = self.collection_by_name(&member) {
                for alias in &collection.hosts {
                    if !hosts.contains(alias) {
                        hosts.push(alias.clone());
                    }
                }
            }
        }
        hosts
    }

    pub fn create_collection(
        &mut self,
        name: &str,
        parent: Option<&str>,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let name = match validate_collection_name(name) {
            Ok(name) => name,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        if let Some(parent) = parent
            && self.collection_by_name(parent).is_none()
        {
            notify(tx, MSG_COLLECTION_PARENT_INVALID.to_string(), true);
            return;
        }
        if self.collection_by_name(&name).is_some() {
            notify(tx, MSG_COLLECTION_DUPLICATE.to_string(), true);
            return;
        }
        if self.collections.len() >= MAX_COLLECTIONS {
            notify(tx, MSG_COLLECTION_LIMIT.to_string(), true);
            return;
        }
        self.collections.push(SshCollection {
            name: name.clone(),
            hosts: Vec::new(),
            parent: parent.map(str::to_string),
        });
        let idx = self
            .collection_rows()
            .iter()
            .position(|row| row.name == name)
            .unwrap_or(0);
        self.select_collection(idx);
        notify(tx, format!("{MSG_COLLECTION_CREATED}{name}"), false);
    }

    pub fn rename_collection(&mut self, name: &str, tx: &mpsc::UnboundedSender<Action>) {
        let Some(old) = self.active_collection.clone() else {
            notify(tx, MSG_NO_COLLECTION_SELECTED.to_string(), true);
            return;
        };
        let new_name = match validate_collection_name(name) {
            Ok(name) => name,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        if new_name == old {
            return;
        }
        if self.collection_by_name(&new_name).is_some() {
            notify(tx, MSG_COLLECTION_DUPLICATE.to_string(), true);
            return;
        }
        if let Some(collection) = self.collection_by_name_mut(&old) {
            collection.name = new_name.clone();
        }
        for collection in &mut self.collections {
            if collection.parent.as_deref() == Some(old.as_str()) {
                collection.parent = Some(new_name.clone());
            }
        }
        let idx = self
            .collection_rows()
            .iter()
            .position(|row| row.name == new_name)
            .unwrap_or(0);
        self.select_collection(idx);
        notify(tx, format!("{MSG_COLLECTION_RENAMED}{new_name}"), false);
    }

    pub fn delete_collection(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(name) = self.active_collection.clone() else {
            notify(tx, MSG_COLLECTION_ALL_PROTECTED.to_string(), true);
            return;
        };
        if let Some(idx) = self.collections.iter().position(|c| c.name == name) {
            self.collections.remove(idx);
            for collection in &mut self.collections {
                if collection.parent.as_deref() == Some(name.as_str()) {
                    collection.parent = None;
                }
            }
            let next = idx.min(self.collection_rows().len().saturating_sub(1));
            self.select_collection(next);
            notify(tx, format!("{MSG_COLLECTION_DELETED}{name}"), false);
        }
    }

    /// Move a host into `collection_name`, removing it from every other collection.
    pub fn move_host_to_collection(
        &mut self,
        collection_name: &str,
        alias: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let Some(host) = self.hosts.iter().find(|h| h.alias == alias) else {
            notify(tx, MSG_COLLECTION_HOST_NOT_FOUND.to_string(), true);
            return;
        };
        let alias = host.alias.clone();
        let Some(collection) = self.collection_by_name(collection_name) else {
            notify(tx, MSG_COLLECTION_NOT_FOUND.to_string(), true);
            return;
        };
        if collection.hosts.contains(&alias) {
            notify(tx, MSG_COLLECTION_HOST_ADDED_ALREADY.to_string(), true);
            return;
        }
        for collection in &mut self.collections {
            collection.hosts.retain(|existing| existing != &alias);
        }
        if let Some(collection) = self.collection_by_name_mut(collection_name) {
            collection.hosts.push(alias);
        }
        self.hosts_state.select(Some(0));
        notify(
            tx,
            format!("{MSG_COLLECTION_ADDED}{collection_name}"),
            false,
        );
    }

    pub fn set_host_note(&mut self, alias: &str, note: &str, tx: &mpsc::UnboundedSender<Action>) {
        if !self.hosts.iter().any(|host| host.alias == alias) {
            notify(tx, MSG_COLLECTION_HOST_NOT_FOUND.to_string(), true);
            return;
        }
        let note = clean_note(note);
        if note.is_empty() {
            self.host_notes.remove(alias);
        } else {
            self.host_notes.insert(alias.to_string(), note);
        }
        notify(tx, format!("{MSG_HOST_NOTE_SAVED}{alias}"), false);
    }

    pub fn remove_host_from_collection(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(collection_name) = self.active_collection.clone() else {
            notify(tx, MSG_NO_COLLECTION_SELECTED.to_string(), true);
            return;
        };
        let Some(alias) = self.selected_host().map(|h| h.alias.clone()) else {
            notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
            return;
        };
        let Some(collection) = self.collection_by_name_mut(&collection_name) else {
            notify(tx, MSG_COLLECTION_NOT_FOUND.to_string(), true);
            return;
        };
        if let Some(idx) = collection.hosts.iter().position(|a| a == &alias) {
            collection.hosts.remove(idx);
            self.hosts_state.select(Some(0));
            notify(
                tx,
                format!("{MSG_COLLECTION_REMOVED}{collection_name}"),
                false,
            );
        } else {
            notify(tx, MSG_HOST_NOT_IN_COLLECTION.to_string(), true);
        }
    }

    pub fn open_transfer(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let alias = match self.selected_host() {
            Some(host) => host.alias.clone(),
            None => {
                notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                return;
            }
        };
        let alias = match client::validate_alias(&alias) {
            Ok(alias) => alias,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        self.record_recent(&alias);
        self.dialog = SshDialog::Transfer(Box::new(TransferState::new(
            alias.clone(),
            transfer::local_home(),
        )));
        transfer::spawn_remote_home(&alias, tx);
    }

    pub fn run_command(&mut self, alias: &str, command: &str, tx: &mpsc::UnboundedSender<Action>) {
        let alias = match client::validate_alias(alias) {
            Ok(alias) => alias,
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
                return;
            }
        };
        let command = match client::validate_command(command) {
            Ok(command) => command,
            Err(err) => {
                let _ = tx.send(Action::Notify {
                    message: err,
                    is_error: true,
                });
                return;
            }
        };
        self.record_recent(&alias);
        self.output = Some(SshOutput {
            alias: alias.clone(),
            command: command.clone(),
            text: MSG_COMMAND_RUNNING.to_string(),
            exit_code: None,
            is_error: false,
        });
        self.output_scroll = 0;
        let tx = tx.clone();
        tokio::spawn(async move {
            let result = client::run_remote_command(&alias, &command).await;
            let _ = tx.send(Action::Ssh(SshAction::CommandFinished(result)));
        });
    }

    pub fn start_forward(
        &mut self,
        alias: &str,
        local_port: u16,
        remote_host: &str,
        remote_port: u16,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let alias = match client::validate_alias(alias) {
            Ok(alias) => alias,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        let remote_host = match client::validate_remote_host(remote_host) {
            Ok(host) => host,
            Err(err) => {
                notify(tx, err, true);
                return;
            }
        };
        if self.forwards.len() >= MAX_FORWARDS {
            notify(tx, MSG_FORWARDS_FULL.to_string(), true);
            return;
        }
        if self.forwards.iter().any(|f| f.local_port == local_port) {
            notify(tx, MSG_DUPLICATE_FORWARD.to_string(), true);
            return;
        }
        self.record_recent(&alias);

        let id = self.next_forward_id;
        self.next_forward_id = self.next_forward_id.wrapping_add(1);
        let cancel = CancellationToken::new();
        let task_cancel = cancel.clone();
        let args = client::runtime_forward_args(&alias, local_port, &remote_host, remote_port);
        let tx = tx.clone();
        let forward_alias = alias.clone();
        let forward_host = remote_host.clone();

        tokio::spawn(async move {
            let mut cmd = tokio::process::Command::new(SSH_BIN);
            cmd.args(&args);
            match cmd.spawn() {
                Ok(mut child) => {
                    let _ = tx.send(Action::Ssh(SshAction::ForwardStarted {
                        forward: PortForward {
                            id,
                            alias: forward_alias.clone(),
                            local_port,
                            remote_host: forward_host.clone(),
                            remote_port,
                            cancel: task_cancel.clone(),
                        },
                    }));
                    tokio::select! {
                        _ = task_cancel.cancelled() => {
                            let _ = child.kill().await;
                        }
                        status = child.wait() => {
                            let detail = match status {
                                Ok(s) => s.to_string(),
                                Err(e) => e.to_string(),
                            };
                            let _ = tx.send(Action::Ssh(SshAction::ForwardEnded {
                                id,
                                message: format!("{MSG_FORWARD_ENDED}: {forward_alias} ({detail})"),
                            }));
                        }
                    }
                }
                Err(err) => {
                    let _ = tx.send(Action::Ssh(SshAction::ForwardStartFailed {
                        message: format!("{MSG_FORWARD_START_FAILED}: {err}"),
                    }));
                }
            }
        });
    }

    pub fn stop_forward(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let Some(idx) = self.forwards_state.selected()
            && let Some(forward) = self.forwards.get(idx)
        {
            forward.cancel.cancel();
            let message = format!(
                "{MSG_FORWARD_STOPPED}: {}:{}",
                LOCAL_FORWARD_BIND, forward.local_port
            );
            self.forwards.remove(idx);
            self.forwards_state.select(None);
            notify(tx, message, false);
        }
    }

    pub fn handle_update(&mut self, action: &Action, tx: &mpsc::UnboundedSender<Action>) {
        let Action::Ssh(ssh_action) = action else {
            return;
        };
        match ssh_action {
            SshAction::CommandFinished(result) => match result {
                Ok(output) => {
                    let message = if output.is_error {
                        format!(
                            "{MSG_COMMAND_FAILED}: {} ({})",
                            output.alias,
                            output.exit_code.unwrap_or(-1)
                        )
                    } else {
                        format!("{MSG_COMMAND_OK}: {}", output.alias)
                    };
                    self.output = Some(output.clone());
                    self.output_scroll = 0;
                    notify(tx, message, output.is_error);
                }
                Err(err) => notify(tx, err.clone(), true),
            },
            SshAction::ForwardStarted { forward } => {
                let message = format!(
                    "{MSG_FORWARD_STARTED}: {}:{} -> {}:{} ({})",
                    LOCAL_FORWARD_BIND,
                    forward.local_port,
                    forward.remote_host,
                    forward.remote_port,
                    forward.alias
                );
                let idx = self.forwards.len();
                self.forwards.push(forward.clone());
                self.forwards_state.select(Some(idx));
                notify(tx, message, false);
            }
            SshAction::ForwardStartFailed { message } => notify(tx, message.clone(), true),
            SshAction::ForwardEnded { id, message } => {
                if let Some(idx) = self.forwards.iter().position(|f| f.id == *id) {
                    self.forwards.remove(idx);
                    self.forwards_state.select(None);
                    notify(tx, message.clone(), true);
                }
            }
            SshAction::TransferOpened { alias, result } => {
                if let SshDialog::Transfer(ts) = &mut self.dialog
                    && ts.alias == *alias
                {
                    ts.remote_path = match result {
                        Ok(home) => home.clone(),
                        Err(err) => {
                            notify(tx, err.clone(), true);
                            ROOT_PATH.to_string()
                        }
                    };
                    ts.busy = false;
                    ts.load_dirs(tx);
                }
            }
            SshAction::TransferDirLoaded { seq, side, result } => {
                if let SshDialog::Transfer(ts) = &mut self.dialog
                    && ts.seq == *seq
                {
                    match result {
                        Ok(entries) => {
                            match side {
                                TransferSide::Local => {
                                    ts.local_entries = entries.clone();
                                    ts.local_cursor = 0;
                                }
                                TransferSide::Remote => {
                                    ts.remote_entries = entries.clone();
                                    ts.remote_cursor = 0;
                                }
                            }
                            ts.prune_selections();
                        }
                        Err(err) => notify(tx, err.clone(), true),
                    }
                }
            }
            SshAction::TransferProgress {
                transfer_id,
                progress,
            } => {
                if let SshDialog::Transfer(ts) = &mut self.dialog
                    && ts.transfer_id == *transfer_id
                {
                    ts.direction = progress.direction;
                    ts.progress = Some(progress.clone());
                }
            }
            SshAction::TransferFinished {
                transfer_id,
                result,
            } => {
                if let SshDialog::Transfer(ts) = &mut self.dialog
                    && ts.transfer_id == *transfer_id
                {
                    ts.busy = false;
                    match result {
                        Ok(message) => {
                            if let Some(progress) = &mut ts.progress {
                                progress.done = true;
                                progress.is_error = false;
                            }
                            notify(tx, message.clone(), false);
                        }
                        Err(err) => {
                            if let Some(progress) = &mut ts.progress {
                                progress.done = true;
                                progress.is_error = true;
                                progress.message = err.clone();
                            }
                            notify(tx, err.clone(), true);
                        }
                    }
                    ts.refresh(tx);
                }
            }
            SshAction::TerminalOutput {
                session_id,
                alias,
                bytes,
            } => {
                if self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.id == *session_id && s.alias == *alias)
                    && let Some(session) = &mut self.session
                {
                    session.apply_output(bytes);
                }
            }
            SshAction::TerminalExited {
                session_id,
                alias,
                message,
                is_error,
            } => {
                if self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.id == *session_id && s.alias == *alias)
                {
                    self.session = None;
                    notify(tx, message.clone(), *is_error);
                }
            }
        }
    }

    pub fn collection_rows(&self) -> Vec<CollectionRow> {
        let mut rows = Vec::with_capacity(self.collections.len() + 1);
        rows.push(CollectionRow {
            label: LABEL_ALL_COLLECTION.to_string(),
            name: LABEL_ALL_COLLECTION.to_string(),
            count: self.hosts.len(),
        });
        let known: HashSet<String> = self
            .collections
            .iter()
            .map(|collection| collection.name.clone())
            .collect();
        let roots: Vec<String> = self
            .collections
            .iter()
            .filter(|collection| {
                collection
                    .parent
                    .as_ref()
                    .is_none_or(|parent| !known.contains(parent))
            })
            .map(|collection| collection.name.clone())
            .collect();
        let mut visited = HashSet::new();
        for root in roots {
            self.append_collection_rows(&root, 0, &mut visited, &mut rows);
        }
        for collection in &self.collections {
            if visited.insert(collection.name.clone()) {
                rows.push(CollectionRow {
                    label: collection.name.clone(),
                    name: collection.name.clone(),
                    count: self.collection_host_count(&collection.name),
                });
            }
        }
        rows
    }

    fn append_collection_rows(
        &self,
        name: &str,
        depth: usize,
        visited: &mut HashSet<String>,
        rows: &mut Vec<CollectionRow>,
    ) {
        if !visited.insert(name.to_string()) {
            return;
        }
        let Some(collection) = self.collection_by_name(name) else {
            return;
        };
        let label = format!(
            "{}{}{}",
            COLLECTION_TREE_INDENT.repeat(depth),
            if depth > 0 {
                COLLECTION_TREE_BRANCH
            } else {
                LABEL_EMPTY
            },
            collection.name
        );
        rows.push(CollectionRow {
            label,
            name: collection.name.clone(),
            count: self.collection_host_count(name),
        });
        for child in &self.collections {
            if child.parent.as_deref() == Some(name) {
                self.append_collection_rows(&child.name, depth + 1, visited, rows);
            }
        }
    }

    pub(crate) fn handle_click_event(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        match kind {
            click_kind::COLLECTIONS => self.focus = SshFocus::Collections,
            click_kind::COLLECTION_ROW => {
                self.focus = SshFocus::Collections;
                let row = a as usize;
                if row < self.collection_rows().len() {
                    self.select_collection(row);
                    if double {
                        self.focus = SshFocus::Hosts;
                    }
                }
            }
            click_kind::HOSTS => self.focus = SshFocus::Hosts,
            click_kind::FORWARDS => self.focus = SshFocus::Forwards,
            click_kind::OUTPUT | click_kind::TERMINAL => self.focus = SshFocus::Terminal,
            click_kind::HOST_ROW => {
                self.focus = SshFocus::Hosts;
                let row = a as usize;
                if row < self.filtered_hosts().len() {
                    self.hosts_state.select(Some(row));
                    if double && let Some(host) = self.selected_host() {
                        let alias = host.alias.clone();
                        self.connect_interactive(&alias, tx);
                    }
                }
            }
            click_kind::FORWARD_ROW => {
                self.focus = SshFocus::Forwards;
                let row = a as usize;
                if row < self.forwards.len() {
                    self.forwards_state.select(Some(row));
                    if double {
                        self.stop_forward(tx);
                    }
                }
            }
            click_kind::BTN_CONNECT
            | click_kind::BTN_DISCONNECT
            | click_kind::BTN_COMMAND
            | click_kind::BTN_TRANSFER
            | click_kind::BTN_ADD_FORWARD
            | click_kind::BTN_RELOAD
            | click_kind::BTN_FILTER
            | click_kind::BTN_COPY
            | click_kind::BTN_ADD_HOST
            | click_kind::BTN_NEW_COLLECTION
            | click_kind::BTN_RENAME_COLLECTION
            | click_kind::BTN_DELETE_COLLECTION
            | click_kind::BTN_ADD_TO_COLLECTION
            | click_kind::BTN_REMOVE_FROM_COLLECTION
            | click_kind::BTN_NOTE
            | click_kind::BTN_STOP_FORWARD => self.handle_main_click(kind, tx),
            click_kind::DIALOG_CONFIRM
            | click_kind::DIALOG_CANCEL
            | click_kind::DIALOG_FIELD
            | click_kind::DIALOG_PARENT
            | click_kind::COLLECTION_PICK_ROW => self.handle_dialog_click(kind, a, tx),
            click_kind::TRANSFER_PANE
            | click_kind::TRANSFER_PATH
            | click_kind::TRANSFER_ROW
            | click_kind::TRANSFER_MARK
            | click_kind::TRANSFER_UPLOAD
            | click_kind::TRANSFER_DOWNLOAD
            | click_kind::TRANSFER_REFRESH
            | click_kind::TRANSFER_CLOSE
            | click_kind::TRANSFER_UP
            | click_kind::TRANSFER_APPLY_PATH => {
                self.handle_transfer_click(kind, a, b, double, tx);
            }
            _ => {}
        }
    }

    pub(crate) fn open_command_dialog(&mut self) {
        self.dialog = SshDialog::Command {
            buffer: String::new(),
        };
    }

    pub(crate) fn open_forward_dialog(&mut self) {
        self.dialog = SshDialog::Forward {
            local_port: DEFAULT_FORWARD_LOCAL_PORT.to_string(),
            remote_host: DEFAULT_FORWARD_REMOTE_HOST.to_string(),
            remote_port: DEFAULT_FORWARD_REMOTE_PORT.to_string(),
            field: DIALOG_FIELD_LOCAL,
        };
    }

    pub(crate) fn open_add_host_dialog(&mut self) {
        self.dialog = SshDialog::HostAdd {
            alias: String::new(),
            hostname: String::new(),
            user: String::new(),
            port: String::new(),
            identity_file: String::new(),
            field: DIALOG_HOST_FIELD_ALIAS,
        };
    }

    pub(crate) fn open_collection_name_dialog(&mut self, mode: CollectionNameMode) {
        let parent = if mode == CollectionNameMode::Create {
            self.selected_collection_row_name()
        } else {
            None
        };
        let buffer = if mode == CollectionNameMode::Rename {
            self.active_collection.clone().unwrap_or_default()
        } else {
            String::new()
        };
        self.dialog = SshDialog::CollectionName {
            mode,
            buffer,
            parent,
        };
    }

    pub(crate) fn open_host_note_dialog(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let Some(host) = self.selected_host() {
            let alias = host.alias.clone();
            let buffer = self.host_notes.get(&alias).cloned().unwrap_or_default();
            self.dialog = SshDialog::HostNote { alias, buffer };
        } else {
            notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
        }
    }

    /// Name of the collection row currently highlighted in the tree (`None` for `All`).
    fn selected_collection_row_name(&self) -> Option<String> {
        let index = self.collections_state.selected().unwrap_or(0);
        self.collection_rows()
            .get(index)
            .filter(|row| row.name != LABEL_ALL_COLLECTION)
            .map(|row| row.name.clone())
    }

    pub(crate) fn collection_pick_rows(&self) -> Vec<CollectionRow> {
        self.collection_rows().into_iter().skip(1).collect()
    }

    pub(crate) fn parent_options(&self) -> Vec<Option<String>> {
        let mut options = vec![None];
        options.extend(
            self.collection_rows()
                .into_iter()
                .skip(1)
                .map(|row| Some(row.name)),
        );
        options
    }

    pub(crate) fn open_collection_pick_dialog(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if self.collections.is_empty() {
            notify(tx, MSG_COLLECTION_NONE.to_string(), true);
        } else if let Some(host) = self.selected_host() {
            self.dialog = SshDialog::CollectionPick {
                alias: host.alias.clone(),
                cursor: 0,
            };
        } else {
            notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
        }
    }

    pub(crate) fn copy_selected_command(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        if let Some(host) = self.selected_host() {
            let command = host.command_preview();
            match copy_to_clipboard(&command) {
                Ok(()) => notify(tx, MSG_COPIED_COMMAND.to_string(), false),
                Err(err) => notify(tx, format!("{MSG_COPY_FAILED_PREFIX}{err}"), true),
            }
        }
    }

    pub(crate) fn cancel_dialog(&mut self) {
        if let SshDialog::Transfer(ts) = &mut self.dialog
            && ts.path_input.is_some()
        {
            ts.path_input = None;
            return;
        }
        self.dialog = SshDialog::None;
    }

    pub(crate) fn submit_dialog(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        match &self.dialog {
            SshDialog::None | SshDialog::Transfer(_) => {}
            SshDialog::Command { buffer } => {
                let input = buffer.trim().to_string();
                self.dialog = SshDialog::None;
                if input.is_empty() {
                    return;
                }
                let (alias, command) = match input.split_once(char::is_whitespace) {
                    Some((first, rest))
                        if client::is_valid_alias(first) && !rest.trim().is_empty() =>
                    {
                        (first.to_string(), rest.trim().to_string())
                    }
                    _ => match self.selected_host() {
                        Some(host) => (host.alias.clone(), input),
                        None => {
                            notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                            return;
                        }
                    },
                };
                self.run_command(&alias, &command, tx);
            }
            SshDialog::Forward {
                local_port,
                remote_host,
                remote_port,
                ..
            } => {
                let (local, host, remote) =
                    (local_port.clone(), remote_host.clone(), remote_port.clone());
                let parsed_local = client::parse_port(&local);
                let parsed_remote = client::parse_port(&remote);
                let valid_host = client::is_valid_remote_host(&host);
                if parsed_local.is_none() || parsed_remote.is_none() {
                    notify(tx, MSG_INVALID_PORT.to_string(), true);
                    return;
                }
                if !valid_host {
                    notify(tx, MSG_INVALID_REMOTE_HOST.to_string(), true);
                    return;
                }
                let Some(alias) = self.selected_host().map(|h| h.alias.clone()) else {
                    notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                    return;
                };
                self.dialog = SshDialog::None;
                self.start_forward(
                    &alias,
                    parsed_local.unwrap_or(MIN_PORT),
                    &host,
                    parsed_remote.unwrap_or(MIN_PORT),
                    tx,
                );
            }
            SshDialog::CollectionName {
                mode,
                buffer,
                parent,
            } => {
                let name = buffer.clone();
                let mode = *mode;
                let parent = parent.clone();
                self.dialog = SshDialog::None;
                match mode {
                    CollectionNameMode::Create => {
                        self.create_collection(&name, parent.as_deref(), tx);
                    }
                    CollectionNameMode::Rename => self.rename_collection(&name, tx),
                }
            }
            SshDialog::CollectionPick { alias, cursor } => {
                let alias = alias.clone();
                let cursor = *cursor;
                if let Some(collection) = self.collection_pick_rows().get(cursor) {
                    let name = collection.name.clone();
                    self.dialog = SshDialog::None;
                    self.move_host_to_collection(&name, &alias, tx);
                } else {
                    self.dialog = SshDialog::None;
                    notify(tx, MSG_COLLECTION_NO_HOSTS.to_string(), true);
                }
            }
            SshDialog::HostNote { alias, buffer } => {
                let alias = alias.clone();
                let note = buffer.clone();
                self.dialog = SshDialog::None;
                self.set_host_note(&alias, &note, tx);
            }
            SshDialog::HostAdd {
                alias,
                hostname,
                user,
                port,
                identity_file,
                ..
            } => {
                let (alias, hostname, user, port, identity_file) = (
                    alias.clone(),
                    hostname.clone(),
                    user.clone(),
                    port.clone(),
                    identity_file.clone(),
                );
                let alias = match client::validate_alias(&alias) {
                    Ok(alias) => alias,
                    Err(err) => {
                        notify(tx, err, true);
                        return;
                    }
                };
                let hostname = match client::validate_remote_host(&hostname) {
                    Ok(hostname) => hostname,
                    Err(err) => {
                        notify(tx, err, true);
                        return;
                    }
                };
                let user = match client::validate_username(&user) {
                    Ok(user) => user,
                    Err(err) => {
                        notify(tx, err, true);
                        return;
                    }
                };
                let port = if port.trim().is_empty() {
                    None
                } else {
                    match client::parse_port(&port) {
                        Some(port) => Some(port),
                        None => {
                            notify(tx, MSG_INVALID_PORT.to_string(), true);
                            return;
                        }
                    }
                };
                let identity_file = match client::validate_identity_file(&identity_file) {
                    Ok(path) => path,
                    Err(err) => {
                        notify(tx, err, true);
                        return;
                    }
                };
                if self.hosts.iter().any(|host| host.alias == alias) {
                    notify(tx, MSG_HOST_ALREADY_EXISTS.to_string(), true);
                    return;
                }
                if self.hosts.len() >= MAX_HOSTS {
                    notify(tx, MSG_HOST_LIMIT.to_string(), true);
                    return;
                }
                self.dialog = SshDialog::None;
                self.add_manual_host(
                    ManualHost {
                        alias,
                        hostname,
                        user,
                        port,
                        identity_file,
                    },
                    tx,
                );
            }
        }
    }

    fn handle_main_click(&mut self, kind: u16, tx: &mpsc::UnboundedSender<Action>) {
        match kind {
            click_kind::BTN_CONNECT => {
                if let Some(host) = self.selected_host() {
                    let alias = host.alias.clone();
                    self.connect_interactive(&alias, tx);
                } else {
                    notify(tx, MSG_NO_HOST_SELECTED.to_string(), true);
                }
            }
            click_kind::BTN_DISCONNECT => {
                self.disconnect_terminal();
                notify(tx, MSG_TERMINAL_DISCONNECTED.to_string(), false);
            }
            click_kind::BTN_COMMAND => self.open_command_dialog(),
            click_kind::BTN_TRANSFER => {
                if self.session.is_some() {
                    self.disconnect_terminal();
                }
                self.open_transfer(tx);
            }
            click_kind::BTN_ADD_FORWARD => self.open_forward_dialog(),
            click_kind::BTN_RELOAD => self.reload_hosts(tx),
            click_kind::BTN_FILTER => self.filter_mode = true,
            click_kind::BTN_COPY => self.copy_selected_command(tx),
            click_kind::BTN_ADD_HOST => self.open_add_host_dialog(),
            click_kind::BTN_NEW_COLLECTION => {
                self.open_collection_name_dialog(CollectionNameMode::Create);
            }
            click_kind::BTN_RENAME_COLLECTION => {
                if self.active_collection.is_some() {
                    self.open_collection_name_dialog(CollectionNameMode::Rename);
                } else {
                    notify(tx, MSG_NO_COLLECTION_SELECTED.to_string(), true);
                }
            }
            click_kind::BTN_DELETE_COLLECTION => self.delete_collection(tx),
            click_kind::BTN_ADD_TO_COLLECTION => self.open_collection_pick_dialog(tx),
            click_kind::BTN_REMOVE_FROM_COLLECTION => self.remove_host_from_collection(tx),
            click_kind::BTN_NOTE => self.open_host_note_dialog(tx),
            click_kind::BTN_STOP_FORWARD => self.stop_forward(tx),
            _ => {}
        }
    }

    fn handle_dialog_click(&mut self, kind: u16, a: u16, tx: &mpsc::UnboundedSender<Action>) {
        let parent_options = self.parent_options();
        match kind {
            click_kind::DIALOG_CONFIRM => self.submit_dialog(tx),
            click_kind::DIALOG_CANCEL => self.cancel_dialog(),
            click_kind::DIALOG_FIELD => match &mut self.dialog {
                SshDialog::Forward { field, .. } => {
                    *field = a.min(DIALOG_FIELD_COUNT as u16 - 1) as u8;
                }
                SshDialog::HostAdd { field, .. } => {
                    *field = a.min(DIALOG_HOST_FIELD_COUNT as u16 - 1) as u8;
                }
                _ => {}
            },
            click_kind::DIALOG_PARENT => {
                if let SshDialog::CollectionName { parent, .. } = &mut self.dialog {
                    let current = parent_options
                        .iter()
                        .position(|item| item.as_deref() == parent.as_deref())
                        .unwrap_or(0);
                    *parent = parent_options[(current + 1) % parent_options.len()].clone();
                }
            }
            click_kind::COLLECTION_PICK_ROW => {
                let SshDialog::CollectionPick { alias, .. } = &self.dialog else {
                    return;
                };
                let alias = alias.clone();
                if let Some(collection) = self.collection_pick_rows().get(a as usize) {
                    let name = collection.name.clone();
                    self.dialog = SshDialog::None;
                    self.move_host_to_collection(&name, &alias, tx);
                }
            }
            _ => {}
        }
    }

    fn handle_transfer_click(
        &mut self,
        kind: u16,
        a: u16,
        b: u16,
        double: bool,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let SshDialog::Transfer(ts) = &mut self.dialog else {
            return;
        };
        if ts.path_input.is_some() {
            match kind {
                click_kind::TRANSFER_APPLY_PATH => ts.apply_path_input(tx),
                click_kind::DIALOG_CANCEL => ts.path_input = None,
                _ => {}
            }
            return;
        }
        if ts.busy
            && !matches!(
                kind,
                click_kind::TRANSFER_CLOSE | click_kind::TRANSFER_REFRESH
            )
        {
            return;
        }
        let side = match b {
            TRANSFER_SIDE_LOCAL => TransferSide::Local,
            _ => TransferSide::Remote,
        };
        match kind {
            click_kind::TRANSFER_PANE => ts.side = side,
            click_kind::TRANSFER_PATH => {
                ts.side = side;
                let current = ts.path(side).to_string();
                ts.path_input = Some(current);
            }
            click_kind::TRANSFER_ROW => {
                ts.side = side;
                let row = a as usize;
                if row >= ts.entries(side).len() {
                    return;
                }
                ts.move_cursor(side, row as isize - ts.cursor(side) as isize);
                let Some(entry) = ts.entries(side).get(row).cloned() else {
                    return;
                };
                if double {
                    if entry.is_dir {
                        ts.navigate(side, &entry.name, tx);
                    } else {
                        ts.toggle_selection(side);
                    }
                } else if entry.name == PARENT_ENTRY_NAME {
                    ts.go_parent(side, tx);
                }
            }
            click_kind::TRANSFER_MARK => {
                ts.side = side;
                let row = a as usize;
                if row >= ts.entries(side).len() {
                    return;
                }
                ts.move_cursor(side, row as isize - ts.cursor(side) as isize);
                ts.toggle_selection(side);
            }
            click_kind::TRANSFER_UPLOAD => ts.start_transfer(TransferDirection::Upload, tx),
            click_kind::TRANSFER_DOWNLOAD => ts.start_transfer(TransferDirection::Download, tx),
            click_kind::TRANSFER_REFRESH => ts.refresh(tx),
            click_kind::TRANSFER_CLOSE => self.dialog = SshDialog::None,
            click_kind::TRANSFER_UP => ts.go_parent(ts.side, tx),
            _ => {}
        }
    }
}

pub fn validate_collection_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(MSG_COLLECTION_NAME_EMPTY.to_string());
    }
    if trimmed.len() > MAX_COLLECTION_NAME_LEN {
        return Err(MSG_COLLECTION_NAME_TOO_LONG.to_string());
    }
    if trimmed == LABEL_ALL_COLLECTION {
        return Err(MSG_COLLECTION_ALL_PROTECTED.to_string());
    }
    if trimmed.chars().any(char::is_control) {
        return Err(MSG_COLLECTION_NAME_INVALID.to_string());
    }
    Ok(trimmed.to_string())
}

fn clean_note(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_HOST_NOTE_LEN)
        .collect()
}

fn notify(tx: &mpsc::UnboundedSender<Action>, message: String, is_error: bool) {
    let _ = tx.send(Action::Notify { message, is_error });
}
