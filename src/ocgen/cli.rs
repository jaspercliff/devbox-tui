//! `x api sync` — fetch (or read) an OpenAPI document and generate an
//! OpenCollection 1.0 request collection mirroring the code module layout.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use reqwest::header::ACCEPT;

use super::{
    generator::{GeneratorOptions, OpenCollectionGenerator, normalize_absolute},
    model::ParsedApi,
    openapi,
};

// --- defaults ---
const DEFAULT_URL: &str = "http://localhost:8080/v3/api-docs";
const DEFAULT_BASE_URL: &str = "http://localhost:8080";
const DEFAULT_OUT: &str = "requests";
const DEFAULT_ENV: &str = "dev";
const REPO_MARKERS: &[&str] = &["settings.gradle.kts", "settings.gradle", ".git"];
const HTTP_PREFIX: &str = "http://";
const HTTPS_PREFIX: &str = "https://";
const SCHEME_SEPARATOR: &str = "://";
const DEFAULT_HTTP_PORT: u16 = 80;
const DEFAULT_HTTPS_PORT: u16 = 443;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REDIRECTS: usize = 10;
const ACCEPT_JSON: &str = "application/json";

// --- subcommands ---
const CMD_SYNC: &str = "sync";
const FLAG_HELP_SHORT: &str = "-h";
const FLAG_HELP: &str = "--help";
const CMD_HELP: &str = "help";
const FLAG_DRY_RUN: &str = "--dry-run";
const FLAG_URL_SHORT: &str = "-u";
const FLAG_URL: &str = "--url";
const FLAG_FILE_SHORT: &str = "-f";
const FLAG_FILE: &str = "--file";
const FLAG_OUT_SHORT: &str = "-o";
const FLAG_OUT: &str = "--out";
const FLAG_REPO_SHORT: &str = "-r";
const FLAG_REPO: &str = "--repo";
const FLAG_BASE_URL_SHORT: &str = "-b";
const FLAG_BASE_URL: &str = "--base-url";
const FLAG_MODULE_SHORT: &str = "-m";
const FLAG_MODULE: &str = "--module";
const FLAG_ENV: &str = "--env";
const FLAG_NAME: &str = "--name";

// --- messages ---
const USAGE: &str = "Usage: x api sync [options]\n\n  -u, --url <url>       springdoc OpenAPI JSON URL (default http://localhost:8080/v3/api-docs)\n  -f, --file <path>     Local OpenAPI JSON file (takes precedence over --url)\n  -o, --out <dir>       Collection output directory (default <repo>/requests)\n  -r, --repo <dir>      Code repository root (default: walk up to settings.gradle[.kts] / .git)\n  -b, --base-url <url>  Override the environment baseUrl (default: spec servers[0])\n  -m, --module <path>   Fallback module directory when x-java-handler is absent\n      --env <name>      Environment name (default dev)\n      --name <name>     Collection name (default: repository directory name)\n      --dry-run         Count requests without writing files\n  -h, --help            Show this help\n";
const MSG_UNKNOWN_API_COMMAND: &str = "Unknown api command: ";
const MSG_UNKNOWN_OPTION: &str = "Unknown option: ";
const MSG_MISSING_VALUE: &str = " missing value for ";
const MSG_CURRENT_DIR: &str = "Failed to read current directory";
const MSG_FILE_READ: &str = "Failed to read OpenAPI file";
const MSG_CLIENT_BUILD: &str = "Failed to build HTTP client";
const MSG_FETCH_FAILED: &str = "Failed to fetch OpenAPI document: ";
const MSG_FETCH_STATUS: &str = "Failed to fetch OpenAPI document: HTTP ";
const DRY_RUN_LABEL: &str = "[dry-run] ";
const EMPTY_LABEL: &str = "";

#[derive(Debug, Clone, PartialEq, Eq)]
struct SyncConfig {
    url: String,
    file: Option<String>,
    out: Option<String>,
    repo: Option<String>,
    base_url: Option<String>,
    module: Option<String>,
    env: String,
    name: Option<String>,
    dry_run: bool,
    help: bool,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            url: DEFAULT_URL.to_string(),
            file: None,
            out: None,
            repo: None,
            base_url: None,
            module: None,
            env: DEFAULT_ENV.to_string(),
            name: None,
            dry_run: false,
            help: false,
        }
    }
}

