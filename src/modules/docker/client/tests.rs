use super::{
    BackendKind, ComposeAction, ConnectionSource, ConnectionSpec, ContainerItem, ContainerStats,
    LABEL_COMPOSE_CONFIG_FILES, LABEL_COMPOSE_PROJECT, LABEL_COMPOSE_SERVICE,
    LABEL_COMPOSE_WORKING_DIR, PODMAN_LOCAL_CONNECTION_NAME, SCHEME_UNIX, STANDALONE_GROUP,
    TAR_TYPE_DIR, TAR_TYPE_PAX, TAR_TYPE_SYMLINK, build_container_tree, compose_args_for,
    connection_is_available, discover_compose_projects, discover_connections, format_bytes,
    format_bytes_adaptive, normalize_container_path, parent_container_path,
    parse_directory_entries, parse_docker_config, parse_tar_entries, safe_join, safe_relative_path,
    split_config_files,
};

use crate::modules::docker::ContainerTreeRow;

#[test]
fn test_container_stats_from_bollard() {
    let stats: bollard::container::Stats = serde_json::from_value(serde_json::json!({
        "read": "2026-01-01T00:00:00Z",
        "preread": "2026-01-01T00:00:00Z",
        "num_procs": 2,
        "pids_stats": { "current": 3 },
        "memory_stats": { "usage": 104857600u64, "limit": 1073741824u64 },
        "blkio_stats": {
            "io_service_bytes_recursive": [
                { "major": 8, "minor": 0, "op": "Read", "value": 1024 },
                { "major": 8, "minor": 0, "op": "Write", "value": 2048 }
            ]
        },
        "cpu_stats": {
            "cpu_usage": {
                "total_usage": 200000000u64,
                "usage_in_usermode": 0,
                "usage_in_kernelmode": 0
            },
            "system_cpu_usage": 2000000000u64,
            "online_cpus": 2,
            "throttling_data": { "periods": 0, "throttled_periods": 0, "throttled_time": 0 }
        },
        "precpu_stats": {
            "cpu_usage": {
                "total_usage": 100000000u64,
                "usage_in_usermode": 0,
                "usage_in_kernelmode": 0
            },
            "system_cpu_usage": 1000000000u64,
            "online_cpus": 2,
            "throttling_data": { "periods": 0, "throttled_periods": 0, "throttled_time": 0 }
        },
        "networks": {
            "eth0": {
                "rx_bytes": 100, "tx_bytes": 200,
                "rx_packets": 0, "tx_packets": 0,
                "rx_errors": 0, "tx_errors": 0,
                "rx_dropped": 0, "tx_dropped": 0
            }
        },
        "storage_stats": {},
        "name": "",
        "id": ""
    }))
    .unwrap();

    let cs = ContainerStats::from_bollard(&stats);
    assert!(
        (cs.cpu_percent - 20.0).abs() < 1e-6,
        "cpu={}",
        cs.cpu_percent
    );
    assert_eq!(cs.mem_usage, 104857600);
    assert_eq!(cs.mem_limit, 1073741824);
    assert!((cs.mem_percent - 9.765625).abs() < 1e-3);
    assert_eq!(cs.net_rx, 100);
    assert_eq!(cs.net_tx, 200);
    assert_eq!(cs.blk_read, 1024);
    assert_eq!(cs.blk_write, 2048);
    assert_eq!(cs.pids, 3);
}

