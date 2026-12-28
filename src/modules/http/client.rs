use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Instant,
};

use chrono::Utc;
use reqwest::{Method, RequestBuilder};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

const AUTH_PLACEMENT_HEADER: &str = "header";
const AUTH_PLACEMENT_QUERY: &str = "query";
const DEFAULT_REQUEST_NAME: &str = "New Request";
const DEFAULT_URL_PREFIX: &str = "https://";
const DEFAULT_ACCEPT_HEADER: &str = "Accept";
const DEFAULT_ACCEPT_VALUE: &str = "application/json";
const HTTP_PREFIX: &str = "http://";
const HTTPS_PREFIX: &str = "https://";
const CONTENT_TYPE_HEADER: &str = "Content-Type";
const CONTENT_TYPE_OCTET_STREAM: &str = "application/octet-stream";
const DEFAULT_UPLOAD_NAME: &str = "upload";
const HTTP_TIMEOUT_SECS: u64 = 30;
const MAX_VAR_SUBSTITUTION_DEPTH: usize = 8;
const CANCELLED_MSG: &str = "Request cancelled";
const ACTIVE_ENV_FILE_NAME: &str = "http_active_env.json";
const HISTORY_FILE_NAME: &str = "http_history.json";
pub const MAX_HISTORY_ENTRIES: usize = 50;
const BYTES_PER_KB: usize = 1024;
const BYTES_PER_MB: usize = BYTES_PER_KB * 1024;
const SIZE_UNIT_B: &str = "B";
const SIZE_UNIT_KB: &str = "KB";
const SIZE_UNIT_MB: &str = "MB";

/// Shared reqwest client: reuses the TLS context and connection pool across
/// requests instead of rebuilding a client for every send.
static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::Client, String> {
    match HTTP_CLIENT.get() {
        Some(client) => Ok(client),
        None => {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(HTTP_TIMEOUT_SECS))
                .build()
                .map_err(|e| format!("Client error: {e}"))?;
            Ok(HTTP_CLIENT.get_or_init(|| client))
        }
    }
}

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
    /// Disabled in the OpenCollection YAML (`disabled: true`).
    #[serde(default = "default_true")]
    pub disabled: bool,
    /// Query params only: `path` params are substituted into the URL template.
    #[serde(default)]
    pub is_path: bool,
}

fn default_true() -> bool {
    true
}

impl KeyValuePair {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            disabled: false,
            is_path: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthConfig {
    None,
    Inherit,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    ApiKey {
        key: String,
        value: String,
        /// `header` (default) or `query`.
        placement: String,
    },
}

impl AuthConfig {
    pub fn label(&self) -> &'static str {
        match self {
            AuthConfig::None => "None",
            AuthConfig::Inherit => "Inherit",
            AuthConfig::Bearer { .. } => "Bearer",
            AuthConfig::Basic { .. } => "Basic",
            AuthConfig::ApiKey { .. } => "API Key",
        }
    }

    /// Cycle through auth types: None -> Bearer -> Basic -> API Key -> Inherit.
    pub fn next(&self) -> Self {
        match self {
            AuthConfig::None => AuthConfig::Bearer {
                token: String::new(),
            },
            AuthConfig::Bearer { .. } => AuthConfig::Basic {
                username: String::new(),
                password: String::new(),
            },
            AuthConfig::Basic { .. } => AuthConfig::ApiKey {
                key: String::new(),
                value: String::new(),
                placement: AUTH_PLACEMENT_HEADER.to_string(),
            },
            AuthConfig::ApiKey { .. } => AuthConfig::Inherit,
            AuthConfig::Inherit => AuthConfig::None,
        }
    }
}

/// OpenCollection body types (the `http.body.type` value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum BodyType {
    #[default]
    None,
    Json,
    Text,
    Xml,
    Sparql,
    FormUrlEncoded,
    MultipartForm,
    File,
}

impl BodyType {
    pub const ALL: [BodyType; 7] = [
        BodyType::None,
        BodyType::Json,
        BodyType::Text,
        BodyType::Xml,
        BodyType::FormUrlEncoded,
        BodyType::MultipartForm,
        BodyType::File,
    ];

