use std::{path::Path, process::Stdio};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::mpsc,
    task::spawn_blocking,
};

use crate::action::{Action, SshAction};

use super::client;
use super::constants::*;
use super::state::{
    TransferDirection, TransferEntry, TransferProgress, TransferSide, TransferState,
};

const TRANSFER_CHUNK_SIZE: usize = 64 * 1024;

pub(crate) fn notify(tx: &mpsc::UnboundedSender<Action>, message: String, is_error: bool) {
    let _ = tx.send(Action::Notify { message, is_error });
}

pub fn local_home() -> String {
    std::env::var(HOME_ENV)
        .ok()
        .filter(|home| is_valid_path(home))
        .unwrap_or_else(|| ROOT_PATH.to_string())
}

pub fn is_valid_path(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= PATH_MAX_LEN
        && raw.starts_with(PATH_SEPARATOR)
        && !raw.chars().any(char::is_control)
}

pub fn is_valid_entry_name(raw: &str) -> bool {
    !raw.is_empty()
        && raw != "."
        && raw != PARENT_ENTRY_NAME
        && raw.len() <= ENTRY_NAME_MAX_LEN
        && !raw.contains(PATH_SEPARATOR)
        && !raw.chars().any(char::is_control)
}

/// Quote a path for a POSIX remote shell without allowing command injection.
pub fn shell_quote(raw: &str) -> String {
    format!(
        "{SHELL_QUOTE}{}{SHELL_QUOTE}",
        raw.replace(SHELL_QUOTE, SHELL_QUOTE_ESCAPED)
    )
}

pub fn join_path(base: &str, name: &str) -> Option<String> {
    if !is_valid_path(base) || !is_valid_entry_name(name) {
        return None;
    }
    let joined = if base == ROOT_PATH {
        format!("{PATH_SEPARATOR}{name}")
    } else {
        format!("{base}{PATH_SEPARATOR}{name}")
    };
    is_valid_path(&joined).then_some(joined)
}

pub fn parent_path(path: &str) -> String {
    match path.rsplit_once(PATH_SEPARATOR) {
        Some((parent, _)) if !parent.is_empty() => parent.to_string(),
        _ => ROOT_PATH.to_string(),
    }
}

pub fn format_bytes(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes else {
        return LABEL_BYTES_UNKNOWN.to_string();
    };
    if bytes < BYTES_PER_KB {
        format!("{bytes} {UNIT_B}")
    } else if bytes < BYTES_PER_MB {
        format!("{} {UNIT_KB}", bytes / BYTES_PER_KB)
    } else if bytes < BYTES_PER_GB {
        format!("{} {UNIT_MB}", bytes / BYTES_PER_MB)
    } else {
        format!("{} {UNIT_GB}", bytes / BYTES_PER_GB)
    }
}

/// Parse `ls -lA` output into file entries, preserving spaces in filenames.
pub fn parse_ls_la(text: &str) -> Vec<TransferEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        if line.starts_with(LS_TOTAL_PREFIX) {
            continue;
        }
        let Some(offsets) = field_offsets(line) else {
            continue;
        };
        let perms = &line[offsets[0]..];
        let size_token = line[offsets[LS_SIZE_FIELD]..]
            .split_whitespace()
            .next()
            .unwrap_or_default();
        let size = size_token.parse::<u64>().ok();
        let mut name = line[offsets[LS_NAME_FIELD]..].trim_end();
        if perms.starts_with(LS_PERMS_LINK_FLAG)
            && let Some((link, _)) = name.split_once(LS_SYMLINK_ARROW)
        {
            name = link.trim_end();
        }
        if !is_valid_entry_name(name) {
            continue;
        }
        entries.push(TransferEntry {
            name: name.to_string(),
            is_dir: perms.starts_with(LS_PERMS_DIR_FLAG),
            size,
        });
    }
    sort_entries(&mut entries);
    entries
}