#[tokio::test]
#[ignore = "requires a running Docker daemon"]
async fn live_stats_inspect_and_exec() {
    use super::DockerClient;
    use crate::action::Action;
    use std::time::Duration;
    use tokio_util::sync::CancellationToken;

    let client = DockerClient::connect_to_sync(&ConnectionSpec::default()).expect("connect");
    client.ping().await.expect("ping");
    let containers = client.list_containers().await.expect("list");
    let Some(running) = containers
        .iter()
        .find(|c| c.state.eq_ignore_ascii_case("running"))
    else {
        eprintln!("no running container; skipping");
        return;
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let cid = running.id.clone();
    let client_c = client.clone();
    let cancel_c = cancel.clone();
    tokio::spawn(async move {
        client_c.stream_stats(cid, tx, cancel_c).await;
    });
    let sample = tokio::time::timeout(Duration::from_secs(6), async {
        loop {
            match rx.recv().await {
                Some(Action::Docker(crate::action::DockerAction::StatsUpdated {
                    result: Ok(stats),
                    ..
                })) => break Some(stats),
                Some(_) => continue,
                None => break None,
            }
        }
    })
    .await
    .expect("stats timeout");
    cancel.cancel();
    let sample = sample.expect("no stats sample");
    assert!(sample.mem_limit > 0, "mem_limit should be > 0");

    let out = client
        .exec_command(&running.id, "echo hello")
        .await
        .expect("exec");
    assert!(out.contains("hello"), "exec output: {out:?}");

    let images = client.list_images().await.expect("images");
    assert!(!images.is_empty());
    let detail = client
        .inspect_image(&images[0].id)
        .await
        .expect("inspect image");
    assert!(!detail.id.is_empty());
}

#[test]
fn test_format_bytes() {
    assert_eq!(format_bytes(0), "0.0 MB");
    assert_eq!(format_bytes(50 * 1024 * 1024), "50.0 MB");
    assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
}

#[test]
fn test_format_bytes_adaptive() {
    assert_eq!(format_bytes_adaptive(512), "512 B");
    assert_eq!(format_bytes_adaptive(2048), "2.0 KB");
    assert_eq!(format_bytes_adaptive(5 * 1024 * 1024), "5.0 MB");
    assert_eq!(format_bytes_adaptive(3 * 1024 * 1024 * 1024), "3.00 GB");
}

fn tar_header(name: &str, size: usize, typeflag: u8) -> [u8; 512] {
    let mut header = [0u8; 512];
    let name_bytes = name.as_bytes();
    let split = name_bytes.len().min(100);
    header[..split].copy_from_slice(&name_bytes[..split]);
    let size_field = format!("{size:011o}\0");
    header[124..136].copy_from_slice(size_field.as_bytes());
    header[156] = typeflag;
    header
}

fn tar_block(data: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    out.resize(data.len().div_ceil(512) * 512, 0);
    out
}

#[test]
fn test_parse_tar_entries_and_pax_long_name() {
    let mut archive = Vec::new();
    let long_name = format!("a/{}", "x".repeat(120));
    let pax = format!("39 path={long_name}\n");
    archive.extend_from_slice(&tar_header("PaxHeaders.0", pax.len(), TAR_TYPE_PAX));
    archive.extend_from_slice(&tar_block(pax.as_bytes()));
    archive.extend_from_slice(&tar_header("ignored", 5, b'0'));
    archive.extend_from_slice(&tar_block(b"hello"));

    let entries = parse_tar_entries(&archive);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, long_name);
    assert_eq!(entries[0].data, b"hello");
    assert!(entries[0].is_regular());
}

#[test]
fn test_parse_directory_entries_multiple_files_and_symlink() {
    let mut archive = Vec::new();
    archive.extend_from_slice(&tar_header("etc/", 0, TAR_TYPE_DIR));
    archive.extend_from_slice(&tar_header("etc/hosts", 5, b'0'));
    archive.extend_from_slice(&tar_block(b"hello"));
    archive.extend_from_slice(&tar_header("etc/resolv.conf", 4, b'0'));
    archive.extend_from_slice(&tar_block(b"dns!"));
    archive.extend_from_slice(&tar_header("etc/nginx/", 0, TAR_TYPE_DIR));
    archive.extend_from_slice(&tar_header("etc/nginx/nginx.conf", 3, b'0'));
    archive.extend_from_slice(&tar_block(b"cfg"));

    let mut link_header = tar_header("etc/mtab", 0, TAR_TYPE_SYMLINK);
    link_header[157..166].copy_from_slice(b"/proc/mtn");
    archive.extend_from_slice(&link_header);
    archive.extend_from_slice(&[0u8; 1024]);

    let entries = parse_directory_entries(&archive, "/etc").unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0].name, "nginx");
    assert!(entries[0].is_dir);
    assert_eq!(entries[0].path, "/etc/nginx");
    let hosts = entries.iter().find(|e| e.name == "hosts").unwrap();
    assert_eq!(hosts.size, Some(5));
    assert_eq!(hosts.path, "/etc/hosts");
    let mtab = entries.iter().find(|e| e.name == "mtab").unwrap();
    assert!(mtab.is_symlink);
    assert_eq!(mtab.link_target.as_deref(), Some("/proc/mtn"));
}

