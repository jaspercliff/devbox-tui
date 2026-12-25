use super::{ContainerStats, format_bytes, format_bytes_adaptive, tar_first_file};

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

    let client = DockerClient::connect().expect("connect");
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

#[test]
fn test_tar_first_file_extracts_regular_file() {
    let mut header = [0u8; 512];
    header[..12].copy_from_slice(b"etc/hosts\0\0\0");
    header[124..135].copy_from_slice(b"00000000005");
    header[156] = b'0';
    let mut archive = header.to_vec();
    archive.extend_from_slice(b"hello");
    archive.resize(512 + 512, 0);

    let (name, data) = tar_first_file(&archive).expect("entry");
    assert_eq!(name, "etc/hosts");
    assert_eq!(data, b"hello");

    assert!(tar_first_file(&[]).is_none());
    assert!(tar_first_file(&[0u8; 512]).is_none());
}
