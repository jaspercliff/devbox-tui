//! End-to-end tests for the user-facing CLI binary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_xdeck")
}

fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("xdeck_cli_it_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn version_and_help_work() {
    let version = Command::new(bin()).arg("--version").output().unwrap();
    assert!(version.status.success());
    let text = String::from_utf8(version.stdout).unwrap();
    assert!(text.starts_with("xdeck "), "unexpected version: {text}");

    let help = Command::new(bin()).arg("--help").output().unwrap();
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(text.contains("Usage"), "help missing usage: {text}");
    assert!(text.contains("update"));
    assert!(text.contains("ssh"));
}

#[test]
fn unknown_arguments_fail_with_hint() {
    let output = Command::new(bin())
        .arg("--definitely-unknown")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("--help"),
        "error should point at --help: {stderr}"
    );
}

#[test]
fn api_sync_generates_collection_from_local_spec() {
    let root = temp_root("ocgen");
    let repo = root.join("repo");
    fs::create_dir_all(repo.join("src/com/demo")).unwrap();
    fs::write(repo.join("settings.gradle.kts"), "// repo marker\n").unwrap();
    fs::write(
        repo.join("src/com/demo/UserController.java"),
        "package com.demo;\nclass UserController { Object getUser() { return null; } }\n",
    )
    .unwrap();
    let spec = root.join("api-docs.json");
    fs::write(
        &spec,
        r#"{
          "openapi": "3.1.0",
          "servers": [{"url": "http://localhost:8080"}],
          "paths": {
            "/users/{id}": {
              "get": {
                "operationId": "getUser",
                "tags": ["user-controller"],
                "parameters": [
                  {"name": "id", "in": "path", "required": true, "schema": {"type": "integer"}}
                ],
                "responses": {"200": {"description": "ok"}},
                "x-java-handler": "com.demo.UserController#getUser"
              }
            }
          }
        }"#,
    )
    .unwrap();

    let output = Command::new(bin())
        .args([
            "api",
            "sync",
            "-f",
            spec.to_str().unwrap(),
            "-r",
            repo.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "api sync failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let collection = repo.join("requests/opencollection.yml");
    assert!(collection.is_file(), "missing {}", collection.display());
    assert!(
        fs::read_to_string(collection)
            .unwrap()
            .contains("opencollection: 1.0.0")
    );
    let _ = fs::remove_dir_all(&root);
}
