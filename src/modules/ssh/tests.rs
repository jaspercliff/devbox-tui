use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc;

use crate::action::{Action, SshAction};
use crate::modules::Module;

use super::client;
use super::constants::*;
use super::state::{
    ManualHost, ManualHostStore, SshDialog, SshFocus, SshHost, SshHostSource, SshModule, SshOutput,
    TransferDirection, TransferEntry, TransferSide, click_kind,
};
use super::transfer;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn host(alias: &str) -> SshHost {
    SshHost {
        alias: alias.to_string(),
        hostname: alias.to_string(),
        user: None,
        port: None,
        identity_file: None,
        proxy_jump: None,
        source: SshHostSource::SshConfig,
    }
}

#[test]
fn parse_ssh_config_reads_concrete_host_options() {
    let text = "\
# global comment
Host *.example.com
    User ignored

Host dev prod
    HostName 10.0.0.1
    User alice
    Port 2222
    IdentityFile ~/.ssh/id_ed25519
    ProxyJump bastion

Match all
    User should_not_leak

Host db
    HostName db.internal
";
    let hosts = client::parse_ssh_config(text);
    assert_eq!(hosts.len(), 3);
    assert_eq!(hosts[0].alias, "dev");
    assert_eq!(hosts[0].hostname, "10.0.0.1");
    assert_eq!(hosts[0].user.as_deref(), Some("alice"));
    assert_eq!(hosts[0].port, Some(2222));
    assert_eq!(hosts[0].identity_file.as_deref(), Some("~/.ssh/id_ed25519"));
    assert_eq!(hosts[0].proxy_jump.as_deref(), Some("bastion"));
    assert_eq!(hosts[1].alias, "prod");
    assert_eq!(hosts[1].port, Some(2222));
    assert_eq!(hosts[2].alias, "db");
    assert_eq!(hosts[2].user, None);
    assert!(hosts.iter().all(|h| h.source == SshHostSource::SshConfig));
}

#[test]
fn parse_ssh_config_supports_assignment_syntax_and_invalid_ports() {
    let text = "\
Host=alpha
    Port = 99999
Host beta
    HostName=beta.local
    Port=2200
    User = bob
";
    let hosts = client::parse_ssh_config(text);
    assert_eq!(hosts.len(), 2);
    assert_eq!(hosts[0].alias, "alpha");
    assert_eq!(hosts[0].port, None);
    assert_eq!(hosts[1].hostname, "beta.local");
    assert_eq!(hosts[1].port, Some(2200));
    assert_eq!(hosts[1].user.as_deref(), Some("bob"));
}

#[test]
fn parse_ssh_config_skips_git_hosting_entries() {
    let text = "\
Host arch
    HostName 10.0.0.2
    User jasper
    Port 22
    IdentityFile ~/.ssh/id_ed25519
Host txy
    HostName 203.0.113.10
    User jasper
    Port 22
    IdentityFile ~/.ssh/server_ed25519
Host github.com
    HostName ssh.github.com
    User git
    Port 443
    IdentityFile ~/.ssh/id_ed25519
    ProxyCommand nc -X 5 -x 127.0.0.1:7897 %h %p
Host *
    AddKeysToAgent yes
    UseKeychain yes
    IdentityFile ~/.ssh/id_ed25519
";
    let hosts = client::parse_ssh_config(text);
    assert_eq!(hosts.len(), 2);
    assert_eq!(hosts[0].alias, "arch");
    assert_eq!(hosts[0].hostname, "10.0.0.2");
    assert_eq!(hosts[0].user.as_deref(), Some("jasper"));
    assert_eq!(hosts[0].identity_file.as_deref(), Some("~/.ssh/id_ed25519"));
    assert_eq!(hosts[1].alias, "txy");
    assert_eq!(hosts[1].hostname, "203.0.113.10");
    assert_eq!(
        hosts[1].identity_file.as_deref(),
        Some("~/.ssh/server_ed25519")
    );
    assert!(!hosts.iter().any(|h| h.alias == "github.com"));
}

#[test]
fn alias_validation_rejects_option_injection() {
    for bad in [
        "",
        "-oProxyCommand=id",
        "host name",
        "host;rm -rf /",
        "a@b@c",
        "@host",
        "user@",
        "host\ncmd",
        &"a".repeat(MAX_ALIAS_LEN + 1),
    ] {
        assert!(!client::is_valid_alias(bad), "should reject {bad:?}");
    }
    for good in ["dev", "dev.example.com", "alice@dev", "host_1-prod"] {
        assert!(client::is_valid_alias(good), "should accept {good:?}");
    }
}

#[test]
fn build_args_never_pass_shell_options_from_user() {
    let interactive = client::build_interactive_args("dev");
    assert_eq!(interactive, vec![SSH_FLAG_FORCE_TTY, "dev"]);

    let command = client::build_command_args("dev", "uptime");
    assert_eq!(
        command,
        vec![
            SSH_FLAG_STDIN_NULL,
            SSH_FLAG_OPTION,
            SSH_OPTION_BATCH_MODE,
            SSH_FLAG_OPTION,
            SSH_OPTION_CONNECT_TIMEOUT,
            "dev",
            "uptime",
        ]
    );

    let forward = client::build_forward_args("dev", 8080, "127.0.0.1", 5432);
    assert_eq!(
        forward,
        vec![
            SSH_FLAG_NO_REMOTE_COMMAND,
            SSH_FLAG_OPTION,
            SSH_OPTION_EXIT_ON_FORWARD_FAILURE,
            SSH_FLAG_OPTION,
            SSH_OPTION_CONNECT_TIMEOUT,
            SSH_FLAG_LOCAL_FORWARD,
            "127.0.0.1:8080:127.0.0.1:5432",
            "dev",
        ]
    );
}

#[test]
fn host_display_target_includes_user_and_non_default_port() {
    let mut h = host("dev");
    assert_eq!(h.display_target(), "dev");
    h.user = Some("alice".to_string());
    h.port = Some(DEFAULT_SSH_PORT);
    assert_eq!(h.display_target(), "alice@dev");
    h.port = Some(2222);
    assert_eq!(h.display_target(), "alice@dev:2222");
    assert_eq!(h.command_preview(), "ssh dev");
}

#[test]
fn filtering_and_selection_work() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod"), host("db")];
    module.hosts_state.select(Some(0));
    assert_eq!(module.selected_host().unwrap().alias, "dev");

    module.filter = "pr".to_string();
    assert_eq!(module.filtered_hosts().len(), 1);
    assert_eq!(module.selected_host().unwrap().alias, "prod");

    module.filter.clear();
    module.move_host_selection(2);
    assert_eq!(module.selected_host().unwrap().alias, "db");
}