/// Byte offsets of the first `LS_FIELD_COUNT` whitespace-separated fields,
/// preserving any spaces inside the final (filename) field.
fn field_offsets(line: &str) -> Option<Vec<usize>> {
    let mut offsets = Vec::with_capacity(LS_FIELD_COUNT);
    let mut in_word = false;
    for (idx, c) in line.char_indices() {
        if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            offsets.push(idx);
            in_word = true;
            if offsets.len() == LS_FIELD_COUNT {
                return Some(offsets);
            }
        }
    }
    None
}

pub fn list_local(path: &str) -> Result<Vec<TransferEntry>, String> {
    let dir = Path::new(path);
    let read_dir =
        std::fs::read_dir(dir).map_err(|e| format!("{MSG_TRANSFER_DIR_FAILED}: {path} ({e})"))?;
    let mut entries = Vec::new();
    for item in read_dir {
        let item = match item {
            Ok(item) => item,
            Err(e) => return Err(format!("{MSG_TRANSFER_DIR_FAILED}: {path} ({e})")),
        };
        let name = item.file_name().to_string_lossy().into_owned();
        if !is_valid_entry_name(&name) {
            continue;
        }
        let file_type = match item.file_type() {
            Ok(ft) => ft,
            Err(e) => return Err(format!("{MSG_TRANSFER_DIR_FAILED}: {path} ({e})")),
        };
        let size = if file_type.is_dir() {
            None
        } else {
            item.metadata().ok().map(|meta| meta.len())
        };
        entries.push(TransferEntry {
            name,
            is_dir: file_type.is_dir(),
            size,
        });
        if entries.len() >= MAX_TRANSFER_ENTRIES {
            break;
        }
    }
    sort_entries(&mut entries);
    Ok(entries)
}

fn sort_entries(entries: &mut [TransferEntry]) {
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
            .then_with(|| a.name.cmp(&b.name))
    });
}

fn with_parent(entries: Vec<TransferEntry>) -> Vec<TransferEntry> {
    let mut result = Vec::with_capacity(entries.len() + 1);
    result.push(TransferEntry {
        name: PARENT_ENTRY_NAME.to_string(),
        is_dir: true,
        size: None,
    });
    result.extend(entries);
    result
}

pub fn build_transfer_args(alias: &str, remote_cmd: &str) -> Vec<String> {
    vec![
        SSH_FLAG_NO_TTY.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_BATCH_MODE.to_string(),
        SSH_FLAG_OPTION.to_string(),
        SSH_OPTION_CONNECT_TIMEOUT.to_string(),
        alias.to_string(),
        remote_cmd.to_string(),
    ]
}