    pub fn yaml_name(self) -> &'static str {
        match self {
            BodyType::None => "none",
            BodyType::Json => "json",
            BodyType::Text => "text",
            BodyType::Xml => "xml",
            BodyType::Sparql => "sparql",
            BodyType::FormUrlEncoded => "form-urlencoded",
            BodyType::MultipartForm => "multipart-form",
            BodyType::File => "file",
        }
    }

    pub fn parse_name(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "json" => BodyType::Json,
            "text" => BodyType::Text,
            "xml" => BodyType::Xml,
            "sparql" => BodyType::Sparql,
            "form-urlencoded" => BodyType::FormUrlEncoded,
            "multipart-form" => BodyType::MultipartForm,
            "file" => BodyType::File,
            _ => BodyType::None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BodyType::None => "None",
            BodyType::Json => "JSON",
            BodyType::Text => "Text",
            BodyType::Xml => "XML",
            BodyType::Sparql => "SPARQL",
            BodyType::FormUrlEncoded => "Form URL Encoded",
            BodyType::MultipartForm => "Multipart Form",
            BodyType::File => "File",
        }
    }

    /// Body types that store their payload in the text editor (`http.body.data`).
    pub fn is_raw(self) -> bool {
        matches!(
            self,
            BodyType::Json | BodyType::Text | BodyType::Xml | BodyType::Sparql
        )
    }

    /// Body types that store a key/value list (`http.body.data[]`).
    pub fn is_kv(self) -> bool {
        matches!(self, BodyType::FormUrlEncoded | BodyType::MultipartForm)
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|b| *b == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|b| *b == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormField {
    pub key: String,
    /// Text value, or file path when `is_file` is true.
    pub value: String,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub is_file: bool,
}

impl FormField {
    pub fn new(key: impl Into<String>, value: impl Into<String>, is_file: bool) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            disabled: false,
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
    /// Raw body text (`json`/`text`/`xml`/`sparql`).
    pub body: String,
    pub auth: AuthConfig,
    /// Folder path inside the collection, e.g. `Some("My API/Auth")`; `None` = root.
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub body_type: BodyType,
    /// Entries of `form-urlencoded` / `multipart-form` bodies.
    #[serde(default)]
    pub form_fields: Vec<FormField>,
    /// `info.seq` ordering hint.
    #[serde(default)]
    pub seq: Option<u32>,
    /// Request-level variables (`runtime.variables`), override environment values.
    #[serde(default)]
    pub vars: Vec<KeyValuePair>,
    /// Request documentation (Markdown text shown in the `doc` pane).
    #[serde(default)]
    pub docs: String,
}

impl Default for HttpRequestSpec {
    fn default() -> Self {
        Self {
            name: DEFAULT_REQUEST_NAME.to_string(),
            method: HttpMethod::Get,
            url: DEFAULT_URL_PREFIX.to_string(),
            params: vec![],
            headers: vec![KeyValuePair::new(
                DEFAULT_ACCEPT_HEADER,
                DEFAULT_ACCEPT_VALUE,
            )],
            body: String::new(),
            auth: AuthConfig::None,
            folder: None,
            body_type: BodyType::None,
            form_fields: Vec::new(),
            seq: None,
            vars: Vec::new(),
            docs: String::new(),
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
    /// Canonical workspace root the request was sent from (added in v2).
    #[serde(default)]
    pub workspace: Option<String>,
    /// Source collection label (useful in aggregated workspaces).
    #[serde(default)]
    pub collection: Option<String>,
}

/// Deterministic variable substitution with bounded recursion so `{{a}}` whose
/// value contains `{{b}}` resolves consistently regardless of HashMap order.
pub fn substitute_vars(input: &str, vars: &HashMap<String, String>) -> String {
    if vars.is_empty() || !input.contains("{{") {
        return input.to_string();
    }
    let mut keys: Vec<&String> = vars.keys().collect();
    keys.sort();
    let mut out = input.to_string();
    for _ in 0..MAX_VAR_SUBSTITUTION_DEPTH {
        let before = out.clone();
        for k in &keys {
            let pattern = format!("{{{{{k}}}}}");
            if out.contains(&pattern) {
                out = out.replace(&pattern, &vars[*k]);
            }
        }
        if out == before || !out.contains("{{") {
            break;
        }
    }
    out
}

pub fn resolve_spec(spec: &HttpRequestSpec, env: Option<&HttpEnvironment>) -> HttpRequestSpec {
    let mut map: HashMap<String, String> = HashMap::new();
    if let Some(env) = env {
        for kv in env.vars.iter().filter(|kv| !kv.disabled) {
            let k = kv.key.trim();
            if !k.is_empty() {
                map.insert(k.to_string(), kv.value.clone());
            }
        }
    }
    // Request-level variables (runtime.variables) override environment values.
    for kv in spec.vars.iter().filter(|kv| !kv.disabled) {
        let k = kv.key.trim();
        if !k.is_empty() {
            map.insert(k.to_string(), kv.value.clone());
        }
    }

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
    for v in &mut resolved.vars {
        v.value = substitute_vars(&v.value, &map);
    }
    resolved.auth = match &spec.auth {
        AuthConfig::None => AuthConfig::None,
        AuthConfig::Inherit => AuthConfig::Inherit,
        AuthConfig::Bearer { token } => AuthConfig::Bearer {
            token: substitute_vars(token, &map),
        },
        AuthConfig::Basic { username, password } => AuthConfig::Basic {
            username: substitute_vars(username, &map),
            password: substitute_vars(password, &map),
        },
        AuthConfig::ApiKey {
            key,
            value,
            placement,
        } => AuthConfig::ApiKey {
            key: substitute_vars(key, &map),
            value: substitute_vars(value, &map),
            placement: placement.clone(),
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
        .filter(|f| !f.disabled && !f.key.trim().is_empty())
    {
        if field.is_file {
            let path = expand_path(&field.value);
            let bytes = tokio::fs::read(&path)
                .await
                .map_err(|e| format!("Failed reading file '{}': {e}", path.display()))?;
            let file_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| DEFAULT_UPLOAD_NAME.to_string());
            let part = reqwest::multipart::Part::bytes(bytes).file_name(file_name);
            form = form.part(field.key.trim().to_string(), part);
        } else {
            form = form.text(field.key.trim().to_string(), field.value.clone());
        }
    }
    Ok(form)
}

fn build_full_url(spec: &HttpRequestSpec) -> Result<String, String> {
    let url_str = spec.url.trim();
    if url_str.is_empty() {
        return Err("URL cannot be empty".to_string());
    }
    let mut full_url = if url_str.starts_with(HTTP_PREFIX) || url_str.starts_with(HTTPS_PREFIX) {
        url_str.to_string()
    } else {
        format!("{DEFAULT_URL_PREFIX}{url_str}")
    };

    // OpenCollection `path` params are substituted into the URL template.
    for p in spec
        .params
        .iter()
        .filter(|p| p.is_path && !p.disabled && !p.key.trim().is_empty())
    {
        let key = p.key.trim();
        full_url = full_url
            .replace(&format!("{{{{{key}}}}}"), p.value.as_str())
            .replace(&format!(":{key}"), p.value.as_str());
    }
    Ok(full_url)
}

fn apply_auth(
    mut req: RequestBuilder,
    auth: &AuthConfig,
    active_params: &mut Vec<(String, String)>,
) -> RequestBuilder {
    match auth {
        AuthConfig::None | AuthConfig::Inherit => {}
        AuthConfig::Bearer { token } if !token.trim().is_empty() => {
            req = req.bearer_auth(token.trim());
        }
        AuthConfig::Basic { username, password } if !username.is_empty() => {
            req = req.basic_auth(username, Some(password));
        }
        AuthConfig::ApiKey {
            key,
            value,
            placement,
        } if !key.trim().is_empty() => {
            if placement.eq_ignore_ascii_case(AUTH_PLACEMENT_QUERY) {
                active_params.push((key.trim().to_string(), value.clone()));
            } else {
                req = req.header(key.trim(), value.as_str());
            }
        }
        _ => {}
    }
    req
}

fn has_body(method: HttpMethod) -> bool {
    !matches!(method, HttpMethod::Get | HttpMethod::Head)
}

fn has_content_type_header(spec: &HttpRequestSpec) -> bool {
    spec.headers.iter().any(|h| {
        !h.disabled
            && h.key.trim().eq_ignore_ascii_case(CONTENT_TYPE_HEADER)
            && !h.value.trim().is_empty()
    })
}

async fn apply_body(
    mut req: RequestBuilder,
    spec: &HttpRequestSpec,
    is_multipart: bool,
    cancel: &CancellationToken,
) -> Result<RequestBuilder, String> {
    if is_multipart {
        let form = build_multipart(&spec.form_fields).await?;
        return Ok(req.multipart(form));
    }
    if !has_body(spec.method) {
        return Ok(req);
    }
    match spec.body_type {
        BodyType::FormUrlEncoded => {
            let pairs: Vec<(String, String)> = spec
                .form_fields
                .iter()
                .filter(|f| !f.disabled && !f.key.trim().is_empty())
                .map(|f| (f.key.trim().to_string(), f.value.clone()))
                .collect();
            Ok(req.form(&pairs))
        }
        BodyType::File => {
            let raw = spec.body.trim();
            if raw.is_empty() {
                return Err("File body path cannot be empty".to_string());
            }
            let path = expand_path(raw);
            let bytes = tokio::select! {
                _ = cancel.cancelled() => return Err(CANCELLED_MSG.to_string()),
                res = tokio::fs::read(&path) => {
                    res.map_err(|e| format!("Failed reading file '{}': {e}", path.display()))?
                }
            };
            if !has_content_type_header(spec) {
                req = req.header(CONTENT_TYPE_HEADER, CONTENT_TYPE_OCTET_STREAM);
            }
            Ok(req.body(bytes))
        }
        _ if !spec.body.trim().is_empty() => Ok(req.body(spec.body.clone())),
        _ => Ok(req),
    }
}

pub async fn execute_request(
    spec: HttpRequestSpec,
    cancel: CancellationToken,
) -> Result<HttpResponseData, String> {
    let full_url = build_full_url(&spec)?;
    let mut req = http_client()?.request(spec.method.to_reqwest(), &full_url);

    let mut active_params: Vec<(String, String)> = spec
        .params
        .iter()
        .filter(|p| !p.is_path && !p.disabled && !p.key.trim().is_empty())
        .map(|p| (p.key.trim().to_string(), p.value.clone()))
        .collect();

    req = apply_auth(req, &spec.auth, &mut active_params);
    if !active_params.is_empty() {
        req = req.query(&active_params);
    }

    let is_multipart = spec.body_type == BodyType::MultipartForm && has_body(spec.method);
    for h in spec
        .headers
        .iter()
        .filter(|h| !h.disabled && !h.key.trim().is_empty())
    {
        // For multipart requests, let reqwest set the Content-Type (with boundary).
        if is_multipart && h.key.trim().eq_ignore_ascii_case(CONTENT_TYPE_HEADER) {
            continue;
        }
        req = req.header(h.key.trim(), h.value.as_str());
    }
    req = apply_body(req, &spec, is_multipart, &cancel).await?;

    let started = Instant::now();
    let resp = tokio::select! {
        _ = cancel.cancelled() => return Err(CANCELLED_MSG.to_string()),
        res = req.send() => res.map_err(|e| format!("Request failed: {e}"))?,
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
        _ = cancel.cancelled() => return Err(CANCELLED_MSG.to_string()),
        res = resp.bytes() => res.map_err(|e| format!("Failed reading body: {e}"))?,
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

/// Stable state key for a workspace root.
pub fn workspace_state_key(root: &Path) -> String {
    crate::storage::canonical_root(root)
        .to_string_lossy()
        .to_string()
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ActiveEnvStore {
    /// Canonical workspace root -> active environment name (`None` = no env).
    #[serde(default)]
    workspaces: HashMap<String, Option<String>>,
    /// Legacy global index kept only to upgrade old single-workspace installs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy_index: Option<usize>,
}

fn load_active_env_store(dir: &Path) -> ActiveEnvStore {
    let Ok(content) = fs::read_to_string(dir.join(ACTIVE_ENV_FILE_NAME)) else {
        return ActiveEnvStore::default();
    };
    if let Ok(store) = serde_json::from_str::<ActiveEnvStore>(&content) {
        return store;
    }
    // Pre-v2 format was a bare `Option<usize>` JSON value.
    ActiveEnvStore {
        legacy_index: serde_json::from_str::<Option<usize>>(&content)
            .ok()
            .flatten(),
        ..Default::default()
    }
}

fn save_active_env_store(dir: &Path, store: &ActiveEnvStore) {
    if let Ok(json) = serde_json::to_string_pretty(store) {
        let _ = crate::storage::write_atomic(&dir.join(ACTIVE_ENV_FILE_NAME), json.as_bytes());
    }
}

/// Resolve the active environment index for `root`, matching by environment
/// name so switching workspaces never selects an unrelated environment.
pub fn load_active_env(root: &Path, environments: &[HttpEnvironment]) -> Option<usize> {
    state_dir()
        .map(|dir| load_active_env_in(&dir, root, environments))
        .unwrap_or(None)
}

fn load_active_env_in(dir: &Path, root: &Path, environments: &[HttpEnvironment]) -> Option<usize> {
    if environments.is_empty() {
        return None;
    }
    let store = load_active_env_store(dir);
    let key = workspace_state_key(root);
    if let Some(name) = store.workspaces.get(&key).and_then(|v| v.as_deref()) {
        return environments
            .iter()
            .position(|env| env.name == name)
            .or_else(|| environments.iter().position(|env| env.name.ends_with(name)));
    }
    // Legacy migration: the old global index is only applied when this
    // workspace has no saved preference yet.
    store.legacy_index.filter(|idx| *idx < environments.len())
}

pub fn save_active_env(root: &Path, env_name: Option<&str>) {
    if let Some(dir) = state_dir() {
        save_active_env_in(&dir, root, env_name);
    }
}

fn save_active_env_in(dir: &Path, root: &Path, env_name: Option<&str>) {
    let mut store = load_active_env_store(dir);
    let key = workspace_state_key(root);
    if let Some(name) = env_name {
        store.workspaces.insert(key, Some(name.to_string()));
    } else {
        store.workspaces.insert(key, None);
    }
    store.legacy_index = None;
    save_active_env_store(dir, &store);
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct HistoryStore {
    /// Canonical workspace root -> history entries for that workspace.
    #[serde(default)]
    by_workspace: HashMap<String, Vec<HttpHistoryEntry>>,
}

fn load_history_store(dir: &Path) -> HistoryStore {
    let Ok(content) = fs::read_to_string(dir.join(HISTORY_FILE_NAME)) else {
        return HistoryStore::default();
    };
    serde_json::from_str::<HistoryStore>(&content).unwrap_or_default()
}

fn save_history_store(dir: &Path, store: &HistoryStore) {
    if let Ok(json) = serde_json::to_string_pretty(store) {
        let _ = crate::storage::write_atomic(&dir.join(HISTORY_FILE_NAME), json.as_bytes());
    }
}

/// Load history belonging to `root`. A legacy flat history array is migrated
/// once into the currently opened workspace so no records are lost.
pub fn load_history(root: &Path) -> Vec<HttpHistoryEntry> {
    state_dir()
        .map(|dir| load_history_in(&dir, root))
        .unwrap_or_default()
}

fn load_history_in(dir: &Path, root: &Path) -> Vec<HttpHistoryEntry> {
    let key = workspace_state_key(root);
    if let Ok(content) = fs::read_to_string(dir.join(HISTORY_FILE_NAME))
        && let Ok(legacy) = serde_json::from_str::<Vec<HttpHistoryEntry>>(&content)
    {
        let migrated: Vec<HttpHistoryEntry> = legacy
            .into_iter()
            .map(|mut item| {
                item.workspace = Some(key.clone());
                item
            })
            .collect();
        let mut store = HistoryStore::default();
        store.by_workspace.insert(key, migrated.clone());
        save_history_store(dir, &store);
        return migrated;
    }
    load_history_store(dir)
        .by_workspace
        .get(&key)
        .cloned()
        .unwrap_or_default()
}

pub fn save_history(root: &Path, items: &[HttpHistoryEntry]) {
    if let Some(dir) = state_dir() {
        save_history_in(&dir, root, items);
    }
}

fn save_history_in(dir: &Path, root: &Path, items: &[HttpHistoryEntry]) {
    let mut store = load_history_store(dir);
    let key = workspace_state_key(root);
    let entries = items
        .iter()
        .take(MAX_HISTORY_ENTRIES)
        .map(|item| {
            let mut item = item.clone();
            item.workspace = Some(key.clone());
            item
        })
        .collect();
    store.by_workspace.insert(key, entries);
    store.by_workspace.retain(|_, v| !v.is_empty());
    save_history_store(dir, &store);
}

pub fn format_size(bytes: usize) -> String {
    if bytes >= BYTES_PER_MB {
        format!("{:.2} {SIZE_UNIT_MB}", bytes as f64 / BYTES_PER_MB as f64)
    } else if bytes >= BYTES_PER_KB {
        format!("{:.1} {SIZE_UNIT_KB}", bytes as f64 / BYTES_PER_KB as f64)
    } else {
        format!("{bytes} {SIZE_UNIT_B}")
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
        disabled_env.vars[1].disabled = true;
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

    #[test]
    fn test_deterministic_nested_var_substitution() {
        let mut vars = HashMap::new();
        vars.insert("host".to_string(), "example.com".to_string());
        vars.insert("base".to_string(), "https://{{host}}".to_string());
        assert_eq!(
            substitute_vars("{{base}}/api", &vars),
            "https://example.com/api"
        );
    }

    #[test]
    fn test_active_env_and_history_are_isolated_per_workspace() {
        let dir = std::env::temp_dir().join(format!("xdeck-http-state-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ws_a = dir.join("ws-a");
        let ws_b = dir.join("ws-b");
        fs::create_dir_all(&ws_a).unwrap();
        fs::create_dir_all(&ws_b).unwrap();
        let envs = vec![
            HttpEnvironment {
                name: "dev".to_string(),
                vars: Vec::new(),
            },
            HttpEnvironment {
                name: "prod".to_string(),
                vars: Vec::new(),
            },
        ];

        save_active_env_in(&dir, &ws_a, Some("prod"));
        save_active_env_in(&dir, &ws_b, Some("dev"));
        assert_eq!(load_active_env_in(&dir, &ws_a, &envs), Some(1));
        assert_eq!(load_active_env_in(&dir, &ws_b, &envs), Some(0));

        let entry_a = HttpHistoryEntry {
            timestamp: "12:00:00".to_string(),
            status: Some(200),
            duration_ms: Some(5),
            error: None,
            spec: HttpRequestSpec {
                name: "A".to_string(),
                ..Default::default()
            },
            workspace: None,
            collection: None,
        };
        let entry_b = HttpHistoryEntry {
            spec: HttpRequestSpec {
                name: "B".to_string(),
                ..Default::default()
            },
            ..entry_a.clone()
        };
        save_history_in(&dir, &ws_a, std::slice::from_ref(&entry_a));
        save_history_in(&dir, &ws_b, &[entry_b]);
        let hist_a = load_history_in(&dir, &ws_a);
        assert_eq!(hist_a.len(), 1);
        assert_eq!(hist_a[0].spec.name, "A");
        assert_eq!(
            hist_a[0].workspace.as_deref(),
            Some(workspace_state_key(&ws_a).as_str())
        );
        assert_eq!(load_history_in(&dir, &ws_b)[0].spec.name, "B");

        // Legacy `http_active_env.json` (bare index) is honored on upgrade.
        fs::write(dir.join(ACTIVE_ENV_FILE_NAME), "1").unwrap();
        assert_eq!(load_active_env_in(&dir, &ws_b, &envs), Some(1));
        // Legacy `http_history.json` (flat array) migrates into the opened workspace.
        let legacy = serde_json::to_string(&vec![entry_a.clone()]).unwrap();
        fs::write(dir.join(HISTORY_FILE_NAME), legacy).unwrap();
        let migrated = load_history_in(&dir, &ws_b);
        assert_eq!(migrated.len(), 1);
        assert_eq!(
            migrated[0].workspace.as_deref(),
            Some(workspace_state_key(&ws_b).as_str())
        );
        assert!(load_history_in(&dir, &ws_a).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_execute_request_file_body_and_auth() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = std::env::temp_dir().join(format!("xdeck-http-exec-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let payload_path = dir.join("payload.bin");
        let payload = b"binary-payload-\x00\x01";
        fs::write(&payload_path, payload).unwrap();

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let (header_end, content_length) = loop {
                let mut chunk = [0u8; 1024];
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0, "client closed connection early");
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&buf[..pos]).to_ascii_lowercase();
                    let len = headers
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .map(|v| v.trim().parse::<usize>().unwrap())
                        .unwrap_or(0);
                    if buf.len() >= pos + 4 + len {
                        break (pos, len);
                    }
                }
            };
            let headers = String::from_utf8_lossy(&buf[..header_end]).to_ascii_lowercase();
            let body = buf[header_end + 4..header_end + 4 + content_length].to_vec();
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}")
                .await
                .unwrap();
            (headers, body)
        });

        let spec = HttpRequestSpec {
            method: HttpMethod::Post,
            url: format!("http://{addr}/upload"),
            body_type: BodyType::File,
            body: payload_path.to_string_lossy().to_string(),
            auth: AuthConfig::Bearer {
                token: "tok123".to_string(),
            },
            ..Default::default()
        };
        let resp = execute_request(spec, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, "{}");
        let (headers, body) = server.await.unwrap();
        assert_eq!(body, payload);
        assert!(headers.contains("authorization: bearer tok123"));
        assert!(headers.contains("content-type: application/octet-stream"));

        let missing = HttpRequestSpec {
            url: format!("http://{addr}/upload"),
            body_type: BodyType::File,
            body: dir.join("missing.bin").to_string_lossy().to_string(),
            method: HttpMethod::Post,
            ..Default::default()
        };
        let err = execute_request(missing, CancellationToken::new())
            .await
            .unwrap_err();
        assert!(err.contains("Failed reading file"), "{err}");

        let _ = fs::remove_dir_all(&dir);
    }
}