#[tokio::test]
async fn enter_opens_embedded_terminal() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    module.handle_key(key(KeyCode::Enter), &tx);
    assert!(module.is_capturing_input());
    assert_eq!(module.focus, SshFocus::Terminal);
    assert_eq!(
        module.session.as_ref().map(|s| s.alias.as_str()),
        Some("dev")
    );
    assert_eq!(module.recent_hosts, vec!["dev"]);
}

#[tokio::test]
async fn command_dialog_submit_sends_background_command() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();

    module.handle_key(key(KeyCode::Char('c')), &tx);
    assert!(module.is_capturing_input());
    for c in "uptime".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Enter), &tx);
    assert!(!module.is_capturing_input());
    assert_eq!(module.output.as_ref().unwrap().text, MSG_COMMAND_RUNNING);
}

#[test]
fn forward_dialog_validates_local_and_remote_ports() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, mut rx) = mpsc::unbounded_channel();

    module.handle_key(key(KeyCode::Char('f')), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Forward {
            field: DIALOG_FIELD_LOCAL,
            ..
        }
    ));
    for _ in 0..DEFAULT_FORWARD_LOCAL_PORT.len() {
        module.handle_key(key(KeyCode::Backspace), &tx);
    }
    for c in "99999".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Enter), &tx);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify { is_error: true, .. })
    ));
    assert!(matches!(module.dialog, SshDialog::Forward { .. }));
}

#[tokio::test]
async fn ssh_commands_dispatch() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();

    assert!(module.handle_command("ssh", &tx));
    assert_eq!(
        module.session.as_ref().map(|s| s.alias.as_str()),
        Some("dev")
    );
    assert_eq!(module.recent_hosts, vec!["dev"]);
    assert!(!module.handle_command("unknown", &tx));
}

#[test]
fn focus_cycles_and_status_context_reports_counts() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    let (tx, _rx) = mpsc::unbounded_channel();
    assert_eq!(module.focus, SshFocus::Hosts);
    module.handle_key(key(KeyCode::Tab), &tx);
    assert_eq!(module.focus, SshFocus::Forwards);
    assert_eq!(module.status_context(), "forwards (1) · forwards (0)");
    assert_eq!(module.title(), MODULE_TITLE);
}

#[test]
fn parse_ls_la_preserves_spaces_and_marks_dirs() {
    let text = "\
total 32
drwxr-xr-x  2 jasper staff   64 Dec 30 10:00 app
-rw-r--r--  1 jasper staff 1024 Dec 30 10:00 app.jar
-rw-r--r--  1 jasper staff 4096 Dec 30 10:00 my notes.txt
lrwxr-xr-x  1 jasper staff   11 Dec 30 10:00 link -> app.jar
";
    let entries = transfer::parse_ls_la(text);
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0].name, "app");
    assert!(entries[0].is_dir);
    assert_eq!(entries[1].name, "app.jar");
    assert!(!entries[1].is_dir);
    assert_eq!(entries[1].size, Some(1024));
    let notes = entries.iter().find(|e| e.name == "my notes.txt").unwrap();
    assert_eq!(notes.size, Some(4096));
    assert!(!notes.is_dir);
    let link = entries.iter().find(|e| e.name == "link").unwrap();
    assert!(!link.is_dir);
}

#[test]
fn shell_quote_and_path_helpers_prevent_injection() {
    assert_eq!(transfer::shell_quote("/tmp/a'b"), "'/tmp/a'\\''b'");
    assert_eq!(
        transfer::join_path("/home/jasper", "app.jar"),
        Some("/home/jasper/app.jar".to_string())
    );
    assert_eq!(
        transfer::join_path("/", "app.jar"),
        Some("/app.jar".to_string())
    );
    assert_eq!(transfer::join_path("/home", "../etc"), None);
    assert_eq!(transfer::join_path("/home", "a/b"), None);
    assert_eq!(transfer::join_path("/home", "a\nb"), None);
    assert_eq!(transfer::parent_path("/home/jasper"), "/home");
    assert_eq!(transfer::parent_path("/"), "/");
    assert!(transfer::is_valid_path("/home/jasper"));
    assert!(!transfer::is_valid_path("relative/path"));
    assert!(!transfer::is_valid_path("/tmp/a\nb"));
}

#[test]
fn format_bytes_uses_binary_units() {
    assert_eq!(transfer::format_bytes(None), LABEL_BYTES_UNKNOWN);
    assert_eq!(transfer::format_bytes(Some(512)), "512 B");
    assert_eq!(transfer::format_bytes(Some(BYTES_PER_KB * 8)), "8 KB");
    assert_eq!(transfer::format_bytes(Some(BYTES_PER_MB * 68)), "68 MB");
    assert_eq!(transfer::format_bytes(Some(BYTES_PER_GB * 2)), "2 GB");
}

#[tokio::test]
async fn transfer_dialog_opens_and_updates_directories() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, mut rx) = mpsc::unbounded_channel();

    module.handle_key(key(KeyCode::Char(KEY_TRANSFER)), &tx);
    let SshDialog::Transfer(ts) = &module.dialog else {
        panic!("transfer dialog should open");
    };
    assert_eq!(ts.alias, "dev");
    assert!(ts.busy);
    let opened = rx.recv().await.expect("transfer opened action");
    assert!(matches!(
        opened,
        Action::Ssh(SshAction::TransferOpened { alias, .. }) if alias == "dev"
    ));

    module.handle_update(
        &Action::Ssh(SshAction::TransferOpened {
            alias: "dev".to_string(),
            result: Ok("/home/jasper".to_string()),
        }),
        &tx,
    );
    let SshDialog::Transfer(ts) = &module.dialog else {
        panic!("transfer dialog should remain open");
    };
    assert_eq!(ts.remote_path, "/home/jasper");
    assert!(!ts.busy);
    let seq = ts.seq;

    module.handle_update(
        &Action::Ssh(SshAction::TransferDirLoaded {
            seq,
            side: TransferSide::Remote,
            result: Ok(vec![
                TransferEntry {
                    name: PARENT_ENTRY_NAME.to_string(),
                    is_dir: true,
                    size: None,
                },
                TransferEntry {
                    name: "app.jar".to_string(),
                    is_dir: false,
                    size: Some(2048),
                },
            ]),
        }),
        &tx,
    );
    let SshDialog::Transfer(ts) = &module.dialog else {
        panic!("transfer dialog should remain open");
    };
    assert_eq!(ts.remote_entries.len(), 2);
    assert_eq!(ts.remote_entries[1].name, "app.jar");
}

