mod action;
mod app;
mod click;
mod config;
mod modules;
mod session;
mod storage;
mod telescope;
mod theme;
mod tui;

use std::time::Duration;

use anyhow::Result;
use crossterm::event::Event;
use futures_util::StreamExt;
use tokio::{process::Command, sync::mpsc};

use crate::{action::Action, app::App, tui::Tui};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli_tab = match std::env::args().nth(1).as_deref() {
        Some("-h" | "--help") => {
            println!("devbox-tui — All-in-one Neovim-style developer TUI\n");
            println!("Usage: devbox [todo|docker|http|git|utils]");
            return Ok(());
        }
        Some("todo" | "1") => Some(0),
        Some("docker" | "2") => Some(1),
        Some("http" | "3") => Some(2),
        Some("git" | "4") => Some(3),
        Some("utils" | "5") => Some(4),
        _ => None,
    };

    let config = crate::config::get();
    crate::theme::init(config.theme);
    tui::install_panic_hook();
    let mut tui = Tui::new()?;
    tui.enter()?;

    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();
    let mut app = App::new(&tx);
    if let Some(tab) = cli_tab {
        app.active_tab = tab;
    }

    let mut events = tui.event_stream();
    let mut tick_interval = tokio::time::interval(Duration::from_millis(config.tick_ms));

    loop {
        tui.terminal.draw(|frame| app.render(frame))?;

        if app.should_quit {
            break;
        }

        tokio::select! {
            _ = tick_interval.tick() => {
                app.update(&Action::Tick, &tx);
            }
            maybe_event = events.next() => {
                match maybe_event {
                    Some(Ok(Event::Key(key))) => {
                        // Ignore key release events on platforms that emit them
                        if key.kind == crossterm::event::KeyEventKind::Press {
                            app.handle_key(key, &tx);
                        }
                    }
                    Some(Ok(Event::Mouse(mouse))) => {
                        app.handle_mouse(mouse, &tx);
                    }
                    _ => {}
                }
            }
            Some(action) = rx.recv() => {
                if let Action::ExecShell { container_id, container_name } = &action {
                    tui.suspend()?;
                    // Choose a shell that exists in the container, then hand the terminal to it.
                    let mut status: Result<std::process::ExitStatus, String> =
                        Err("Failed to exec shell: no shell found (tried /bin/bash, /bin/sh, /bin/ash, /bin/zsh)".to_string());
                    let mut probe_err: Option<String> = None;
                    for shell in ["/bin/bash", "/bin/sh", "/bin/ash", "/bin/zsh"] {
                        let probe = Command::new("docker")
                            .args(["exec", container_id, shell, "-c", "true"])
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status()
                            .await;
                        match probe {
                            Ok(p) if p.success() => {
                                status = Command::new("docker")
                                    .args(["exec", "-it", container_id, shell])
                                    .status()
                                    .await
                                    .map_err(|e| format!("Failed to exec shell: {e}"));
                                break;
                            }
                            Ok(_) => continue,
                            Err(e) => {
                                probe_err = Some(format!("Failed to exec shell: {e}"));
                                break;
                            }
                        }
                    }
                    if let Some(msg) = probe_err {
                        status = Err(msg);
                    }
                    tui.resume()?;
                    // Recreate event stream after terminal resume
                    events = tui.event_stream();

                    match status {
                        Ok(s) if s.success() => {
                            let _ = tx.send(Action::Notify {
                                message: format!("Exited shell of {container_name}"),
                                is_error: false,
                            });
                        }
                        Ok(s) => {
                            let _ = tx.send(Action::Notify {
                                message: format!("Shell exited with status {s}"),
                                is_error: true,
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(Action::Notify {
                                message: e,
                                is_error: true,
                            });
                        }
                    }
                } else {
                    app.update(&action, &tx);
                }
            }
        }
    }

    tui.exit()?;
    Ok(())
}