pub fn spawn_remote_home(alias: &str, tx: &mpsc::UnboundedSender<Action>) {
    let alias = match client::validate_alias(alias) {
        Ok(alias) => alias,
        Err(err) => {
            let _ = tx.send(Action::Ssh(SshAction::TransferOpened {
                alias: alias.to_string(),
                result: Err(err),
            }));
            return;
        }
    };
    let tx = tx.clone();
    tokio::spawn(async move {
        let result = async {
            let output = Command::new(SSH_BIN)
                .args(client::build_command_args(&alias, REMOTE_PWD_CMD))
                .output()
                .await
                .map_err(|e| format!("{MSG_SSH_TRANSFER_NOT_FOUND}: {e}"))?;
            if !output.status.success() {
                return Err(format!(
                    "{MSG_REMOTE_HOME_FAILED}: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            let home = String::from_utf8_lossy(&output.stdout).trim().to_string();
            is_valid_path(&home)
                .then_some(home)
                .ok_or_else(|| MSG_REMOTE_HOME_FAILED.to_string())
        }
        .await;
        let _ = tx.send(Action::Ssh(SshAction::TransferOpened { alias, result }));
    });
}

pub fn spawn_dir_load(
    side: TransferSide,
    alias: &str,
    path: &str,
    seq: u64,
    tx: &mpsc::UnboundedSender<Action>,
) {
    let tx = tx.clone();
    let alias = alias.to_string();
    let path = path.to_string();
    match side {
        TransferSide::Local => {
            tokio::spawn(async move {
                let result = spawn_blocking(move || list_local(&path))
                    .await
                    .map_err(|e| format!("{MSG_TRANSFER_DIR_FAILED}: {e}"))
                    .and_then(|res| res.map(with_parent));
                let _ = tx.send(Action::Ssh(SshAction::TransferDirLoaded {
                    seq,
                    side,
                    result,
                }));
            });
        }
        TransferSide::Remote => {
            tokio::spawn(async move {
                let result = async {
                    let cmd = format!("cd {} && {REMOTE_LIST_CMD}", shell_quote(&path));
                    let output = Command::new(SSH_BIN)
                        .args(client::build_command_args(&alias, &cmd))
                        .output()
                        .await
                        .map_err(|e| format!("{MSG_SSH_TRANSFER_NOT_FOUND}: {e}"))?;
                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                        return Err(if stderr.is_empty() {
                            format!("{MSG_TRANSFER_DIR_FAILED}: {path}")
                        } else {
                            format!("{MSG_TRANSFER_DIR_FAILED}: {stderr}")
                        });
                    }
                    let text = String::from_utf8_lossy(&output.stdout);
                    let mut entries = parse_ls_la(&text);
                    entries.truncate(MAX_TRANSFER_ENTRIES);
                    Ok(with_parent(entries))
                }
                .await;
                let _ = tx.send(Action::Ssh(SshAction::TransferDirLoaded {
                    seq,
                    side,
                    result,
                }));
            });
        }
    }
}

impl TransferState {
    pub fn load_dirs(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.seq = self.seq.wrapping_add(1);
        spawn_dir_load(
            TransferSide::Local,
            &self.alias,
            &self.local_path,
            self.seq,
            tx,
        );
        if is_valid_path(&self.remote_path) {
            spawn_dir_load(
                TransferSide::Remote,
                &self.alias,
                &self.remote_path,
                self.seq,
                tx,
            );
        }
    }

    pub fn navigate(&mut self, side: TransferSide, name: &str, tx: &mpsc::UnboundedSender<Action>) {
        let next_path = if name == PARENT_ENTRY_NAME {
            parent_path(self.path(side))
        } else if let Some(joined) = join_path(self.path(side), name) {
            joined
        } else {
            notify(tx, MSG_INVALID_PATH.to_string(), true);
            return;
        };
        match side {
            TransferSide::Local => {
                self.local_path = next_path;
                self.local_cursor = 0;
                self.local_selected.clear();
            }
            TransferSide::Remote => {
                self.remote_path = next_path;
                self.remote_cursor = 0;
                self.remote_selected.clear();
            }
        }
        self.load_dirs(tx);
    }

    pub fn go_parent(&mut self, side: TransferSide, tx: &mpsc::UnboundedSender<Action>) {
        let current = self.path(side).to_string();
        if current == ROOT_PATH {
            return;
        }
        self.navigate(side, PARENT_ENTRY_NAME, tx);
    }

    pub fn move_cursor(&mut self, side: TransferSide, delta: isize) {
        let len = self.entries(side).len();
        if len == 0 {
            return;
        }
        let cursor = match side {
            TransferSide::Local => &mut self.local_cursor,
            TransferSide::Remote => &mut self.remote_cursor,
        };
        let next = (*cursor as isize + delta).clamp(0, len as isize - 1) as usize;
        *cursor = next;
    }

    pub fn cursor_to_edge(&mut self, side: TransferSide, top: bool) {
        let len = self.entries(side).len();
        if len == 0 {
            return;
        }
        let cursor = match side {
            TransferSide::Local => &mut self.local_cursor,
            TransferSide::Remote => &mut self.remote_cursor,
        };
        *cursor = if top { 0 } else { len - 1 };
    }

    pub fn toggle_selection(&mut self, side: TransferSide) {
        let Some(entry) = self.entries(side).get(self.cursor(side)) else {
            return;
        };
        if entry.is_dir || entry.name == PARENT_ENTRY_NAME {
            return;
        }
        let name = entry.name.clone();
        let selected = match side {
            TransferSide::Local => &mut self.local_selected,
            TransferSide::Remote => &mut self.remote_selected,
        };
        if !selected.insert(name.clone()) {
            selected.remove(&name);
        }
    }

    pub fn apply_path_input(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let Some(input) = self.path_input.take() else {
            return;
        };
        let input = input.trim();
        if !is_valid_path(input) {
            notify(tx, MSG_INVALID_PATH.to_string(), true);
            return;
        }
        match self.side {
            TransferSide::Local => {
                self.local_path = input.to_string();
                self.local_cursor = 0;
                self.local_selected.clear();
            }
            TransferSide::Remote => {
                self.remote_path = input.to_string();
                self.remote_cursor = 0;
                self.remote_selected.clear();
            }
        }
        self.load_dirs(tx);
    }

    pub fn refresh(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        self.local_selected.retain(|name| {
            self.local_entries
                .iter()
                .any(|e| e.name == *name && !e.is_dir)
        });
        self.remote_selected.retain(|name| {
            self.remote_entries
                .iter()
                .any(|e| e.name == *name && !e.is_dir)
        });
        self.load_dirs(tx);
    }

    pub fn prune_selections(&mut self) {
        self.local_selected.retain(|name| {
            self.local_entries
                .iter()
                .any(|e| e.name == *name && !e.is_dir)
        });
        self.remote_selected.retain(|name| {
            self.remote_entries
                .iter()
                .any(|e| e.name == *name && !e.is_dir)
        });
        self.local_cursor = self
            .local_cursor
            .min(self.local_entries.len().saturating_sub(1));
        self.remote_cursor = self
            .remote_cursor
            .min(self.remote_entries.len().saturating_sub(1));
    }

    pub fn start_transfer(
        &mut self,
        direction: TransferDirection,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        if self.busy {
            notify(tx, MSG_TRANSFER_BUSY.to_string(), true);
            return;
        }
        let side = match direction {
            TransferDirection::Upload => TransferSide::Local,
            TransferDirection::Download => TransferSide::Remote,
        };
        let mut files: Vec<String> = self.selected(side).iter().cloned().collect();
        if files.is_empty()
            && let Some(entry) = self.entries(side).get(self.cursor(side))
            && !entry.is_dir
            && entry.name != PARENT_ENTRY_NAME
        {
            files.push(entry.name.clone());
        }
        files.sort();
        files.truncate(MAX_TRANSFER_FILES);
        if files.is_empty() {
            notify(tx, MSG_NO_FILES_SELECTED.to_string(), true);
            return;
        }
        self.direction = direction;
        self.transfer_id = self.transfer_id.wrapping_add(1);
        self.busy = true;
        self.progress = Some(TransferProgress {
            direction,
            transferred: 0,
            total: 0,
            done: false,
            message: MSG_TRANSFER_PREPARING.to_string(),
            is_error: false,
        });
        match direction {
            TransferDirection::Upload => {
                spawn_upload(self, files, tx);
            }
            TransferDirection::Download => {
                spawn_download(self, files, tx);
            }
        }
    }
}

fn progress_action(transfer_id: u64, progress: TransferProgress) -> Action {
    Action::Ssh(SshAction::TransferProgress {
        transfer_id,
        progress,
    })
}

fn finished_action(transfer_id: u64, result: Result<String, String>) -> Action {
    Action::Ssh(SshAction::TransferFinished {
        transfer_id,
        result,
    })
}

fn spawn_upload(state: &TransferState, files: Vec<String>, tx: &mpsc::UnboundedSender<Action>) {
    let alias = state.alias.clone();
    let local_dir = state.local_path.clone();
    let remote_dir = state.remote_path.clone();
    let transfer_id = state.transfer_id;
    let tx = tx.clone();

    tokio::spawn(async move {
        let mut total = 0_u64;
        for name in &files {
            if let Some(path) = join_path(&local_dir, name)
                && let Ok(meta) = tokio::fs::metadata(path).await
            {
                total = total.saturating_add(meta.len());
            }
        }
        let mut transferred = 0_u64;
        for (idx, name) in files.iter().enumerate() {
            let Some(local_file) = join_path(&local_dir, name) else {
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_UPLOAD_FAILED}: {name}")),
                ));
                return;
            };
            let Some(remote_file) = join_path(&remote_dir, name) else {
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_UPLOAD_FAILED}: {name}")),
                ));
                return;
            };
            let remote_cmd = format!("{REMOTE_UPLOAD_CMD_PREFIX}{}", shell_quote(&remote_file));
            let mut child = match Command::new(SSH_BIN)
                .args(build_transfer_args(&alias, &remote_cmd))
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_SSH_TRANSFER_NOT_FOUND}: {e}")),
                    ));
                    return;
                }
            };
            let mut stdin = match child.stdin.take() {
                Some(stdin) => stdin,
                None => {
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_UPLOAD_FAILED}: {name}")),
                    ));
                    return;
                }
            };
            let mut src = match tokio::fs::File::open(&local_file).await {
                Ok(file) => file,
                Err(e) => {
                    drop(stdin);
                    let _ = child.kill().await;
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_UPLOAD_FAILED}: {name} ({e})")),
                    ));
                    return;
                }
            };
            let mut buf = vec![0_u8; TRANSFER_CHUNK_SIZE];
            let mut file_bytes = 0_u64;
            let mut last_report = 0_u64;
            let mut io_error = None;
            loop {
                match src.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Err(e) = stdin.write_all(&buf[..n]).await {
                            io_error = Some(e.to_string());
                            break;
                        }
                        file_bytes += n as u64;
                        if file_bytes.saturating_sub(last_report) >= PROGRESS_REPORT_INTERVAL_BYTES
                        {
                            last_report = file_bytes;
                            let now = transferred.saturating_add(file_bytes);
                            let _ = tx.send(progress_action(
                                transfer_id,
                                TransferProgress {
                                    direction: TransferDirection::Upload,
                                    transferred: now,
                                    total,
                                    done: false,
                                    message: format!(
                                        "{}{LABEL_SEPARATOR_DOT}{} / {}",
                                        name,
                                        format_bytes(Some(now)),
                                        format_bytes(Some(total))
                                    ),
                                    is_error: false,
                                },
                            ));
                        }
                    }
                    Err(e) => {
                        io_error = Some(e.to_string());
                        break;
                    }
                }
            }
            drop(stdin);
            let output = child.wait_with_output().await;
            if let Some(err) = io_error {
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_UPLOAD_FAILED}: {name} ({err})")),
                ));
                return;
            }
            let output = match output {
                Ok(out) => out,
                Err(e) => {
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_UPLOAD_FAILED}: {name} ({e})")),
                    ));
                    return;
                }
            };
            if !output.status.success() {
                let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_UPLOAD_FAILED}: {name} ({detail})")),
                ));
                return;
            }
            transferred = transferred.saturating_add(file_bytes);
            let _ = tx.send(progress_action(
                transfer_id,
                TransferProgress {
                    direction: TransferDirection::Upload,
                    transferred,
                    total,
                    done: idx + 1 == files.len(),
                    message: format!(
                        "{}{LABEL_SEPARATOR_DOT}{} / {}",
                        name,
                        format_bytes(Some(transferred)),
                        format_bytes(Some(total))
                    ),
                    is_error: false,
                },
            ));
        }
        let _ = tx.send(finished_action(
            transfer_id,
            Ok(format!(
                "{MSG_UPLOAD_DONE} {}{MSG_FILES_SUFFIX}",
                files.len()
            )),
        ));
    });
}