#[tokio::test]
async fn transfer_space_selects_and_l_uploads() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, mut rx) = mpsc::unbounded_channel();

    module.handle_key(key(KeyCode::Char(KEY_TRANSFER)), &tx);
    let _ = rx.try_recv();
    module.handle_update(
        &Action::Ssh(SshAction::TransferOpened {
            alias: "dev".to_string(),
            result: Ok("/home/jasper".to_string()),
        }),
        &tx,
    );
    let seq = match &module.dialog {
        SshDialog::Transfer(ts) => ts.seq,
        _ => panic!("transfer dialog should open"),
    };
    module.handle_update(
        &Action::Ssh(SshAction::TransferDirLoaded {
            seq,
            side: TransferSide::Local,
            result: Ok(vec![
                TransferEntry {
                    name: PARENT_ENTRY_NAME.to_string(),
                    is_dir: true,
                    size: None,
                },
                TransferEntry {
                    name: "app.jar".to_string(),
                    is_dir: false,
                    size: Some(1024),
                },
                TransferEntry {
                    name: "README.md".to_string(),
                    is_dir: false,
                    size: Some(64),
                },
            ]),
        }),
        &tx,
    );
    module.handle_key(key(KeyCode::Char('j')), &tx);
    module.handle_key(key(KeyCode::Char(' ')), &tx);
    match &module.dialog {
        SshDialog::Transfer(ts) => assert!(ts.local_selected.contains("app.jar")),
        _ => panic!("transfer dialog should open"),
    }

    module.handle_key(key(KeyCode::Char('l')), &tx);
    match &module.dialog {
        SshDialog::Transfer(ts) => {
            assert_eq!(ts.direction, TransferDirection::Upload);
            assert!(ts.busy);
            assert_eq!(
                ts.progress.as_ref().unwrap().message,
                MSG_TRANSFER_PREPARING
            );
        }
        _ => panic!("transfer dialog should open"),
    }
}

#[tokio::test]
async fn transfer_h_downloads_cursor_file_and_esc_closes() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, mut rx) = mpsc::unbounded_channel();

    module.handle_key(key(KeyCode::Char(KEY_TRANSFER)), &tx);
    let _ = rx.try_recv();
    module.handle_update(
        &Action::Ssh(SshAction::TransferOpened {
            alias: "dev".to_string(),
            result: Ok("/home/jasper".to_string()),
        }),
        &tx,
    );
    let seq = match &module.dialog {
        SshDialog::Transfer(ts) => ts.seq,
        _ => panic!("transfer dialog should open"),
    };
    module.handle_update(
        &Action::Ssh(SshAction::TransferDirLoaded {
            seq,
            side: TransferSide::Remote,
            result: Ok(vec![
                TransferEntry {
                    name: PARENT_ENTRY_NAME.to_string(),
                    is_dir: true,
                    size: None,
                },
                TransferEntry {
                    name: "config.yml".to_string(),
                    is_dir: false,
                    size: Some(128),
                },
            ]),
        }),
        &tx,
    );
    module.handle_key(key(KeyCode::Right), &tx);
    module.handle_key(key(KeyCode::Char('j')), &tx);
    module.handle_key(key(KeyCode::Char('h')), &tx);
    match &module.dialog {
        SshDialog::Transfer(ts) => {
            assert_eq!(ts.direction, TransferDirection::Download);
            assert!(ts.busy);
        }
        _ => panic!("transfer dialog should open"),
    }
    module.handle_key(key(KeyCode::Esc), &tx);
    assert!(matches!(module.dialog, SshDialog::None));
}

#[test]
fn encode_key_covers_control_navigation_and_utf8() {
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(super::pty::encode_key(ctrl_c, false), vec![CTRL_C_BYTE]);
    let ctrl_space = KeyEvent::new(KeyCode::Char(' '), KeyModifiers::CONTROL);
    assert_eq!(
        super::pty::encode_key(ctrl_space, false),
        vec![CTRL_SPACE_BYTE]
    );
    let alt_b = KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT);
    assert_eq!(super::pty::encode_key(alt_b, false), vec![ESC_BYTE, b'b']);
    assert_eq!(
        super::pty::encode_key(key(KeyCode::Char('中')), false),
        "中".as_bytes()
    );
    assert_eq!(
        super::pty::encode_key(key(KeyCode::Enter), false),
        vec![CR_BYTE]
    );
    assert_eq!(
        super::pty::encode_key(key(KeyCode::Backspace), false),
        vec![DEL_BYTE]
    );
    assert_eq!(super::pty::encode_key(key(KeyCode::Up), false), ANSI_UP);
    assert_eq!(super::pty::encode_key(key(KeyCode::Up), true), ANSI_SS3_UP);
    assert_eq!(super::pty::encode_key(key(KeyCode::F(5)), false), ANSI_F5);
    assert_eq!(
        super::pty::encode_key(key(KeyCode::Delete), false),
        ANSI_DELETE
    );
}

#[test]
fn vt100_parser_renders_ansi_colors_and_cursor() {
    let mut parser = vt100::Parser::new(4, 20, 0);
    parser.process(b"\x1b[31mRED\x1b[0m plain");
    let screen = parser.screen();
    assert_eq!(screen.cell(0, 0).unwrap().fgcolor(), vt100::Color::Idx(1));
    assert_eq!(screen.cell(0, 0).unwrap().contents(), "R");
    assert_eq!(screen.cell(0, 4).unwrap().fgcolor(), vt100::Color::Default);
    assert_eq!(screen.cursor_position(), (0, 9));
    assert_eq!(
        super::ui::vt_color(vt100::Color::Idx(1), ratatui::style::Color::Reset),
        ratatui::style::Color::Indexed(1)
    );
}

#[test]
fn collection_crud_filters_hosts_and_persists() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    let (tx, mut rx) = mpsc::unbounded_channel();

    assert_eq!(
        super::logic::validate_collection_name("All"),
        Err(MSG_COLLECTION_ALL_PROTECTED.to_string())
    );
    assert_eq!(
        super::logic::validate_collection_name("  "),
        Err(MSG_COLLECTION_NAME_EMPTY.to_string())
    );
    assert_eq!(
        super::logic::validate_collection_name(" Prod "),
        Ok("Prod".to_string())
    );

    module.create_collection("Prod", None, &tx);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify {
            is_error: false,
            ..
        })
    ));
    module.move_host_to_collection("Prod", "prod", &tx);
    assert_eq!(module.filtered_hosts().len(), 1);
    assert_eq!(module.filtered_hosts()[0].alias, "prod");
    assert_eq!(module.collection_rows().len(), 2);

    let snapshot = module.session_snapshot();
    let mut restored = SshModule::new();
    restored.hosts = vec![host("dev"), host("prod")];
    restored.restore_session(
        Some("prod"),
        &[],
        &snapshot.collections,
        &snapshot.host_notes,
        snapshot.active_collection.as_deref(),
    );
    assert_eq!(restored.filtered_hosts().len(), 1);
    assert_eq!(restored.active_collection.as_deref(), Some("Prod"));

    restored.hosts_state.select(Some(0));
    restored.remove_host_from_collection(&tx);
    assert!(restored.collections[0].hosts.is_empty());
    restored.delete_collection(&tx);
    assert!(restored.collections.is_empty());
    assert_eq!(restored.active_collection, None);
    assert_eq!(restored.filtered_hosts().len(), 2);
}

