mod action;
mod app;
mod cli;
mod cli_trace;
mod click;
mod config;
mod editor;
mod external_edit;
mod modules;
mod ocgen;
mod session;
#[cfg(test)]
mod snapshot_tests;
mod storage;
mod telescope;
mod theme;
mod tui;
mod update;

use std::time::Duration;

use anyhow::{Context, Result};
use crossterm::event::Event;
use futures_util::StreamExt;
use tokio::{process::Command, sync::mpsc};

use crate::{action::Action, app::App, tui::Tui};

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
    let cli_tab = match cli::parse(&args)? {
        cli::CliCommand::Help => {
            print!("{}", cli::help_text(update::CURRENT_VERSION));
            return Ok(());
        }
        cli::CliCommand::Version => {
            println!("{} {}", cli::NAME, update::CURRENT_VERSION);
            return Ok(());
        }
        cli::CliCommand::Update { check, force } => {
            update::run_self_update(check, force).await?;
            return Ok(());
        }
        cli::CliCommand::Api(args) => {
            crate::ocgen::run(&args).await?;
            return Ok(());
        }
        cli::CliCommand::Tui { tab } => tab,
    };

    let _instance_lock = match storage::InstanceLock::acquire() {
        Ok(lock) => lock,
        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
            eprintln!(
                "xdeck is already running: state directory {} is locked by another instance",
                storage::state_dir()
                    .map(|dir| dir.display().to_string())
                    .unwrap_or_else(|| "~/.xdeck".to_string())
            );
            std::process::exit(1);
        }
        Err(err) => return Err(err).context("failed to lock the xdeck state directory"),
    };

    let config = crate::config::get();
    crate::theme::init(config.theme);
    tui::install_panic_hook();
    let mut tui = Tui::new()?;
    tui.enter()?;

    let (tx, mut rx) = mpsc::unbounded_channel::<Action>();
    crate::cli_trace::init(&tx);
    let mut app = App::new(&tx);
    if let Some(tab) = cli_tab {
        app.update(&Action::SwitchTab(tab), &tx);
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
                // Drain everything already queued before redrawing so bursts of
                // background actions (logs, terminal output) coalesce into one frame.
                let mut recreate_events =
                    dispatch_action(action, &mut app, &tx, &mut tui).await?;
                while let Ok(action) = rx.try_recv() {
                    recreate_events |= dispatch_action(action, &mut app, &tx, &mut tui).await?;
                }
                if recreate_events {
                    // Recreate event stream after terminal resume
                    events = tui.event_stream();
                }
            }
        }
    }

    tui.exit()?;
    Ok(())
}

/// Handle actions that need terminal suspension; everything else is forwarded
/// to the modules. Returns true when the crossterm event stream must be
/// recreated because the terminal was resumed.
async fn dispatch_action(
    action: Action,
    app: &mut App,
    tx: &mpsc::UnboundedSender<Action>,
    tui: &mut Tui,
) -> Result<bool> {
    if let Action::OpenCode {
        file,
        line,
        symbol,
        reload_git,
    } = &action
    {
        let mut recreate_events = false;
        let result = if let Some(socket) = editor::embedded_nvim_socket() {
            editor::open_in_remote_nvim(&socket, file, *line, symbol.as_deref()).await
        } else {
            tui.suspend()?;
            let result = editor::open_external_editor(file, *line, symbol.as_deref()).await;
            tui.resume()?;
            recreate_events = true;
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
        return Ok(recreate_events);
    }

    if let Action::ExecShell {
        container_id,
        container_name,
        cli,
        env,
    } = &action
    {
        tui.suspend()?;
        // Choose a shell that exists in the container, then hand the terminal to it.
        let mut status: Result<std::process::ExitStatus, String> = Err(
            "Failed to exec shell: no shell found (tried /bin/bash, /bin/sh, /bin/ash, /bin/zsh)"
                .to_string(),
        );
        let mut probe_err: Option<String> = None;
        let env_pairs: Vec<(&str, &str)> =
            env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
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
        return Ok(true);
    }

    app.update(&action, tx);
    Ok(false)
}