/// Result of one OpenAPI → OpenCollection sync run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutcome {
    pub operation_count: usize,
    pub request_count: usize,
    pub linked_count: usize,
    pub written_files: usize,
    pub out_dir: PathBuf,
    pub dry_run: bool,
}

/// Entry point for `x api ...` (args after `api`).
pub async fn run(args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        None | Some(FLAG_HELP_SHORT) | Some(FLAG_HELP) | Some(CMD_HELP) => {
            print!("{USAGE}");
            Ok(())
        }
        Some(CMD_SYNC) => run_sync(&args[1..]).await,
        Some(other) => bail!("{}{other}\n\n{USAGE}", MSG_UNKNOWN_API_COMMAND),
    }
}

async fn run_sync(args: &[String]) -> Result<()> {
    let config = parse_sync_config(args)?;
    if config.help {
        print!("{USAGE}");
        return Ok(());
    }
    let outcome = execute_sync(&config).await?;
    print_summary(&outcome);
    Ok(())
}

/// Run the sync programmatically (used by the in-TUI `:api sync` command).
/// `args` are the same option tokens accepted after `x api sync`.
pub async fn sync(args: &[String]) -> Result<SyncOutcome> {
    let config = parse_sync_config(args)?;
    if config.help {
        bail!("{USAGE}");
    }
    execute_sync(&config).await
}

async fn execute_sync(config: &SyncConfig) -> Result<SyncOutcome> {
    let repo_root = resolve_repo(config.repo.as_deref())?;
    let out_dir = resolve_out(&repo_root, config.out.as_deref());
    let json = load_json(config).await?;
    let api = openapi::parse(&json)?;
    let base_url = resolve_base_url(config, &api);
    let options = GeneratorOptions {
        out_dir: out_dir.clone(),
        repo_root,
        collection_name: config.name.clone(),
        env_name: config.env.clone(),
        base_url,
        module_hint: config.module.clone(),
        dry_run: config.dry_run,
    };
    let summary = OpenCollectionGenerator::new(options).generate(&api)?;
    Ok(SyncOutcome {
        operation_count: api.operations.len(),
        request_count: summary.request_count,
        linked_count: summary.linked_count,
        written_files: summary.written_files,
        out_dir,
        dry_run: config.dry_run,
    })
}

fn print_summary(outcome: &SyncOutcome) {
    println!(
        "Parsed {} operations, generated {} request files ({} linked to source), {}output: {}",
        outcome.operation_count,
        outcome.request_count,
        outcome.linked_count,
        if outcome.dry_run {
            DRY_RUN_LABEL
        } else {
            EMPTY_LABEL
        },
        outcome.out_dir.display()
    );
}

fn parse_sync_config(args: &[String]) -> Result<SyncConfig> {
    let mut config = SyncConfig::default();
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            FLAG_HELP_SHORT | FLAG_HELP => config.help = true,
            FLAG_DRY_RUN => config.dry_run = true,
            FLAG_URL_SHORT | FLAG_URL => config.url = take_value(args, &mut index, arg)?,
            FLAG_FILE_SHORT | FLAG_FILE => config.file = Some(take_value(args, &mut index, arg)?),
            FLAG_OUT_SHORT | FLAG_OUT => config.out = Some(take_value(args, &mut index, arg)?),
            FLAG_REPO_SHORT | FLAG_REPO => config.repo = Some(take_value(args, &mut index, arg)?),
            FLAG_BASE_URL_SHORT | FLAG_BASE_URL => {
                config.base_url = Some(take_value(args, &mut index, arg)?);
            }
            FLAG_MODULE_SHORT | FLAG_MODULE => {
                config.module = Some(take_value(args, &mut index, arg)?);
            }
            FLAG_ENV => config.env = take_value(args, &mut index, arg)?,
            FLAG_NAME => config.name = Some(take_value(args, &mut index, arg)?),
            other => bail!("{}{other}\n\n{USAGE}", MSG_UNKNOWN_OPTION),
        }
        index += 1;
    }
    Ok(config)
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("{}{flag}", MSG_MISSING_VALUE))
}

