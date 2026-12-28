mod action;
mod app;
mod click;
mod config;
mod editor;
mod modules;
mod ocgen;
mod session;
mod storage;
mod telescope;
mod theme;
mod tui;
mod update;

use std::time::Duration;

use anyhow::Result;
use crossterm::event::Event;
use futures_util::StreamExt;
use tokio::{process::Command, sync::mpsc};

use crate::{action::Action, app::App, tui::Tui};

fn print_help() {
    println!(
        "xdeck {} — All-in-one Neovim-style developer TUI\n",
        update::CURRENT_VERSION
    );
    println!("Usage:");
    println!("  xdeck [todo|docker|http|git|utils|1-5]");
    println!("  xdeck --version              Print version");
    println!("  xdeck --check-update         Check GitHub Releases for a newer version");
    println!("  xdeck self-update [--check] [--force]");
    println!("                                    Download and install the latest release");
    println!("  xdeck api sync [options]     Generate OpenCollection requests from OpenAPI");
    println!("  xdeck --help                 Show this help");
    println!("\nAliases: `x` after installing with install.sh, Homebrew, apt, dnf or Docker.");
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(result) = crate::modules::git::editor::run_hidden_editor_mode(&args) {
        if let Err(err) = result {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let first = args.first().map(String::as_str);
    match first {
        Some("-h" | "--help") => {
            print_help();
            return Ok(());
        }
        Some("-V" | "--version" | "version") => {
            println!("xdeck {}", update::CURRENT_VERSION);
            return Ok(());
        }
        Some("--check-update") => {
            update::run_self_update(true, false).await?;
            return Ok(());
        }
        Some("api") => {
            crate::ocgen::run(&args[1..]).await?;
            return Ok(());
        }
        Some("self-update" | "update" | "upgrade" | "--update") => {
            let mut check_only = false;
            let mut force = false;
            for arg in &args[1..] {
                match arg.as_str() {
                    "--check" | "--check-only" => check_only = true,
                    "--force" => force = true,
                    other => {
                        anyhow::bail!("unknown option for self-update: {other}");
                    }
                }
            }
            update::run_self_update(check_only, force).await?;
            return Ok(());
        }
        _ => {}
    }

    let cli_tab = match first {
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
    update::spawn_startup_check(tx.clone());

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
                if let Action::OpenCode { file, line, symbol, reload_git } = &action {
                    let result = if let Some(socket) = editor::embedded_nvim_socket() {
                        editor::open_in_remote_nvim(&socket, file, *line, symbol.as_deref()).await
                    } else {
                        tui.suspend()?;
                        let result =
                            editor::open_external_editor(file, *line, symbol.as_deref()).await;
                        tui.resume()?;
                        // Recreate event stream after terminal resume
                        events = tui.event_stream();
                        result
                    };

                    if let Err(err) = result {
                        let _ = tx.send(Action::Notify {
                            message: err,
                            is_error: true,
                        });
                    }
                    if *reload_git {
                        let _ = tx.send(Action::Git(crate::action::GitAction::RefreshRequested));
                    }
                } else if let Action::ExecShell { container_id, container_name, cli, env } = &action {
                    tui.suspend()?;
                    // Choose a shell that exists in the container, then hand the terminal to it.
                    let mut status: Result<std::process::ExitStatus, String> =
                        Err("Failed to exec shell: no shell found (tried /bin/bash, /bin/sh, /bin/ash, /bin/zsh)".to_string());
                    let mut probe_err: Option<String> = None;
                    let env_pairs: Vec<(&str, &str)> = env
                        .iter()
                        .map(|(k, v)| (k.as_str(), v.as_str()))
                        .collect();
                    for shell in ["/bin/bash", "/bin/sh", "/bin/ash", "/bin/zsh"] {
                        let probe = Command::new(cli)
                            .args(["exec", container_id, shell, "-c", "true"])
                            .envs(env_pairs.iter().copied())
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status()
                            .await;
                        match probe {
                            Ok(p) if p.success() => {
                                status = Command::new(cli)
                                    .args(["exec", "-it", container_id, shell])
                                    .envs(env_pairs.iter().copied())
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