#[test]
fn collection_dialog_keys_create_rename_delete() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    let (tx, _rx) = mpsc::unbounded_channel();
    module.focus = SshFocus::Collections;

    module.handle_key(key(KeyCode::Char(KEY_NEW_COLLECTION)), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName {
            mode: super::state::CollectionNameMode::Create,
            ..
        }
    ));
    for c in "Work".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(module.active_collection.as_deref(), Some("Work"));

    module.handle_key(key(KeyCode::Char('r')), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName {
            mode: super::state::CollectionNameMode::Rename,
            ..
        }
    ));
    for _ in 0.."Work".len() {
        module.handle_key(key(KeyCode::Backspace), &tx);
    }
    for c in "Lab".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(module.active_collection.as_deref(), Some("Lab"));

    module.handle_key(key(KeyCode::Char('x')), &tx);
    assert!(module.collections.is_empty());
    assert_eq!(module.active_collection, None);
}

#[tokio::test]
async fn ctrl_bracket_q_disconnects_embedded_terminal() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    module.handle_key(key(KeyCode::Enter), &tx);
    assert!(module.session.is_some());

    let esc_prefix = KeyEvent::new(KeyCode::Char(KEY_ESC_PREFIX), KeyModifiers::CONTROL);
    module.handle_key(esc_prefix, &tx);
    assert!(module.session.as_ref().is_some_and(|s| s.disconnect_armed));
    module.handle_key(key(KeyCode::Char(KEY_DISCONNECT)), &tx);
    assert!(module.session.is_none());
    assert!(!module.is_capturing_input());
}

#[test]
fn render_narrow_sidebar_with_collections_and_output() {
    use ratatui::{Terminal, backend::TestBackend};

    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    module.create_collection("Prod", None, &tx);
    module.move_host_to_collection("Prod", "prod", &tx);

    let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
    terminal
        .draw(|frame| super::ui::render_ssh(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let text = (0..40)
        .map(|y| {
            (0..120)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("Collections"));
    assert!(text.contains("Prod"));
    assert!(text.contains("Host"));
    assert!(text.contains(LABEL_SOURCE_SSH_CONFIG));
    assert!(text.contains(PANEL_OUTPUT_TITLE.trim()));
    assert!(text.contains(BTN_CONNECT));
    assert!(text.contains(BTN_NEW_COLLECTION));
}

fn render_and_hit(
    module: &mut SshModule,
    width: u16,
    height: u16,
    want: u16,
) -> Option<(u16, u16, crate::click::Click)> {
    render_and_hit_arg(module, width, height, want, None)
}

fn render_and_hit_arg(
    module: &mut SshModule,
    width: u16,
    height: u16,
    want: u16,
    want_a: Option<u16>,
) -> Option<(u16, u16, crate::click::Click)> {
    use ratatui::{Terminal, backend::TestBackend};

    crate::click::clear();
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| super::ui::render_ssh(module, frame, frame.area()))
        .unwrap();
    for y in 0..height {
        for x in 0..width {
            if let Some(click) = crate::click::hit(x, y)
                && let crate::click::Click::Module(kind, a, _b) = click
                && kind == want
                && want_a.is_none_or(|expected| a == expected)
            {
                return Some((x, y, click));
            }
        }
    }
    None
}

fn drain_notifies(rx: &mut mpsc::UnboundedReceiver<Action>) -> Vec<String> {
    let mut messages = Vec::new();
    while let Ok(action) = rx.try_recv()
        && let Action::Notify { message, .. } = action
    {
        messages.push(message);
    }
    messages
}

fn click_at(
    module: &mut SshModule,
    x: u16,
    y: u16,
    double: bool,
    tx: &mpsc::UnboundedSender<Action>,
) {
    let Some(crate::click::Click::Module(kind, a, b)) = crate::click::hit(x, y) else {
        panic!("no module click target at ({x}, {y})");
    };
    module.handle_click(kind, a, b, double, tx);
}

fn click_button(
    module: &mut SshModule,
    width: u16,
    height: u16,
    kind: u16,
    tx: &mpsc::UnboundedSender<Action>,
) {
    let (x, y, _) = render_and_hit(module, width, height, kind)
        .unwrap_or_else(|| panic!("click target {kind} not rendered"));
    click_at(module, x, y, false, tx);
}

#[tokio::test]
async fn mouse_action_bar_covers_all_operations() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (width, height) = (120, 40);

    for kind in [
        click_kind::BTN_CONNECT,
        click_kind::BTN_COMMAND,
        click_kind::BTN_TRANSFER,
        click_kind::BTN_ADD_FORWARD,
        click_kind::BTN_RELOAD,
        click_kind::BTN_FILTER,
        click_kind::BTN_COPY,
        click_kind::BTN_NEW_COLLECTION,
        click_kind::BTN_RENAME_COLLECTION,
        click_kind::BTN_DELETE_COLLECTION,
        click_kind::BTN_ADD_TO_COLLECTION,
        click_kind::BTN_REMOVE_FROM_COLLECTION,
        click_kind::BTN_STOP_FORWARD,
    ] {
        assert!(
            render_and_hit(&mut module, width, height, kind).is_some(),
            "missing hit region for click kind {kind}"
        );
    }

    click_button(
        &mut module,
        width,
        height,
        click_kind::BTN_NEW_COLLECTION,
        &tx,
    );
    assert!(matches!(module.dialog, SshDialog::CollectionName { .. }));
    click_button(&mut module, width, height, click_kind::DIALOG_CANCEL, &tx);
    assert!(matches!(module.dialog, SshDialog::None));

    click_button(&mut module, width, height, click_kind::BTN_COMMAND, &tx);
    assert!(matches!(module.dialog, SshDialog::Command { .. }));
    if let SshDialog::Command { buffer } = &mut module.dialog {
        *buffer = "uptime".to_string();
    }
    click_button(&mut module, width, height, click_kind::DIALOG_CONFIRM, &tx);
    assert!(matches!(module.dialog, SshDialog::None));
    assert!(module.output.is_some());

    click_button(&mut module, width, height, click_kind::BTN_ADD_FORWARD, &tx);
    assert!(matches!(module.dialog, SshDialog::Forward { .. }));
    let (x, y, _) = render_and_hit_arg(
        &mut module,
        width,
        height,
        click_kind::DIALOG_FIELD,
        Some(DIALOG_FIELD_REMOTE_HOST as u16),
    )
    .unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Forward {
            field: DIALOG_FIELD_REMOTE_HOST,
            ..
        }
    ));
    click_button(&mut module, width, height, click_kind::DIALOG_CANCEL, &tx);

    click_button(&mut module, width, height, click_kind::BTN_FILTER, &tx);
    assert!(module.filter_mode);
    module.filter_mode = false;

    click_button(&mut module, width, height, click_kind::BTN_TRANSFER, &tx);
    assert!(matches!(module.dialog, SshDialog::Transfer(_)));
    click_button(&mut module, width, height, click_kind::TRANSFER_CLOSE, &tx);
    assert!(matches!(module.dialog, SshDialog::None));
}

