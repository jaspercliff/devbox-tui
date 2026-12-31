//! Embedded PTY terminal driven by the local `ssh` CLI.

use std::{
    io::{self, Read, Write},
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::mpsc;
use vt100::Parser;

use crate::action::{Action, SshAction};

use super::client;
use super::constants::*;

/// A live interactive SSH session rendered inside the TUI.
pub struct PtySession {
    pub id: u64,
    pub alias: String,
    pub parser: Parser,
    master: Box<dyn MasterPty + Send>,
    writer: Option<Box<dyn Write + Send>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    pub rows: u16,
    pub cols: u16,
    pub disconnect_armed: bool,
}

impl PtySession {
    pub fn spawn(
        id: u64,
        alias: String,
        rows: u16,
        cols: u16,
        tx: &mpsc::UnboundedSender<Action>,
    ) -> Result<Self, String> {
        let rows = rows.max(TERMINAL_MIN_SIZE);
        let cols = cols.max(TERMINAL_MIN_SIZE);
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("{MSG_TERMINAL_START_FAILED}{e}"))?;

        let mut command = CommandBuilder::new(SSH_BIN);
        command.args(client::runtime_interactive_args(&alias));
        command.env(TERM_ENV, TERM_VALUE);
        command.env(COLORTERM_ENV, COLORTERM_VALUE);

        let mut child = pair
            .slave
            .spawn_command(command)
            .map_err(|e| format!("{MSG_TERMINAL_START_FAILED}{e}"))?;
        drop(pair.slave);

        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("{MSG_TERMINAL_START_FAILED}{e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("{MSG_TERMINAL_START_FAILED}{e}"))?;
        let killer = child.clone_killer();

        let reader_done = Arc::new((Mutex::new(false), Condvar::new()));
        let reader_alias = alias.clone();
        let reader_id = id;
        let reader_tx = tx.clone();
        let reader_done_flag = Arc::clone(&reader_done);
        tokio::task::spawn_blocking(move || {
            pump_output(reader, reader_id, &reader_alias, &reader_tx);
            let (lock, cvar) = &*reader_done_flag;
            if let Ok(mut done) = lock.lock() {
                *done = true;
                cvar.notify_all();
            }
        });

        let waiter_alias = alias.clone();
        let waiter_id = id;
        let waiter_tx = tx.clone();
        tokio::task::spawn_blocking(move || {
            let status = child.wait();
            let (lock, cvar) = &*reader_done;
            if let Ok(guard) = lock.lock() {
                let _ = cvar.wait_timeout_while(
                    guard,
                    Duration::from_millis(TERMINAL_DRAIN_WAIT_MS),
                    |done| !*done,
                );
            }
            let (message, is_error) = match status {
                Ok(status) if status.success() => {
                    (format!("{MSG_TERMINAL_EXITED}{waiter_alias}"), false)
                }
                Ok(status) => (format!("{MSG_TERMINAL_EXIT_STATUS}{status}"), true),
                Err(err) => (format!("{MSG_TERMINAL_EXITED}{waiter_alias}: {err}"), true),
            };
            let _ = waiter_tx.send(Action::Ssh(SshAction::TerminalExited {
                session_id: waiter_id,
                alias: waiter_alias,
                message,
                is_error,
            }));
        });

        Ok(Self {
            id,
            alias,
            parser: Parser::new(rows, cols, TERMINAL_SCROLLBACK),
            master: pair.master,
            writer: Some(writer),
            killer,
            rows,
            cols,
            disconnect_armed: false,
        })
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(TERMINAL_MIN_SIZE);
        let cols = cols.max(TERMINAL_MIN_SIZE);
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        self.parser.set_size(rows, cols);
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
    }

    pub fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let Some(writer) = &mut self.writer else {
            return Ok(());
        };
        writer.write_all(bytes)?;
        writer.flush()
    }

    pub fn disconnect(&mut self) {
        self.writer = None;
        let _ = self.killer.kill();
    }

    pub fn apply_output(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    pub fn application_cursor(&self) -> bool {
        self.parser.screen().application_cursor()
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Forward every PTY read chunk immediately.
///
/// Holding small chunks until a size or time threshold stalls the tail of
/// command output (e.g. `ls`) because the blocking `read` then waits for more
/// data from an idle remote shell.
pub(crate) fn pump_output<R: Read>(
    mut reader: R,
    session_id: u64,
    alias: &str,
    tx: &mpsc::UnboundedSender<Action>,
) {
    let mut buffer = [0u8; TERMINAL_READ_CHUNK];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if tx
                    .send(Action::Ssh(SshAction::TerminalOutput {
                        session_id,
                        alias: alias.to_string(),
                        bytes: buffer[..n].to_vec(),
                    }))
                    .is_err()
                {
                    break;
                }
            }
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
}

/// Convert a crossterm key event into the byte sequence understood by a PTY.
pub fn encode_key(key: KeyEvent, application_cursor: bool) -> Vec<u8> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);

    if ctrl && let KeyCode::Char(c) = key.code {
        let byte = if c == ' ' || c == '@' {
            CTRL_SPACE_BYTE
        } else if c == 'c' {
            CTRL_C_BYTE
        } else if c.is_ascii_alphabetic() {
            c.to_ascii_uppercase() as u8 & CTRL_BYTE_MASK
        } else if c.is_ascii() {
            c as u8 & CTRL_BYTE_MASK
        } else {
            return Vec::new();
        };
        return if alt {
            vec![ESC_BYTE, byte]
        } else {
            vec![byte]
        };
    }

    let mut bytes = if alt { vec![ESC_BYTE] } else { Vec::new() };
    match key.code {
        KeyCode::Char(c) => {
            let mut buf = [0u8; 4];
            bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
        KeyCode::Enter => bytes.push(CR_BYTE),
        KeyCode::Backspace => bytes.push(DEL_BYTE),
        KeyCode::Tab => bytes.push(b'\t'),
        KeyCode::Esc => bytes.push(ESC_BYTE),
        KeyCode::Up => bytes.extend_from_slice(if application_cursor {
            ANSI_SS3_UP
        } else {
            ANSI_UP
        }),
        KeyCode::Down => bytes.extend_from_slice(if application_cursor {
            ANSI_SS3_DOWN
        } else {
            ANSI_DOWN
        }),
        KeyCode::Right => bytes.extend_from_slice(if application_cursor {
            ANSI_SS3_RIGHT
        } else {
            ANSI_RIGHT
        }),
        KeyCode::Left => bytes.extend_from_slice(if application_cursor {
            ANSI_SS3_LEFT
        } else {
            ANSI_LEFT
        }),
        KeyCode::Home => bytes.extend_from_slice(ANSI_HOME),
        KeyCode::End => bytes.extend_from_slice(ANSI_END),
        KeyCode::Insert => bytes.extend_from_slice(ANSI_INSERT),
        KeyCode::Delete => bytes.extend_from_slice(ANSI_DELETE),
        KeyCode::PageUp => bytes.extend_from_slice(ANSI_PAGE_UP),
        KeyCode::PageDown => bytes.extend_from_slice(ANSI_PAGE_DOWN),
        KeyCode::F(n) => {
            let seq = match n {
                1 => ANSI_F1,
                2 => ANSI_F2,
                3 => ANSI_F3,
                4 => ANSI_F4,
                5 => ANSI_F5,
                6 => ANSI_F6,
                7 => ANSI_F7,
                8 => ANSI_F8,
                9 => ANSI_F9,
                10 => ANSI_F10,
                11 => ANSI_F11,
                12 => ANSI_F12,
                _ => return bytes,
            };
            bytes.extend_from_slice(seq);
        }
        _ => {}
    }
    bytes
}