fn spawn_download(state: &TransferState, files: Vec<String>, tx: &mpsc::UnboundedSender<Action>) {
    let alias = state.alias.clone();
    let local_dir = state.local_path.clone();
    let remote_dir = state.remote_path.clone();
    let remote_entries = state.remote_entries.clone();
    let transfer_id = state.transfer_id;
    let tx = tx.clone();

    tokio::spawn(async move {
        let mut total = 0_u64;
        let mut sizes_known = true;
        for name in &files {
            match remote_entries.iter().find(|e| e.name == *name) {
                Some(entry) => match entry.size {
                    Some(size) => total = total.saturating_add(size),
                    None => sizes_known = false,
                },
                None => sizes_known = false,
            }
        }
        let mut transferred = 0_u64;
        for (idx, name) in files.iter().enumerate() {
            let Some(remote_file) = join_path(&remote_dir, name) else {
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_DOWNLOAD_FAILED}: {name}")),
                ));
                return;
            };
            let Some(local_file) = join_path(&local_dir, name) else {
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_DOWNLOAD_FAILED}: {name}")),
                ));
                return;
            };
            let remote_cmd = format!("{REMOTE_DOWNLOAD_CMD_PREFIX}{}", shell_quote(&remote_file));
            let mut child = match Command::new(SSH_BIN)
                .args(build_transfer_args(&alias, &remote_cmd))
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(child) => child,
                Err(e) => {
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_SSH_TRANSFER_NOT_FOUND}: {e}")),
                    ));
                    return;
                }
            };
            let mut stdout = match child.stdout.take() {
                Some(stdout) => stdout,
                None => {
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_DOWNLOAD_FAILED}: {name}")),
                    ));
                    return;
                }
            };
            let mut dst = match tokio::fs::File::create(&local_file).await {
                Ok(file) => file,
                Err(e) => {
                    let _ = child.kill().await;
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_DOWNLOAD_FAILED}: {name} ({e})")),
                    ));
                    return;
                }
            };
            let mut buf = vec![0_u8; TRANSFER_CHUNK_SIZE];
            let mut file_bytes = 0_u64;
            let mut last_report = 0_u64;
            let mut io_error = None;
            loop {
                match stdout.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Err(e) = dst.write_all(&buf[..n]).await {
                            io_error = Some(e.to_string());
                            break;
                        }
                        file_bytes += n as u64;
                        if file_bytes.saturating_sub(last_report) >= PROGRESS_REPORT_INTERVAL_BYTES
                        {
                            last_report = file_bytes;
                            let now = transferred.saturating_add(file_bytes);
                            let _ = tx.send(progress_action(
                                transfer_id,
                                TransferProgress {
                                    direction: TransferDirection::Download,
                                    transferred: now,
                                    total,
                                    done: false,
                                    message: progress_message(name, now, total, sizes_known),
                                    is_error: false,
                                },
                            ));
                        }
                    }
                    Err(e) => {
                        io_error = Some(e.to_string());
                        break;
                    }
                }
            }
            let _ = dst.flush().await;
            drop(dst);
            let output = child.wait_with_output().await;
            if let Some(err) = io_error {
                let _ = tokio::fs::remove_file(&local_file).await;
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_DOWNLOAD_FAILED}: {name} ({err})")),
                ));
                return;
            }
            let output = match output {
                Ok(out) => out,
                Err(e) => {
                    let _ = tokio::fs::remove_file(&local_file).await;
                    let _ = tx.send(finished_action(
                        transfer_id,
                        Err(format!("{MSG_DOWNLOAD_FAILED}: {name} ({e})")),
                    ));
                    return;
                }
            };
            if !output.status.success() {
                let _ = tokio::fs::remove_file(&local_file).await;
                let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let _ = tx.send(finished_action(
                    transfer_id,
                    Err(format!("{MSG_DOWNLOAD_FAILED}: {name} ({detail})")),
                ));
                return;
            }
            transferred = transferred.saturating_add(file_bytes);
            let _ = tx.send(progress_action(
                transfer_id,
                TransferProgress {
                    direction: TransferDirection::Download,
                    transferred,
                    total,
                    done: idx + 1 == files.len(),
                    message: progress_message(name, transferred, total, sizes_known),
                    is_error: false,
                },
            ));
        }
        let _ = tx.send(finished_action(
            transfer_id,
            Ok(format!(
                "{MSG_DOWNLOAD_DONE} {}{MSG_FILES_SUFFIX}",
                files.len()
            )),
        ));
    });
}

fn progress_message(name: &str, transferred: u64, total: u64, sizes_known: bool) -> String {
    if sizes_known {
        format!(
            "{name}{LABEL_SEPARATOR_DOT}{} / {}",
            format_bytes(Some(transferred)),
            format_bytes(Some(total))
        )
    } else {
        format!(
            "{name}{LABEL_SEPARATOR_DOT}{}",
            format_bytes(Some(transferred))
        )
    }
}