#[test]
fn mouse_collection_name_and_pick_dialogs() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (width, height) = (120, 40);

    click_button(
        &mut module,
        width,
        height,
        click_kind::BTN_NEW_COLLECTION,
        &tx,
    );
    if let SshDialog::CollectionName { buffer, .. } = &mut module.dialog {
        *buffer = "Prod".to_string();
    }
    click_button(&mut module, width, height, click_kind::DIALOG_CONFIRM, &tx);
    assert_eq!(module.collections.len(), 1);
    assert_eq!(module.active_collection.as_deref(), Some("Prod"));

    let (x, y, _) = render_and_hit(&mut module, width, height, click_kind::COLLECTION_ROW).unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert_eq!(module.active_collection, None);

    click_button(
        &mut module,
        width,
        height,
        click_kind::BTN_ADD_TO_COLLECTION,
        &tx,
    );
    assert!(matches!(module.dialog, SshDialog::CollectionPick { .. }));
    click_button(
        &mut module,
        width,
        height,
        click_kind::COLLECTION_PICK_ROW,
        &tx,
    );
    assert!(matches!(module.dialog, SshDialog::None));
    assert_eq!(module.collections[0].hosts, vec!["dev"]);

    let (x, y, _) = render_and_hit_arg(
        &mut module,
        width,
        height,
        click_kind::COLLECTION_ROW,
        Some(1),
    )
    .unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert_eq!(module.active_collection.as_deref(), Some("Prod"));
    click_button(
        &mut module,
        width,
        height,
        click_kind::BTN_DELETE_COLLECTION,
        &tx,
    );
    assert!(module.collections.is_empty());
}

#[test]
fn mouse_rows_select_and_activate() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    let (width, height) = (120, 40);

    let (x, y, _) = render_and_hit(&mut module, width, height, click_kind::COLLECTION_ROW).unwrap();
    click_at(&mut module, x, y, true, &tx);
    assert_eq!(module.focus, SshFocus::Hosts);

    let (x, y, _) = render_and_hit(&mut module, width, height, click_kind::HOST_ROW).unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert_eq!(module.hosts_state.selected(), Some(0));
    assert_eq!(module.focus, SshFocus::Hosts);
}

#[tokio::test]
async fn mouse_transfer_dialog_interactions() {
    const LOCAL_FILE: &str = "notes.txt";
    const REMOTE_FILE: &str = "remote.txt";

    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (width, height) = (120, 40);

    module.open_transfer(&tx);
    let original_path = match &module.dialog {
        SshDialog::Transfer(ts) => ts.local_path.clone(),
        _ => panic!("transfer dialog expected"),
    };
    if let SshDialog::Transfer(ts) = &mut module.dialog {
        ts.busy = false;
        ts.local_entries = vec![
            TransferEntry {
                name: PARENT_ENTRY_NAME.to_string(),
                is_dir: true,
                size: None,
            },
            TransferEntry {
                name: LOCAL_FILE.to_string(),
                is_dir: false,
                size: Some(12),
            },
        ];
        ts.remote_entries = vec![
            TransferEntry {
                name: PARENT_ENTRY_NAME.to_string(),
                is_dir: true,
                size: None,
            },
            TransferEntry {
                name: REMOTE_FILE.to_string(),
                is_dir: false,
                size: Some(4),
            },
        ];
    }

    let (x, y, _) = render_and_hit(&mut module, width, height, click_kind::TRANSFER_PATH).unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.path_input.is_some()
    ));
    click_button(&mut module, width, height, click_kind::DIALOG_CANCEL, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.path_input.is_none()
    ));

    let (x, y, _) = render_and_hit_arg(
        &mut module,
        width,
        height,
        click_kind::TRANSFER_MARK,
        Some(1),
    )
    .unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.local_selected.contains(LOCAL_FILE)
    ));
    click_at(&mut module, x, y, false, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.local_selected.is_empty()
    ));

    let (x, y, _) = render_and_hit_arg(
        &mut module,
        width,
        height,
        click_kind::TRANSFER_ROW,
        Some(0),
    )
    .unwrap();
    click_at(&mut module, x, y, false, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.local_cursor == 0
    ));

    click_button(&mut module, width, height, click_kind::TRANSFER_UPLOAD, &tx);
    assert!(drain_notifies(&mut rx).contains(&MSG_NO_FILES_SELECTED.to_string()));

    let (x, y, _) = render_and_hit_arg(
        &mut module,
        width,
        height,
        click_kind::TRANSFER_PANE,
        Some(TRANSFER_SIDE_REMOTE),
    )
    .unwrap();
    click_at(&mut module, x, y, false, &tx);
    click_button(
        &mut module,
        width,
        height,
        click_kind::TRANSFER_DOWNLOAD,
        &tx,
    );
    assert!(drain_notifies(&mut rx).contains(&MSG_NO_FILES_SELECTED.to_string()));

    let (x, y, _) = render_and_hit_arg(
        &mut module,
        width,
        height,
        click_kind::TRANSFER_PANE,
        Some(TRANSFER_SIDE_LOCAL),
    )
    .unwrap();
    click_at(&mut module, x, y, false, &tx);
    click_button(&mut module, width, height, click_kind::TRANSFER_UP, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.local_path != original_path
    ));

    click_button(&mut module, width, height, click_kind::TRANSFER_CLOSE, &tx);
    assert!(matches!(module.dialog, SshDialog::None));
}

#[tokio::test]
async fn mouse_disconnect_and_transfer_buttons_in_active_session() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    module.handle_click_event(click_kind::BTN_CONNECT, 0, 0, false, &tx);
    assert!(module.session.is_some());

    assert!(render_and_hit(&mut module, 120, 40, click_kind::BTN_DISCONNECT).is_some());
    click_button(&mut module, 120, 40, click_kind::BTN_DISCONNECT, &tx);
    assert!(module.session.is_none());

    module.hosts_state.select(Some(0));
    module.handle_click_event(click_kind::BTN_CONNECT, 0, 0, false, &tx);
    assert!(module.session.is_some());
    click_button(&mut module, 120, 40, click_kind::BTN_TRANSFER, &tx);
    assert!(module.session.is_none());
    assert!(matches!(module.dialog, SshDialog::Transfer(_)));
}