fn resolve_repo(explicit: Option<&str>) -> Result<PathBuf> {
    if let Some(raw) = explicit.map(str::trim).filter(|raw| !raw.is_empty()) {
        return Ok(normalize_absolute(Path::new(raw)));
    }
    let cwd = std::env::current_dir().context(MSG_CURRENT_DIR)?;
    let cwd = normalize_absolute(&cwd);
    let mut dir: Option<&Path> = Some(cwd.as_path());
    while let Some(current) = dir {
        if REPO_MARKERS
            .iter()
            .any(|marker| current.join(marker).exists())
        {
            return Ok(current.to_path_buf());
        }
        dir = current.parent();
    }
    Ok(cwd)
}

fn resolve_out(repo_root: &Path, out: Option<&str>) -> PathBuf {
    let raw = out
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .unwrap_or(DEFAULT_OUT);
    let path = Path::new(raw);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        repo_root.join(path)
    };
    normalize_absolute(&joined)
}

async fn load_json(config: &SyncConfig) -> Result<String> {
    if let Some(file) = config
        .file
        .as_deref()
        .map(str::trim)
        .filter(|file| !file.is_empty())
    {
        let path = Path::new(file);
        return fs::read_to_string(path)
            .with_context(|| format!("{}: {}", MSG_FILE_READ, path.display()));
    }
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        .build()
        .context(MSG_CLIENT_BUILD)?;
    let response = client
        .get(&config.url)
        .header(ACCEPT, ACCEPT_JSON)
        .send()
        .await
        .with_context(|| format!("{}{}", MSG_FETCH_FAILED, config.url))?;
    let status = response.status();
    if !status.is_success() {
        bail!("{}{status} {}", MSG_FETCH_STATUS, config.url);
    }
    response
        .text()
        .await
        .with_context(|| format!("{}{}", MSG_FETCH_FAILED, config.url))
}

fn resolve_base_url(config: &SyncConfig, api: &ParsedApi) -> String {
    if let Some(base_url) = config.base_url.as_deref() {
        return strip_trailing_slash(base_url.trim());
    }
    let server = api.base_url.trim();
    if server.starts_with(HTTP_PREFIX) || server.starts_with(HTTPS_PREFIX) {
        return strip_trailing_slash(server);
    }
    let origin = origin_of(&config.url).unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
    if !server.is_empty() {
        let suffix = if server.starts_with('/') {
            server.to_string()
        } else {
            format!("/{server}")
        };
        return strip_trailing_slash(&format!("{origin}{suffix}"));
    }
    origin
}

fn strip_trailing_slash(url: &str) -> String {
    url.strip_suffix('/').unwrap_or(url).to_string()
}

/// `scheme://host[:port]/path` → `scheme://host:port` (port defaults from
/// the scheme), mirroring the Java generator behavior.
fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once(SCHEME_SEPARATOR)?;
    if scheme.is_empty() {
        return None;
    }
    let authority = rest.split('/').next().unwrap_or(rest);
    if authority.is_empty() {
        return None;
    }
    let (host, port) = split_authority(authority);
    if host.is_empty() {
        return None;
    }
    let default_port = if scheme.eq_ignore_ascii_case("https") {
        DEFAULT_HTTPS_PORT
    } else {
        DEFAULT_HTTP_PORT
    };
    Some(format!(
        "{scheme}{SCHEME_SEPARATOR}{host}:{}",
        port.unwrap_or(default_port)
    ))
}