#[test]
fn test_parse_directory_entries_single_file() {
    let mut archive = tar_header("hosts", 5, b'0').to_vec();
    archive.extend_from_slice(&tar_block(b"hello"));
    let entries = parse_directory_entries(&archive, "/etc/hosts").unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "hosts");
    assert_eq!(entries[0].path, "/etc/hosts");
    assert_eq!(entries[0].size, Some(5));
}

#[test]
fn test_container_path_normalization_and_safety() {
    assert_eq!(
        normalize_container_path("/etc//nginx/../")
            .unwrap_err()
            .to_string(),
        "container path must not contain '..': /etc//nginx/../"
    );
    assert_eq!(
        normalize_container_path("etc/hosts")
            .unwrap_err()
            .to_string(),
        "container path must be absolute: etc/hosts"
    );
    assert_eq!(
        normalize_container_path("/etc/./hosts/").unwrap().as_str(),
        "/etc/hosts"
    );
    assert_eq!(normalize_container_path("/").unwrap().as_str(), "/");
    assert_eq!(parent_container_path("/etc/hosts"), "/etc");
    assert_eq!(parent_container_path("/etc"), "/");
    assert_eq!(parent_container_path("/"), "/");

    assert!(safe_relative_path("../secret").is_none());
    assert!(safe_relative_path("/etc/passwd").is_none());
    assert_eq!(
        safe_relative_path("etc/hosts").unwrap(),
        std::path::PathBuf::from("etc/hosts")
    );
    assert!(safe_join(std::path::Path::new("/tmp/dest"), "../../etc/passwd").is_none());
    assert_eq!(
        safe_join(std::path::Path::new("/tmp/dest"), "etc/hosts").unwrap(),
        std::path::PathBuf::from("/tmp/dest/etc/hosts")
    );
}

fn sample_container(project: &str, service: &str) -> ContainerItem {
    ContainerItem {
        id: format!("id-{project}-{service}"),
        short_id: "short".to_string(),
        name: format!("{project}-{service}-1"),
        image: "nginx:latest".to_string(),
        state: "running".to_string(),
        status: "Up 1 minute".to_string(),
        ports: String::new(),
        compose_project: Some(project.to_string()),
        compose_service: Some(service.to_string()),
        compose_working_dir: Some(std::path::PathBuf::from("/srv/app")),
        compose_config_files: Some("/srv/app/compose.yaml".to_string()),
    }
}

#[test]
fn test_discover_compose_projects_and_args() {
    let containers = vec![
        sample_container("blog", "web"),
        sample_container("blog", "db"),
        sample_container("api", "api"),
        ContainerItem {
            compose_project: None,
            compose_service: None,
            compose_working_dir: None,
            compose_config_files: None,
            ..sample_container("standalone", "app")
        },
    ];
    let projects = discover_compose_projects(&containers);
    assert_eq!(projects.len(), 2);
    assert_eq!(projects[0].name, "api");
    assert_eq!(projects[1].name, "blog");
    assert_eq!(projects[1].services, vec!["db", "web"]);
    assert_eq!(projects[1].running_count(), 2);
    assert_eq!(
        projects[1].working_dir,
        Some(std::path::PathBuf::from("/srv/app"))
    );
    assert_eq!(
        projects[1].config_files,
        vec![std::path::PathBuf::from("/srv/app/compose.yaml")]
    );

    let args = compose_args_for(BackendKind::Docker, &projects[1], ComposeAction::Up);
    assert_eq!(
        args,
        vec![
            "docker",
            "compose",
            "-p",
            "blog",
            "--project-directory",
            "/srv/app",
            "up",
            "-d"
        ]
    );
    let args = compose_args_for(BackendKind::Podman, &projects[0], ComposeAction::Logs);
    assert_eq!(args[0], "podman");
    assert!(args.contains(&"--tail".to_string()));
    assert!(args.contains(&"--no-color".to_string()));
    assert_eq!(
        split_config_files("/a/compose.yml,/a/compose.override.yml").len(),
        2
    );
}