#[tokio::test]
async fn mouse_wheel_scrolls_lists_output_and_transfer() {
    use crossterm::event::{MouseEvent, MouseEventKind};

    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    module.hosts_state.select(Some(0));
    let (tx, _rx) = mpsc::unbounded_channel();
    let scroll_down = MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    };
    let scroll_up = MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    };

    module.focus = SshFocus::Hosts;
    module.handle_mouse(scroll_down, &tx);
    assert_eq!(module.hosts_state.selected(), Some(1));
    module.handle_mouse(scroll_up, &tx);
    assert_eq!(module.hosts_state.selected(), Some(0));

    module.focus = SshFocus::Terminal;
    module.output = Some(SshOutput {
        alias: "dev".to_string(),
        command: "uptime".to_string(),
        text: "line".to_string(),
        exit_code: Some(0),
        is_error: false,
    });
    module.handle_mouse(scroll_down, &tx);
    assert_eq!(module.output_scroll, SCROLL_STEP);
    module.handle_mouse(scroll_up, &tx);
    assert_eq!(module.output_scroll, 0);

    module.open_transfer(&tx);
    if let SshDialog::Transfer(ts) = &mut module.dialog {
        ts.busy = false;
        ts.local_entries = vec![
            TransferEntry {
                name: "a".to_string(),
                is_dir: false,
                size: Some(1),
            },
            TransferEntry {
                name: "b".to_string(),
                is_dir: false,
                size: Some(1),
            },
        ];
    }
    module.handle_mouse(scroll_down, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::Transfer(ref ts) if ts.local_cursor == 1
    ));
}

#[test]
fn pty_output_flushes_small_chunks_before_next_read() {
    use std::{
        io::{self, Read},
        sync::{Arc, Mutex},
    };

    struct FlushAwareReader {
        chunks: Vec<Vec<u8>>,
        delivered: Arc<Mutex<mpsc::UnboundedReceiver<Action>>>,
        seen: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl Read for FlushAwareReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.chunks.is_empty() {
                let mut rx = self.delivered.lock().unwrap_or_else(|err| err.into_inner());
                let Action::Ssh(SshAction::TerminalOutput { bytes, .. }) = rx
                    .try_recv()
                    .expect("small PTY output must be sent before waiting for more data")
                else {
                    panic!("unexpected action");
                };
                self.seen
                    .lock()
                    .unwrap_or_else(|err| err.into_inner())
                    .push(bytes);
                return Ok(0);
            }
            let chunk = self.chunks.remove(0);
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            Ok(n)
        }
    }

    const TEST_SESSION_ID: u64 = 7;
    let chunks: Vec<Vec<u8>> = vec![b"ls output\n".to_vec(), b"\x1b[34mdir\x1b[0m\n".to_vec()];
    let (tx, rx) = mpsc::unbounded_channel();
    let delivered = Arc::new(Mutex::new(rx));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let reader = FlushAwareReader {
        chunks: chunks.clone(),
        delivered: Arc::clone(&delivered),
        seen: Arc::clone(&seen),
    };
    super::pty::pump_output(reader, TEST_SESSION_ID, "dev", &tx);

    let mut rx = delivered.lock().unwrap_or_else(|err| err.into_inner());
    let mut received: Vec<u8> = seen
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone()
        .into_iter()
        .flatten()
        .collect();
    while let Ok(action) = rx.try_recv() {
        let Action::Ssh(SshAction::TerminalOutput {
            session_id,
            alias,
            bytes,
        }) = action
        else {
            panic!("unexpected action: {action:?}");
        };
        assert_eq!(session_id, TEST_SESSION_ID);
        assert_eq!(alias, "dev");
        received.extend(bytes);
    }
    let expected: Vec<u8> = chunks.into_iter().flatten().collect();
    assert_eq!(received, expected);
}

#[test]
fn collection_tree_supports_nested_parents_and_persistence() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod"), host("db")];
    let (tx, _rx) = mpsc::unbounded_channel();

    module.create_collection("Prod", None, &tx);
    module.create_collection("Web", Some("Prod"), &tx);
    module.create_collection("DB", Some("Prod"), &tx);
    module.move_host_to_collection("Web", "dev", &tx);
    module.move_host_to_collection("DB", "prod", &tx);

    let rows = module.collection_rows();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].name, LABEL_ALL_COLLECTION);
    assert_eq!(rows[0].count, 3);
    assert_eq!(rows[1].name, "Prod");
    assert_eq!(rows[1].count, 2);
    assert_eq!(rows[2].name, "Web");
    assert_eq!(
        rows[2].label,
        format!("{COLLECTION_TREE_INDENT}{COLLECTION_TREE_BRANCH}Web")
    );
    assert_eq!(rows[2].count, 1);
    assert_eq!(rows[3].name, "DB");
    assert_eq!(rows[3].count, 1);

    module.select_collection(1);
    let aliases: Vec<&str> = module
        .filtered_hosts()
        .iter()
        .map(|h| h.alias.as_str())
        .collect();
    assert_eq!(aliases, vec!["dev", "prod"]);
    module.select_collection(0);
    assert_eq!(module.filtered_hosts().len(), 3);

    let snapshot = module.session_snapshot();
    let mut restored = SshModule::new();
    restored.hosts = vec![host("dev"), host("prod"), host("db")];
    restored.restore_session(
        None,
        &[],
        &snapshot.collections,
        &snapshot.host_notes,
        snapshot.active_collection.as_deref(),
    );
    assert_eq!(restored.collection_rows().len(), 4);
    assert_eq!(
        restored.collection_rows()[2].label,
        format!("{COLLECTION_TREE_INDENT}{COLLECTION_TREE_BRANCH}Web")
    );
    assert_eq!(
        restored
            .collection_by_name("Web")
            .unwrap()
            .parent
            .as_deref(),
        Some("Prod")
    );

    restored.select_collection(1);
    restored.rename_collection("Infra", &tx);
    assert_eq!(
        restored
            .collection_by_name("Web")
            .unwrap()
            .parent
            .as_deref(),
        Some("Infra")
    );
    assert_eq!(restored.collection_rows()[1].name, "Infra");

    restored.delete_collection(&tx);
    assert_eq!(restored.collection_by_name("Web").unwrap().parent, None);
    assert_eq!(restored.collection_by_name("DB").unwrap().parent, None);
    assert_eq!(restored.collection_hosts("Web"), vec!["dev"]);
}