fn split_authority(authority: &str) -> (&str, Option<u16>) {
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() && !host.ends_with(']') => {
            match port.parse::<u16>() {
                Ok(port) => (host, Some(port)),
                Err(_) => (authority, None),
            }
        }
        _ => (authority, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocgen::model::ParsedApi;

    fn config(overrides: impl FnOnce(&mut SyncConfig)) -> SyncConfig {
        let mut config = SyncConfig::default();
        overrides(&mut config);
        config
    }

    #[test]
    fn test_parse_sync_config_flags() {
        let args: Vec<String> = [
            "--url",
            "http://localhost:9090/v3/api-docs",
            "-f",
            "./api-docs.json",
            "-o",
            "out",
            "-r",
            ".",
            "-b",
            "http://localhost:7070/",
            "-m",
            "spring-boot-third/demo",
            "--env",
            "staging",
            "--name",
            "demo",
            "--dry-run",
        ]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
        let parsed = parse_sync_config(&args).unwrap();
        assert_eq!(parsed.url, "http://localhost:9090/v3/api-docs");
        assert_eq!(parsed.file.as_deref(), Some("./api-docs.json"));
        assert_eq!(parsed.out.as_deref(), Some("out"));
        assert_eq!(parsed.repo.as_deref(), Some("."));
        assert_eq!(parsed.base_url.as_deref(), Some("http://localhost:7070/"));
        assert_eq!(parsed.module.as_deref(), Some("spring-boot-third/demo"));
        assert_eq!(parsed.env, "staging");
        assert_eq!(parsed.name.as_deref(), Some("demo"));
        assert!(parsed.dry_run);
        assert!(!parsed.help);

        assert!(parse_sync_config(&["--nope".to_string()]).is_err());
        assert!(parse_sync_config(&["--url".to_string()]).is_err());
    }

    #[test]
    fn test_resolve_base_url_priority() {
        let api = ParsedApi {
            base_url: "http://localhost:8080/".to_string(),
            operations: Vec::new(),
        };
        let with_override = config(|cfg| cfg.base_url = Some("http://localhost:7070/".to_string()));
        assert_eq!(
            resolve_base_url(&with_override, &api),
            "http://localhost:7070"
        );

        let from_spec = config(|_| {});
        assert_eq!(resolve_base_url(&from_spec, &api), "http://localhost:8080");

        let relative = ParsedApi {
            base_url: "/api".to_string(),
            operations: Vec::new(),
        };
        assert_eq!(
            resolve_base_url(
                &config(|cfg| cfg.url = "http://localhost:9090/v3/api-docs".to_string()),
                &relative
            ),
            "http://localhost:9090/api"
        );

        let empty = ParsedApi {
            base_url: String::new(),
            operations: Vec::new(),
        };
        assert_eq!(
            resolve_base_url(
                &config(|cfg| cfg.url = "https://api.example.com/v3/api-docs".to_string()),
                &empty
            ),
            "https://api.example.com:443"
        );
    }

    #[test]
    fn test_origin_of() {
        assert_eq!(
            origin_of("http://localhost:8080/v3/api-docs").as_deref(),
            Some("http://localhost:8080")
        );
        assert_eq!(
            origin_of("https://api.example.com/v3/api-docs").as_deref(),
            Some("https://api.example.com:443")
        );
        assert_eq!(origin_of("not-a-url"), None);
    }

    #[tokio::test]
    async fn test_programmatic_sync_generates_collection() {
        let root =
            std::env::temp_dir().join(format!("xdeck_ocgen_sync_cli_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let repo = root.join("repo");
        fs::create_dir_all(repo.join("spring-boot-third/demo-starter/src/main/java/com/demo"))
            .unwrap();
        fs::write(repo.join("settings.gradle.kts"), "// repo marker\n").unwrap();
        fs::write(
            repo.join("spring-boot-third/demo-starter/src/main/java/com/demo/UserController.java"),
            "package com.demo;\n\nclass UserController {\n    public Object getUser() {\n        return null;\n    }\n}\n",
        )
        .unwrap();
        let spec = root.join("api-docs.json");
        fs::write(
            &spec,
            r##"{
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
            }"##,
        )
        .unwrap();

        let args = vec![
            "-f".to_string(),
            spec.to_string_lossy().to_string(),
            "-r".to_string(),
            repo.to_string_lossy().to_string(),
        ];
        let outcome = sync(&args).await.unwrap();
        assert_eq!(outcome.operation_count, 1);
        assert_eq!(outcome.request_count, 1);
        assert_eq!(outcome.linked_count, 1);
        assert_eq!(outcome.out_dir, normalize_absolute(&repo.join("requests")));
        assert!(!outcome.dry_run);
        assert!(
            outcome
                .out_dir
                .join("spring-boot-third/demo-starter/user-controller/getUser.yml")
                .is_file()
        );
        assert!(
            fs::read_to_string(outcome.out_dir.join("opencollection.yml"))
                .unwrap()
                .contains("opencollection: 1.0.0")
        );

        // Help requests return an error instead of writing files.
        assert!(sync(&["--help".to_string()]).await.is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
