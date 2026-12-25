use std::{collections::HashMap, fs, path::PathBuf, time::Instant};

use chrono::Utc;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
}

impl HttpMethod {
    pub const ALL: [HttpMethod; 6] = [
        HttpMethod::Get,
        HttpMethod::Post,
        HttpMethod::Put,
        HttpMethod::Patch,
        HttpMethod::Delete,
        HttpMethod::Head,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Patch => "PATCH",
            HttpMethod::Delete => "DELETE",
            HttpMethod::Head => "HEAD",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|m| m.as_str().eq_ignore_ascii_case(s.trim()))
    }

    pub fn next(&self) -> Self {
        let idx = Self::ALL.iter().position(|m| m == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(&self) -> Self {
        let idx = Self::ALL.iter().position(|m| m == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    fn to_reqwest(self) -> Method {
        match self {
            HttpMethod::Get => Method::GET,
            HttpMethod::Post => Method::POST,
            HttpMethod::Put => Method::PUT,
            HttpMethod::Patch => Method::PATCH,
            HttpMethod::Delete => Method::DELETE,
            HttpMethod::Head => Method::HEAD,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyValuePair {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

impl KeyValuePair {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthConfig {
    None,
    Bearer { token: String },
    Basic { username: String, password: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BodyType {
    #[default]
    Raw,
    FormData,
}

impl BodyType {
    pub fn toggle(self) -> Self {
        match self {
            BodyType::Raw => BodyType::FormData,
            BodyType::FormData => BodyType::Raw,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BodyType::Raw => "Raw",
            BodyType::FormData => "multipart/form-data",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormField {
    pub key: String,
    /// Text value, or file path when `is_file` is true.
    pub value: String,
    pub enabled: bool,
    #[serde(default)]
    pub is_file: bool,
}

impl FormField {
    pub fn new(key: impl Into<String>, value: impl Into<String>, is_file: bool) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
            is_file,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpRequestSpec {
    pub name: String,
    pub method: HttpMethod,
    pub url: String,
    pub params: Vec<KeyValuePair>,
    pub headers: Vec<KeyValuePair>,
    pub body: String,
    pub auth: AuthConfig,
    /// Folder path inside Collections, e.g. `Some("My API/Auth")`; `None` = root.
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub body_type: BodyType,
    #[serde(default)]
    pub form_fields: Vec<FormField>,
}

impl Default for HttpRequestSpec {
    fn default() -> Self {
        Self {
            name: "Get IP / Headers".to_string(),
            method: HttpMethod::Get,
            url: "https://httpbin.org/get".to_string(),
            params: vec![],
            headers: vec![
                KeyValuePair::new("Accept", "application/json"),
                KeyValuePair::new("Content-Type", "application/json"),
            ],
            body: "{\n  \"hello\": \"world\"\n}".to_string(),
            auth: AuthConfig::None,
            folder: None,
            body_type: BodyType::Raw,
            form_fields: Vec::new(),
        }
    }
}

/// Normalize a user-supplied folder path: trim each segment, drop empties, join with `/`.
pub fn normalize_folder(raw: &str) -> Option<String> {
    let segments: Vec<&str> = raw
        .split('/')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if segments.is_empty() {
        None
    } else {
        Some(segments.join("/"))
    }
}

/// Sanitize a single folder segment coming from an imported collection name.
pub fn sanitize_folder_segment(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| if c == '/' || c == '\\' { '-' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

#[derive(Debug, Clone)]
pub struct HttpResponseData {
    pub status: u16,
    pub status_text: String,
    pub duration_ms: u128,
    pub size_bytes: usize,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub pretty_json: Option<String>,
    /// Raw response bytes, preserved so saving to a file is lossless.
    pub raw_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpEnvironment {
    pub name: String,
    pub vars: Vec<KeyValuePair>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpHistoryEntry {
    pub timestamp: String,
    pub status: Option<u16>,
    pub duration_ms: Option<u128>,
    pub error: Option<String>,
    pub spec: HttpRequestSpec,
}

pub fn substitute_vars(input: &str, vars: &HashMap<String, String>) -> String {
    if vars.is_empty() || !input.contains("{{") {
        return input.to_string();
    }
    let mut out = input.to_string();
    for (k, v) in vars {
        let pattern = format!("{{{{{k}}}}}");
        if out.contains(&pattern) {
            out = out.replace(&pattern, v);
        }
    }
    out
}

pub fn resolve_spec(spec: &HttpRequestSpec, env: Option<&HttpEnvironment>) -> HttpRequestSpec {
    let Some(env) = env else {
        return spec.clone();
    };
    let map: HashMap<String, String> = env
        .vars
        .iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .map(|kv| (kv.key.trim().to_string(), kv.value.clone()))
        .collect();

    if map.is_empty() {
        return spec.clone();
    }

    let mut resolved = spec.clone();
    resolved.url = substitute_vars(&spec.url, &map);
    resolved.body = substitute_vars(&spec.body, &map);
    for p in &mut resolved.params {
        p.key = substitute_vars(&p.key, &map);
        p.value = substitute_vars(&p.value, &map);
    }
    for h in &mut resolved.headers {
        h.key = substitute_vars(&h.key, &map);
        h.value = substitute_vars(&h.value, &map);
    }
    for f in &mut resolved.form_fields {
        f.key = substitute_vars(&f.key, &map);
        f.value = substitute_vars(&f.value, &map);
    }
    resolved.auth = match &spec.auth {
        AuthConfig::None => AuthConfig::None,
        AuthConfig::Bearer { token } => AuthConfig::Bearer {
            token: substitute_vars(token, &map),
        },
        AuthConfig::Basic { username, password } => AuthConfig::Basic {
            username: substitute_vars(username, &map),
            password: substitute_vars(password, &map),
        },
    };
    resolved
}

pub fn now_hms() -> String {
    Utc::now().format("%H:%M:%S").to_string()
}

fn expand_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        PathBuf::from(home).join(rest)
    } else {
        PathBuf::from(trimmed)
    }
}

/// Build a reqwest multipart form from the enabled form fields, reading any
/// referenced files from disk.
async fn build_multipart(fields: &[FormField]) -> Result<reqwest::multipart::Form, String> {
    let mut form = reqwest::multipart::Form::new();
    for field in fields
        .iter()
        .filter(|f| f.enabled && !f.key.trim().is_empty())
    {
        if field.is_file {
            let path = expand_path(&field.value);
            let bytes = tokio::fs::read(&path)
                .await
                .map_err(|e| format!("Failed reading file '{}': {e}", path.display()))?;
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "upload".to_string());
            let part = reqwest::multipart::Part::bytes(bytes).file_name(file_name);
            form = form.part(field.key.trim().to_string(), part);
        } else {
            form = form.text(field.key.trim().to_string(), field.value.clone());
        }
    }
    Ok(form)
}

pub async fn execute_request(
    spec: HttpRequestSpec,
    cancel: CancellationToken,
) -> Result<HttpResponseData, String> {
    let url_str = spec.url.trim();
    if url_str.is_empty() {
        return Err("URL cannot be empty".to_string());
    }

    let full_url = if url_str.starts_with("http://") || url_str.starts_with("https://") {
        url_str.to_string()
    } else {
        format!("https://{url_str}")
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Client error: {e}"))?;

    let mut req = client.request(spec.method.to_reqwest(), &full_url);

    let active_params: Vec<(&str, &str)> = spec
        .params
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
        .map(|p| (p.key.trim(), p.value.as_str()))
        .collect();
    if !active_params.is_empty() {
        req = req.query(&active_params);
    }

    let is_multipart = spec.body_type == BodyType::FormData
        && !matches!(spec.method, HttpMethod::Get | HttpMethod::Head);

    for h in spec
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.trim().is_empty())
    {
        // For multipart requests, let reqwest set the Content-Type (with boundary).
        if is_multipart && h.key.trim().eq_ignore_ascii_case("content-type") {
            continue;
        }
        req = req.header(h.key.trim(), h.value.as_str());
    }

    match &spec.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } if !token.trim().is_empty() => {
            req = req.bearer_auth(token.trim());
        }
        AuthConfig::Basic { username, password } if !username.is_empty() => {
            req = req.basic_auth(username, Some(password));
        }
        _ => {}
    }

    if is_multipart {
        let form = build_multipart(&spec.form_fields).await?;
        req = req.multipart(form);
    } else if !matches!(spec.method, HttpMethod::Get | HttpMethod::Head)
        && !spec.body.trim().is_empty()
    {
        req = req.body(spec.body.clone());
    }

    let started = Instant::now();
    let resp = tokio::select! {
        _ = cancel.cancelled() => {
            return Err("Request cancelled".to_string());
        }
        res = req.send() => {
            res.map_err(|e| format!("Request failed: {e}"))?
        }
    };

    let status = resp.status();
    let status_code = status.as_u16();
    let status_text = status.canonical_reason().unwrap_or("").to_string();

    let headers: Vec<(String, String)> = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("<binary>").to_string()))
        .collect();

    let bytes = tokio::select! {
        _ = cancel.cancelled() => {
            return Err("Request cancelled".to_string());
        }
        res = resp.bytes() => {
            res.map_err(|e| format!("Failed reading body: {e}"))?
        }
    };

    let duration_ms = started.elapsed().as_millis();
    let size_bytes = bytes.len();
    let body = String::from_utf8_lossy(&bytes).to_string();

    let pretty_json = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| serde_json::to_string_pretty(&v).ok());

    Ok(HttpResponseData {
        status: status_code,
        status_text,
        duration_ms,
        size_bytes,
        headers,
        body,
        pretty_json,
        raw_bytes: bytes.to_vec(),
    })
}

fn state_dir() -> Option<PathBuf> {
    crate::storage::state_dir()
}

fn state_file_path() -> Option<PathBuf> {
    state_dir().map(|d| d.join("http.json"))
}

pub fn load_environments() -> Vec<HttpEnvironment> {
    if let Some(path) = state_dir().map(|d| d.join("http_envs.json"))
        && let Ok(content) = fs::read_to_string(path)
        && let Ok(envs) = serde_json::from_str::<Vec<HttpEnvironment>>(&content)
        && !envs.is_empty()
    {
        return envs;
    }

    vec![
        HttpEnvironment {
            name: "dev".to_string(),
            vars: vec![
                KeyValuePair::new("base_url", "https://httpbin.org"),
                KeyValuePair::new("token", "dev-token-123"),
            ],
        },
        HttpEnvironment {
            name: "staging".to_string(),
            vars: vec![
                KeyValuePair::new("base_url", "https://staging.example.com"),
                KeyValuePair::new("token", "staging-token-456"),
            ],
        },
        HttpEnvironment {
            name: "prod".to_string(),
            vars: vec![
                KeyValuePair::new("base_url", "https://api.example.com"),
                KeyValuePair::new("token", ""),
            ],
        },
    ]
}

pub fn load_active_env() -> Option<usize> {
    let path = state_dir()?.join("http_active_env.json");
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Option<usize>>(&content)
        .ok()
        .flatten()
}

pub fn save_active_env(idx: Option<usize>) {
    let Some(dir) = state_dir() else {
        return;
    };
    if let Ok(json) = serde_json::to_string(&idx) {
        let _ = crate::storage::write_atomic(&dir.join("http_active_env.json"), json.as_bytes());
    }
}

pub fn save_environments(envs: &[HttpEnvironment]) {
    let Some(dir) = state_dir() else {
        return;
    };
    if let Ok(json) = serde_json::to_string_pretty(envs) {
        let _ = crate::storage::write_atomic(&dir.join("http_envs.json"), json.as_bytes());
    }
}

pub fn load_history() -> Vec<HttpHistoryEntry> {
    if let Some(path) = state_dir().map(|d| d.join("http_history.json"))
        && let Ok(content) = fs::read_to_string(path)
        && let Ok(items) = serde_json::from_str::<Vec<HttpHistoryEntry>>(&content)
    {
        return items;
    }
    Vec::new()
}

pub fn save_history(items: &[HttpHistoryEntry]) {
    let Some(dir) = state_dir() else {
        return;
    };
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = crate::storage::write_atomic(&dir.join("http_history.json"), json.as_bytes());
    }
}

pub fn load_collections() -> Vec<HttpRequestSpec> {
    if let Some(path) = state_file_path()
        && let Ok(content) = fs::read_to_string(path)
        && let Ok(items) = serde_json::from_str::<Vec<HttpRequestSpec>>(&content)
        && !items.is_empty()
    {
        return items;
    }

    vec![
        HttpRequestSpec::default(),
        HttpRequestSpec {
            name: "Create Post".to_string(),
            method: HttpMethod::Post,
            url: "https://httpbin.org/post".to_string(),
            params: vec![],
            headers: vec![KeyValuePair::new("Content-Type", "application/json")],
            body: "{\n  \"title\": \"devbox-tui\",\n  \"ok\": true\n}".to_string(),
            auth: AuthConfig::None,
            folder: None,
            body_type: BodyType::Raw,
            form_fields: Vec::new(),
        },
    ]
}

pub fn save_collections(items: &[HttpRequestSpec]) {
    let Some(path) = state_file_path() else {
        return;
    };
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = crate::storage::write_atomic(&path, json.as_bytes());
    }
}

pub fn load_folders() -> Vec<String> {
    if let Some(path) = state_dir().map(|d| d.join("http_folders.json"))
        && let Ok(content) = fs::read_to_string(path)
        && let Ok(items) = serde_json::from_str::<Vec<String>>(&content)
    {
        return items;
    }
    Vec::new()
}

pub fn save_folders(folders: &[String]) {
    let Some(dir) = state_dir() else {
        return;
    };
    if let Ok(json) = serde_json::to_string_pretty(folders) {
        let _ = crate::storage::write_atomic(&dir.join("http_folders.json"), json.as_bytes());
    }
}

pub fn format_size(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_method_cycle() {
        assert_eq!(HttpMethod::Get.next(), HttpMethod::Post);
        assert_eq!(HttpMethod::Get.prev(), HttpMethod::Head);
        assert_eq!(HttpMethod::parse("post"), Some(HttpMethod::Post));
        assert_eq!(HttpMethod::parse(" DELETE "), Some(HttpMethod::Delete));
        assert_eq!(HttpMethod::parse("bogus"), None);
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2.0 KB");
    }

    #[test]
    fn test_env_var_substitution() {
        let env = HttpEnvironment {
            name: "dev".to_string(),
            vars: vec![
                KeyValuePair::new("base_url", "http://localhost:8080"),
                KeyValuePair::new("token", "abc999"),
            ],
        };
        let spec = HttpRequestSpec {
            url: "{{base_url}}/api/v1/me".to_string(),
            params: vec![KeyValuePair::new("access_token", "{{token}}")],
            headers: vec![KeyValuePair::new("Authorization", "Bearer {{token}}")],
            auth: AuthConfig::Bearer {
                token: "{{token}}".to_string(),
            },
            body: "{\"t\":\"{{token}}\"}".to_string(),
            ..Default::default()
        };
        let resolved = resolve_spec(&spec, Some(&env));
        assert_eq!(resolved.url, "http://localhost:8080/api/v1/me");
        assert_eq!(resolved.params[0].value, "abc999");
        assert_eq!(resolved.headers[0].value, "Bearer abc999");
        assert_eq!(
            resolved.auth,
            AuthConfig::Bearer {
                token: "abc999".to_string()
            }
        );
        assert_eq!(resolved.body, "{\"t\":\"abc999\"}");

        // Disabled env vars must not be substituted.
        let mut disabled_env = env.clone();
        disabled_env.vars[1].enabled = false;
        let unresolved = resolve_spec(&spec, Some(&disabled_env));
        assert_eq!(unresolved.headers[0].value, "Bearer {{token}}");
    }

    #[test]
    fn test_folder_normalization() {
        assert_eq!(normalize_folder("  "), None);
        assert_eq!(normalize_folder(" / "), None);
        assert_eq!(normalize_folder("My API"), Some("My API".to_string()));
        assert_eq!(
            normalize_folder(" My API / Auth / OAuth "),
            Some("My API/Auth/OAuth".to_string())
        );
        assert_eq!(sanitize_folder_segment(" a/b\\c "), "a-b-c");
    }
}