#[test]
fn host_move_is_exclusive_and_host_notes_are_searchable() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    let (tx, _rx) = mpsc::unbounded_channel();

    module.create_collection("Prod", None, &tx);
    module.create_collection("Lab", None, &tx);
    module.move_host_to_collection("Prod", "dev", &tx);
    assert_eq!(module.collection_hosts("Prod"), vec!["dev"]);
    module.move_host_to_collection("Lab", "dev", &tx);
    assert!(module.collection_hosts("Prod").is_empty());
    assert_eq!(module.collection_hosts("Lab"), vec!["dev"]);
    module.select_collection(0);
    assert_eq!(module.filtered_hosts().len(), 2);

    module.set_host_note("dev", "Bastion Host", &tx);
    module.filter = "bastion".to_string();
    assert_eq!(module.filtered_hosts().len(), 1);
    assert_eq!(module.filtered_hosts()[0].alias, "dev");
    module.filter.clear();

    let snapshot = module.session_snapshot();
    let mut restored = SshModule::new();
    restored.hosts = vec![host("dev"), host("prod")];
    restored.restore_session(
        None,
        &[],
        &snapshot.collections,
        &snapshot.host_notes,
        snapshot.active_collection.as_deref(),
    );
    assert_eq!(
        restored.host_notes.get("dev").map(String::as_str),
        Some("Bastion Host")
    );

    restored.set_host_note("dev", "  ", &tx);
    assert!(restored.host_notes.is_empty());
}

#[test]
fn collection_parent_and_note_dialogs_respond_to_keys_and_clicks() {
    let mut module = SshModule::new();
    module.hosts = vec![host("dev"), host("prod")];
    let (tx, _rx) = mpsc::unbounded_channel();
    module.create_collection("Prod", None, &tx);
    module.select_collection(1);

    module.handle_key(key(KeyCode::Char(KEY_NEW_COLLECTION)), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName { ref parent, .. } if parent.as_deref() == Some("Prod")
    ));
    module.handle_key(key(KeyCode::Tab), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName { ref parent, .. } if parent.is_none()
    ));
    for c in "Web".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(module.collection_by_name("Web").unwrap().parent, None);

    let (width, height) = (120, 40);
    module.select_collection(0);
    module.hosts_state.select(Some(0));
    click_button(&mut module, width, height, click_kind::BTN_NOTE, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::HostNote { ref alias, .. } if alias == "dev"
    ));
    for c in "Main".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Enter), &tx);
    assert_eq!(
        module.host_notes.get("dev").map(String::as_str),
        Some("Main")
    );

    click_button(
        &mut module,
        width,
        height,
        click_kind::BTN_ADD_TO_COLLECTION,
        &tx,
    );
    assert!(matches!(module.dialog, SshDialog::CollectionPick { .. }));
    click_button(
        &mut module,
        width,
        height,
        click_kind::COLLECTION_PICK_ROW,
        &tx,
    );
    assert_eq!(module.collection_hosts("Prod"), vec!["dev"]);

    module.select_collection(0);
    module.handle_key(key(KeyCode::Char(KEY_NEW_COLLECTION)), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName { ref parent, .. } if parent.is_none()
    ));
    click_button(&mut module, width, height, click_kind::DIALOG_PARENT, &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName { ref parent, .. } if parent.as_deref() == Some("Prod")
    ));
}

#[test]
fn mouse_collection_row_click_aligns_with_rendered_text() {
    use ratatui::{Terminal, backend::TestBackend};

    let mut module = SshModule::new();
    module.hosts = vec![host("dev")];
    let (tx, _rx) = mpsc::unbounded_channel();
    module.create_collection("Alpha", None, &tx);
    module.create_collection("Beta", None, &tx);
    module.select_collection(0);
    let (width, height) = (120, 40);

    crate::click::clear();
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| super::ui::render_ssh(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let beta_y = (0..height)
        .find(|&y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.contains("Beta")
        })
        .expect("Beta row rendered");
    let beta_x = (0..width)
        .find(|&x| {
            matches!(
                crate::click::hit(x, beta_y),
                Some(crate::click::Click::Module(kind, _, _)) if kind == click_kind::COLLECTION_ROW
            )
        })
        .expect("Beta row clickable");
    click_at(&mut module, beta_x, beta_y, false, &tx);
    assert_eq!(module.active_collection.as_deref(), Some("Beta"));

    module.handle_key(key(KeyCode::Char('n')), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::CollectionName { ref parent, .. } if parent.as_deref() == Some("Beta")
    ));
    module.handle_key(key(KeyCode::Esc), &tx);

    module.select_collection(0);
    module.hosts_state.select(Some(0));
    module.handle_key(key(KeyCode::Char('b')), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::HostNote { ref alias, .. } if alias == "dev"
    ));
}