#[test]
fn test_parse_docker_config_contexts_and_cli_env() {
    let json = r#"{
        "contexts": [
            {"Name": "default", "Endpoints": {"docker": {"Host": "unix:///var/run/docker.sock"}}},
            {"Name": "prod", "Endpoints": {"docker": {
                "Host": "tcp://10.0.0.5:2376",
                "tlsVerify": true,
                "tlsCA": "certs/ca.pem",
                "tlsCert": "certs/cert.pem",
                "tlsKey": "certs/key.pem"
            }}},
            {"Name": "ssh-remote", "Endpoints": {"docker": {"Host": "ssh://user@xdeck"}}}
        ]
    }"#;
    let dir = std::path::Path::new("/home/u/.docker");
    let specs = parse_docker_config(json, dir);
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].name, "prod");
    assert_eq!(specs[0].source, ConnectionSource::DockerContext);
    let tls = specs[0].tls.as_ref().unwrap();
    assert!(tls.verify);
    assert_eq!(tls.ca, Some(dir.join("certs/ca.pem")));
    assert_eq!(specs[1].host.as_deref(), Some("ssh://user@xdeck"));
    let env = specs[0].cli_env();
    assert!(env.contains(&("DOCKER_HOST".to_string(), "tcp://10.0.0.5:2376".to_string())));
    assert!(env.contains(&("DOCKER_TLS_VERIFY".to_string(), "1".to_string())));
}

#[test]
fn test_build_container_tree_groups_collapse_and_known_projects() {
    let mut containers = vec![
        sample_container("blog", "web"),
        sample_container("blog", "server"),
        sample_container("api", "api"),
    ];
    containers[1].state = "exited".to_string();
    containers.push(ContainerItem {
        compose_project: None,
        ..sample_container("standalone", "app")
    });
    let refs: Vec<&ContainerItem> = containers.iter().collect();
    let rows = build_container_tree(
        &refs,
        &std::collections::HashSet::new(),
        &std::collections::HashSet::new(),
    );
    assert_eq!(rows.len(), 7);
    assert!(matches!(
        &rows[0],
        ContainerTreeRow::Group { name, running: 1, total: 1, collapsed: false } if name == "api"
    ));
    assert!(matches!(
        &rows[2],
        ContainerTreeRow::Group { name, running: 1, total: 2, collapsed: false } if name == "blog"
    ));
    assert!(matches!(rows[3], ContainerTreeRow::Container(0)));
    assert!(matches!(rows[4], ContainerTreeRow::Container(1)));
    assert!(matches!(
        &rows[5],
        ContainerTreeRow::Group { name, .. } if name == STANDALONE_GROUP
    ));
    assert!(matches!(rows[6], ContainerTreeRow::Container(3)));

    let collapsed: std::collections::HashSet<String> = ["blog".to_string()].into_iter().collect();
    let known: std::collections::HashSet<String> = ["removed".to_string()].into_iter().collect();
    let rows = build_container_tree(&refs, &collapsed, &known);
    assert_eq!(rows.len(), 6);
    assert!(matches!(
        &rows[2],
        ContainerTreeRow::Group { name, running: 1, total: 2, collapsed: true } if name == "blog"
    ));
    assert!(matches!(
        &rows[3],
        ContainerTreeRow::Group { name, running: 0, total: 0, .. } if name == "removed"
    ));
    assert!(matches!(
        &rows[4],
        ContainerTreeRow::Group { name, .. } if name == STANDALONE_GROUP
    ));
}

#[test]
fn test_connection_is_available_rejects_missing_local_socket() {
    let missing = ConnectionSpec {
        name: PODMAN_LOCAL_CONNECTION_NAME.to_string(),
        kind: BackendKind::Podman,
        host: Some(format!("{SCHEME_UNIX}/definitely/missing/podman.sock")),
        context: None,
        tls: None,
        source: ConnectionSource::PodmanSocket,
    };
    assert!(!connection_is_available(&missing));
    // TCP endpoints can only be checked by an async ping.
    let tcp = ConnectionSpec {
        host: Some("tcp://127.0.0.1:2375".to_string()),
        ..missing.clone()
    };
    assert!(connection_is_available(&tcp));
    assert!(connection_is_available(&ConnectionSpec::default()));
    // Discovery must never hand out a backend whose local socket is gone.
    let specs = discover_connections();
    assert!(specs.iter().all(connection_is_available));
    assert!(!specs.is_empty());
}

#[test]
fn test_compose_label_constants() {
    assert_eq!(LABEL_COMPOSE_PROJECT, "com.docker.compose.project");
    assert_eq!(LABEL_COMPOSE_SERVICE, "com.docker.compose.service");
    assert_eq!(
        LABEL_COMPOSE_WORKING_DIR,
        "com.docker.compose.project.working_dir"
    );
    assert_eq!(
        LABEL_COMPOSE_CONFIG_FILES,
        "com.docker.compose.project.config_files"
    );
}