#[test]
fn merged_panel_splits_ssh_config_and_manual_hosts() {
    use ratatui::{Terminal, backend::TestBackend};

    let mut module = SshModule::new();
    let mut manual = host("manual");
    manual.source = SshHostSource::UserConfig;
    module.hosts = vec![host("arch"), host("txy"), manual];
    module.hosts_state.select(Some(2));
    let (width, height) = (120, 40);

    crate::click::clear();
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| super::ui::render_ssh(&mut module, frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let lines: Vec<String> = (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    let text = lines.join("\n");
    let ssh_pos = text
        .find(LABEL_SOURCE_SSH_CONFIG)
        .expect("ssh config section");
    let manual_pos = text.find(LABEL_SOURCE_MANUAL).expect("manual section");
    let arch_pos = text.find("arch").expect("arch row");
    let manual_row_pos = text.find("manual").expect("manual host row");
    assert!(ssh_pos < arch_pos && arch_pos < manual_pos && manual_pos < manual_row_pos);
    assert!(text.contains(SECTION_LINE_CHAR));

    let manual_y = lines
        .iter()
        .position(|line| line.contains("manual"))
        .expect("manual host rendered") as u16;
    let manual_x = (0..width)
        .find(|&x| {
            matches!(
                crate::click::hit(x, manual_y),
                Some(crate::click::Click::Module(kind, a, _))
                    if kind == click_kind::HOST_ROW && a == 2
            )
        })
        .expect("manual host clickable");
    let (tx, _rx) = mpsc::unbounded_channel();
    click_at(&mut module, manual_x, manual_y, false, &tx);
    assert_eq!(module.hosts_state.selected(), Some(2));
    assert_eq!(module.focus, SshFocus::Hosts);
}

#[test]
fn manual_host_validation_rules() {
    assert_eq!(client::validate_username("  ").unwrap(), None);
    assert_eq!(
        client::validate_username(" alice ").unwrap(),
        Some("alice".to_string())
    );
    assert_eq!(client::validate_identity_file("").unwrap(), None);
    assert_eq!(
        client::validate_identity_file(" ~/.ssh/id_ed25519 ").unwrap(),
        Some("~/.ssh/id_ed25519".to_string())
    );
    let too_long_user = "a".repeat(MAX_USERNAME_LEN + 1);
    for bad in [
        "-oProxyCommand=id",
        "a b",
        "user@host",
        "a;b",
        too_long_user.as_str(),
    ] {
        assert!(client::validate_username(bad).is_err(), "reject {bad:?}");
    }
    for bad in ["-i", "a\nb"] {
        assert!(
            client::validate_identity_file(bad).is_err(),
            "reject {bad:?}"
        );
    }
}

#[test]
fn manual_host_builds_explicit_ssh_spec() {
    let host = ManualHost {
        alias: "mybox".to_string(),
        hostname: "10.0.0.5".to_string(),
        user: Some("alice".to_string()),
        port: Some(2222),
        identity_file: Some("/tmp/id_ed25519".to_string()),
    };
    let (options, destination) = client::build_manual_spec(&host);
    assert_eq!(destination, "10.0.0.5");
    assert_eq!(
        options,
        vec![
            SSH_FLAG_PORT,
            "2222",
            SSH_FLAG_LOGIN,
            "alice",
            SSH_FLAG_IDENTITY,
            "/tmp/id_ed25519",
        ]
    );
    let ssh_host = host.to_ssh_host();
    assert_eq!(ssh_host.display_target(), "alice@10.0.0.5:2222");
    assert_eq!(
        ssh_host.command_preview(),
        "ssh -p 2222 -l alice -i /tmp/id_ed25519 10.0.0.5"
    );

    let minimal = ManualHost {
        alias: "simple".to_string(),
        hostname: "simple".to_string(),
        ..ManualHost::default()
    };
    let (options, destination) = client::build_manual_spec(&minimal);
    assert!(options.is_empty());
    assert_eq!(destination, "simple");
    assert_eq!(minimal.to_ssh_host().command_preview(), "ssh simple");
}

#[test]
fn manual_hosts_roundtrip_and_drop_invalid_entries() {
    let dir = std::env::temp_dir().join(format!("xdeck_ssh_manual_hosts_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(MANUAL_HOSTS_FILE);

    let hosts = vec![ManualHost {
        alias: "prod-box".to_string(),
        hostname: "10.1.2.3".to_string(),
        user: Some("alice".to_string()),
        port: Some(2222),
        identity_file: Some("~/.ssh/id_ed25519".to_string()),
    }];
    client::save_manual_hosts_to(&path, &hosts).unwrap();
    assert_eq!(client::load_manual_hosts_from(&path), hosts);

    let invalid_store = ManualHostStore {
        hosts: vec![
            ManualHost {
                alias: "-bad".to_string(),
                hostname: "10.0.0.1".to_string(),
                ..ManualHost::default()
            },
            ManualHost {
                alias: "good".to_string(),
                hostname: "10.0.0.2".to_string(),
                ..ManualHost::default()
            },
            ManualHost {
                alias: "good".to_string(),
                hostname: "10.0.0.3".to_string(),
                ..ManualHost::default()
            },
        ],
    };
    std::fs::write(&path, serde_json::to_string_pretty(&invalid_store).unwrap()).unwrap();
    let loaded = client::load_manual_hosts_from(&path);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].alias, "good");
    assert_eq!(loaded[0].hostname, "10.0.0.2");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn host_add_dialog_edits_fields_and_rejects_invalid_submit() {
    let mut module = SshModule::new();
    module.hosts.clear();
    let (tx, mut rx) = mpsc::unbounded_channel();

    module.handle_key(key(KeyCode::Char(KEY_ADD_HOST)), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::HostAdd { ref field, .. } if *field == DIALOG_HOST_FIELD_ALIAS
    ));
    module.handle_key(key(KeyCode::Enter), &tx);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Notify { is_error: true, .. })
    ));
    assert!(matches!(module.dialog, SshDialog::HostAdd { .. }));

    for c in "box".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Tab), &tx);
    for c in "10.0.0.5".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Tab), &tx);
    for c in "alice".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Tab), &tx);
    for c in "22x2".chars() {
        module.handle_key(key(KeyCode::Char(c)), &tx);
    }
    module.handle_key(key(KeyCode::Tab), &tx);
    module.handle_key(key(KeyCode::Tab), &tx);
    assert!(matches!(
        module.dialog,
        SshDialog::HostAdd { ref field, .. } if *field == DIALOG_HOST_FIELD_ALIAS
    ));

    module.handle_key(key(KeyCode::BackTab), &tx);
    if let SshDialog::HostAdd {
        alias,
        hostname,
        user,
        port,
        ..
    } = &module.dialog
    {
        assert_eq!(alias, "box");
        assert_eq!(hostname, "10.0.0.5");
        assert_eq!(user, "alice");
        assert_eq!(port, "222");
    } else {
        panic!("host add dialog should stay open");
    }

    module.handle_key(key(KeyCode::Esc), &tx);
    assert!(matches!(module.dialog, SshDialog::None));
    assert!(module.handle_command(CMD_SSH_ADD, &tx));
    assert!(matches!(module.dialog, SshDialog::HostAdd { .. }));
}

#[test]
fn pty_forward_chunks_coalesces_bursts_with_bounded_batches() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (chunk_tx, chunk_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(4);
    let handle = std::thread::spawn(move || {
        super::pty::forward_chunks(chunk_rx, 3, "dev".to_string(), tx);
    });

    let chunk = vec![b'x'; 4096];
    let mut sent = 0usize;
    for _ in 0..24 {
        chunk_tx.send(chunk.clone()).unwrap();
        sent += chunk.len();
    }
    chunk_tx.send(b"tail".to_vec()).unwrap();
    sent += 4;
    drop(chunk_tx);
    handle.join().unwrap();

    let mut batches = Vec::new();
    while let Ok(Action::Ssh(SshAction::TerminalOutput {
        session_id, bytes, ..
    })) = rx.try_recv()
    {
        assert_eq!(session_id, 3);
        assert!(
            bytes.len() <= super::constants::PTY_PENDING_MAX_BYTES + 4096,
            "batch exceeded bounded size: {}",
            bytes.len()
        );
        batches.push(bytes);
    }
    assert!(
        batches.len() >= 2,
        "burst should be coalesced into multiple bounded batches"
    );
    assert_eq!(batches.iter().map(Vec::len).sum::<usize>(), sent);
    assert!(batches.concat().ends_with(b"tail"));
}
