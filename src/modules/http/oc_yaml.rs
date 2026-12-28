//! OpenCollection 1.0 YAML reader/writer for HTTP requests and environments.
//!
//! Requests are stored as one `.yml` file per request inside a directory tree,
//! alongside `opencollection.yml` (collection root) and `folder.yml` (folder metadata).

use crate::modules::http::client::{
    AuthConfig, BodyType, FormField, HttpEnvironment, HttpMethod, HttpRequestSpec, KeyValuePair,
};

// --- YAML structural constants ---
const YAML_INDENT: &str = "  ";
const YAML_LIST_ITEM: &str = "- ";
const YAML_TRUE: &str = "true";
const YAML_BLOCK_SCALAR: &str = "|-";

// --- OpenCollection top-level keys ---
const KEY_OPENCOLLECTION: &str = "opencollection";
const KEY_INFO: &str = "info";
const KEY_HTTP: &str = "http";
const KEY_RUNTIME: &str = "runtime";
const KEY_SETTINGS: &str = "settings";
const KEY_ENVIRONMENTS: &str = "environments";
const KEY_VARIABLES: &str = "variables";
const KEY_NAME: &str = "name";
const KEY_TYPE: &str = "type";
const KEY_SEQ: &str = "seq";
const KEY_METHOD: &str = "method";
const KEY_URL: &str = "url";
const KEY_PARAMS: &str = "params";
const KEY_HEADERS: &str = "headers";
const KEY_BODY: &str = "body";
const KEY_AUTH: &str = "auth";
const KEY_DATA: &str = "data";
const KEY_VALUE: &str = "value";
const KEY_DISABLED: &str = "disabled";
const KEY_TOKEN: &str = "token";
const KEY_USERNAME: &str = "username";
const KEY_PASSWORD: &str = "password";
const KEY_KEY: &str = "key";
const KEY_PLACEMENT: &str = "placement";
const KEY_BEARER: &str = "bearer";
const KEY_BASIC: &str = "basic";
const KEY_APIKEY: &str = "apikey";
const KEY_IS_FILE: &str = "file";
const KEY_DOCS: &str = "docs";
const KEY_REQUEST: &str = "request";

// --- OpenCollection value constants ---
const INFO_TYPE_HTTP: &str = "http";
const AUTH_INHERIT: &str = "inherit";
const AUTH_NONE: &str = "none";
const AUTH_BEARER: &str = "bearer";
const AUTH_BASIC: &str = "basic";
const AUTH_APIKEY: &str = "apikey";
const PARAM_TYPE_PATH: &str = "path";
const PARAM_TYPE_QUERY: &str = "query";
const PLACEMENT_HEADER: &str = "header";
const PLACEMENT_QUERY: &str = "query";

const SETTINGS_BLOCK: &str = "\nsettings:\n  encodeUrl: true\n  timeout: 0\n  followRedirects: true\n  maxRedirects: 5\n  forwardAuthorizationHeader: false\n";

fn indent_of(line: &str) -> usize {
    line.bytes().take_while(|b| *b == b' ').count()
}

fn unquote(raw: &str) -> String {
    let t = raw.trim();
    let quote = t.chars().next();
    if !matches!(quote, Some('"') | Some('\'')) || t.len() < 2 || t.chars().last() != quote {
        return t.to_string();
    }
    let inner = &t[1..t.len() - 1];
    if quote == Some('\'') {
        return inner.replace("''", "'");
    }
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub(crate) fn yaml_quote(s: &str) -> String {
    let needs_quote = s.is_empty()
        || s.chars()
            .any(|c| matches!(c, ':' | '#' | '{' | '}' | '"' | '\'' | '\n' | '\r' | '\t'))
        || s.starts_with(' ')
        || s.ends_with(' ')
        || s.starts_with('-')
        || matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "null" | "yes" | "no"
        );
    if needs_quote {
        let escaped = s
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
        format!("\"{escaped}\"")
    } else {
        s.to_string()
    }
}

fn field(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    let (k, v) = trimmed.split_once(':')?;
    Some((k.trim(), v.trim()))
}

fn parse_http_method(raw: &str) -> HttpMethod {
    HttpMethod::parse(&unquote(raw)).unwrap_or(HttpMethod::Get)
}

fn parse_bool(raw: &str) -> bool {
    unquote(raw).eq_ignore_ascii_case(YAML_TRUE)
}

fn info_field(content: &str, wanted: &str) -> Option<String> {
    let mut in_info = false;
    let mut info_indent = 0usize;
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = indent_of(raw);
        if !in_info {
            if field(raw).is_some_and(|(k, v)| k == KEY_INFO && v.is_empty()) {
                in_info = true;
                info_indent = indent;
            }
            continue;
        }
        if indent <= info_indent {
            break;
        }
        if indent == info_indent + 2
            && let Some((k, v)) = field(raw)
            && k == wanted
        {
            let val = unquote(v);
            if !val.is_empty() {
                return Some(val);
            }
        }
    }
    None
}

pub fn oc_info_name(content: &str) -> Option<String> {
    info_field(content, KEY_NAME)
}

pub fn oc_info_type(content: &str) -> Option<String> {
    info_field(content, KEY_TYPE)
}

pub fn oc_info_seq(content: &str) -> Option<u32> {
    info_field(content, KEY_SEQ).and_then(|s| s.parse().ok())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthSub {
    None,
    Bearer,
    Basic,
    ApiKey,
}

/// Shared parser for OpenCollection `auth:` blocks, used both by request files
/// (`http.auth`) and by collection / folder defaults (`request.auth`).
#[derive(Debug)]
struct AuthBlock {
    auth: AuthConfig,
    sub: AuthSub,
    basic_user: String,
    basic_pass: String,
    api_key: String,
    api_value: String,
    api_placement: String,
}

impl AuthBlock {
    fn new() -> Self {
        Self {
            auth: AuthConfig::Inherit,
            sub: AuthSub::None,
            basic_user: String::new(),
            basic_pass: String::new(),
            api_key: String::new(),
            api_value: String::new(),
            api_placement: PLACEMENT_HEADER.to_string(),
        }
    }

    /// `indent` is relative to the `auth:` key line (children are >= 2).
    fn handle_line(&mut self, indent: usize, raw: &str) {
        let Some((k, v)) = field(raw) else {
            return;
        };
        if indent == 2 {
            match k {
                KEY_TYPE => {
                    self.auth = parse_auth_name(&unquote(v));
                    self.sub = match &self.auth {
                        AuthConfig::Bearer { .. } => AuthSub::Bearer,
                        AuthConfig::Basic { .. } => AuthSub::Basic,
                        AuthConfig::ApiKey { .. } => AuthSub::ApiKey,
                        _ => AuthSub::None,
                    };
                }
                KEY_BEARER if v.is_empty() => self.sub = AuthSub::Bearer,
                KEY_BASIC if v.is_empty() => self.sub = AuthSub::Basic,
                KEY_APIKEY if v.is_empty() => self.sub = AuthSub::ApiKey,
                _ => {}
            }
        }
        match self.sub {
            AuthSub::Bearer => {
                if k == KEY_TOKEN {
                    self.auth = AuthConfig::Bearer { token: unquote(v) };
                }
            }
            AuthSub::Basic => match k {
                KEY_USERNAME => self.basic_user = unquote(v),
                KEY_PASSWORD => self.basic_pass = unquote(v),
                _ => {}
            },
            AuthSub::ApiKey => match k {
                KEY_KEY => self.api_key = unquote(v),
                KEY_VALUE => self.api_value = unquote(v),
                KEY_PLACEMENT => self.api_placement = unquote(v),
                _ => {}
            },
            AuthSub::None if indent == 2 => match k {
                KEY_TOKEN if !v.is_empty() => {
                    self.auth = AuthConfig::Bearer { token: unquote(v) };
                }
                KEY_USERNAME => {
                    self.basic_user = unquote(v);
                    self.auth = AuthConfig::Basic {
                        username: self.basic_user.clone(),
                        password: self.basic_pass.clone(),
                    };
                }
                KEY_PASSWORD => {
                    self.basic_pass = unquote(v);
                    self.auth = AuthConfig::Basic {
                        username: self.basic_user.clone(),
                        password: self.basic_pass.clone(),
                    };
                }
                KEY_KEY => {
                    self.api_key = unquote(v);
                    self.auth = AuthConfig::ApiKey {
                        key: self.api_key.clone(),
                        value: self.api_value.clone(),
                        placement: self.api_placement.clone(),
                    };
                }
                KEY_VALUE if !v.is_empty() => {
                    self.api_value = unquote(v);
                    self.auth = AuthConfig::ApiKey {
                        key: self.api_key.clone(),
                        value: self.api_value.clone(),
                        placement: self.api_placement.clone(),
                    };
                }
                KEY_PLACEMENT => {
                    self.api_placement = unquote(v);
                    self.auth = AuthConfig::ApiKey {
                        key: self.api_key.clone(),
                        value: self.api_value.clone(),
                        placement: self.api_placement.clone(),
                    };
                }
                _ => {}
            },
            AuthSub::None => {}
        }
        match self.sub {
            AuthSub::Basic => {
                self.auth = AuthConfig::Basic {
                    username: self.basic_user.clone(),
                    password: self.basic_pass.clone(),
                };
            }
            AuthSub::ApiKey => {
                self.auth = AuthConfig::ApiKey {
                    key: self.api_key.clone(),
                    value: self.api_value.clone(),
                    placement: self.api_placement.clone(),
                };
            }
            AuthSub::Bearer | AuthSub::None => {}
        }
    }
}

/// Parse a collection / folder default auth from the top-level `request:` block
/// of `opencollection.yml` or `folder.yml`. Returns `None` when no explicit
/// `auth` is declared, so callers can keep walking up to parent folders.
pub fn parse_oc_default_auth(content: &str) -> Option<AuthConfig> {
    let mut in_request = false;
    let mut request_indent = 0usize;
    let mut found = None;
    let mut block: Option<AuthBlock> = None;
    let mut auth_indent = 0usize;

    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = indent_of(raw);
        if indent == 0 {
            if let Some(auth) = block.take() {
                found = Some(auth.auth);
            }
            in_request = field(raw).is_some_and(|(k, v)| k == KEY_REQUEST && v.is_empty());
            request_indent = indent;
            continue;
        }
        if !in_request || indent <= request_indent {
            continue;
        }
        if let Some(active) = block.as_mut() {
            if indent > auth_indent {
                active.handle_line(indent - auth_indent, raw);
                continue;
            }
            found = Some(active.auth.clone());
            block = None;
        }
        if indent == request_indent + 2
            && let Some((k, v)) = field(raw)
            && k == KEY_AUTH
        {
            let val = unquote(v);
            if val.is_empty() {
                auth_indent = indent;
                // Nested fields start at `auth_indent + 2`, i.e. relative indent 2.
                block = Some(AuthBlock::new());
            } else {
                found = Some(parse_auth_name(&val));
            }
        }
    }
    if let Some(auth) = block {
        found = Some(auth.auth);
    }
    found
}

pub fn parse_oc_env_yml(content: &str, fallback_name: &str) -> Option<HttpEnvironment> {
    let mut name: Option<String> = None;
    let mut vars: Vec<KeyValuePair> = Vec::new();
    let mut in_vars = false;
    let mut cur_name: Option<String> = None;
    let mut cur_val = String::new();
    let mut cur_disabled = false;

    let flush = |vars: &mut Vec<KeyValuePair>,
                 cur_name: &mut Option<String>,
                 cur_val: &mut String,
                 cur_disabled: &mut bool| {
        if let Some(k) = cur_name.take()
            && !k.is_empty()
        {
            let mut kv = KeyValuePair::new(k, std::mem::take(cur_val));
            kv.disabled = *cur_disabled;
            vars.push(kv);
        }
        *cur_val = String::new();
        *cur_disabled = false;
    };

    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = indent_of(raw);
        if indent == 0 {
            if in_vars {
                flush(&mut vars, &mut cur_name, &mut cur_val, &mut cur_disabled);
                in_vars = false;
            }
            if let Some((k, v)) = field(raw) {
                match k {
                    KEY_VARIABLES if v.is_empty() => in_vars = true,
                    KEY_NAME => name = Some(unquote(v)),
                    _ => {}
                }
            }
            continue;
        }
        if in_vars && indent > 0 {
            if let Some(rest) = trimmed.strip_prefix(YAML_LIST_ITEM) {
                flush(&mut vars, &mut cur_name, &mut cur_val, &mut cur_disabled);
                if let Some((k, v)) = field(rest)
                    && k == KEY_NAME
                {
                    cur_name = Some(unquote(v));
                }
            } else if let Some((k, v)) = field(raw) {
                match k {
                    KEY_NAME => cur_name = Some(unquote(v)),
                    KEY_VALUE => cur_val = unquote(v),
                    KEY_DISABLED => cur_disabled = parse_bool(v),
                    _ => {}
                }
            }
        }
    }
    flush(&mut vars, &mut cur_name, &mut cur_val, &mut cur_disabled);

    if vars.is_empty() {
        None
    } else {
        Some(HttpEnvironment {
            name: name
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| fallback_name.to_string()),
            vars,
        })
    }
}

pub fn parse_oc_request_yml(content: &str, fallback_name: &str) -> Result<HttpRequestSpec, String> {
    let mut name = oc_info_name(content).unwrap_or_else(|| fallback_name.to_string());
    if name.trim().is_empty() {
        name = fallback_name.to_string();
    }
    let seq = oc_info_seq(content);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Section {
        None,
        Info,
        Http,
        Runtime,
        Settings,
        Other,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum HttpSub {
        None,
        Params,
        Headers,
        Body,
        BodyDataBlock { indent: usize },
        BodyDataList,
        Auth,
    }

    let mut section = Section::None;
    let mut sub = HttpSub::None;
    let mut method = HttpMethod::Get;
    let mut url = String::new();
    let mut headers: Vec<KeyValuePair> = Vec::new();
    let mut params: Vec<KeyValuePair> = Vec::new();
    let mut vars: Vec<KeyValuePair> = Vec::new();
    let mut form_fields: Vec<FormField> = Vec::new();
    let mut body = String::new();
    let mut body_type = BodyType::None;
    let mut auth = AuthConfig::Inherit;

    // Pending KV list item: (key, value, disabled, is_path)
    let mut cur_kv: Option<(String, String, bool, bool)> = None;
    // Pending form field item: (key, value, disabled, is_file)
    let mut cur_field: Option<(String, String, bool, bool)> = None;
    let mut data_lines: Vec<String> = Vec::new();
    let mut auth_block = AuthBlock::new();
    let mut in_runtime_vars = false;
    let mut in_docs = false;
    let mut docs = String::new();
    let mut docs_lines: Vec<String> = Vec::new();

    let flush_kv = |sub: HttpSub,
                    cur_kv: &mut Option<(String, String, bool, bool)>,
                    headers: &mut Vec<KeyValuePair>,
                    params: &mut Vec<KeyValuePair>| {
        if let Some((k, v, disabled, is_path)) = cur_kv.take()
            && !k.is_empty()
        {
            let mut kv = KeyValuePair::new(k, v);
            kv.disabled = disabled;
            kv.is_path = is_path;
            match sub {
                HttpSub::Headers => headers.push(kv),
                HttpSub::Params => params.push(kv),
                _ => {}
            }
        }
    };

    let flush_field = |cur_field: &mut Option<(String, String, bool, bool)>,
                       form_fields: &mut Vec<FormField>| {
        if let Some((k, v, disabled, is_file)) = cur_field.take()
            && !k.is_empty()
        {
            let mut item = FormField::new(k, v, is_file);
            item.disabled = disabled;
            form_fields.push(item);
        }
    };

    for raw in content.lines() {
        let indent = indent_of(raw);
        let trimmed = raw.trim();

        if in_docs && indent == 0 && !trimmed.is_empty() {
            in_docs = false;
            while docs_lines.last().is_some_and(|l| l.is_empty()) {
                docs_lines.pop();
            }
            docs = docs_lines.join("\n");
            docs_lines.clear();
        }
        if in_docs {
            if trimmed.is_empty() {
                docs_lines.push(String::new());
            } else {
                docs_lines.push(raw.strip_prefix(YAML_INDENT).unwrap_or(raw).to_string());
            }
            continue;
        }

        if let HttpSub::BodyDataBlock {
            indent: block_indent,
        } = sub
        {
            if !trimmed.is_empty() && indent <= block_indent {
                body = data_lines.join("\n");
                data_lines.clear();
                sub = HttpSub::Body;
            } else {
                let stripped = if raw.len() >= block_indent + 2 {
                    &raw[block_indent + 2..]
                } else {
                    trimmed
                };
                data_lines.push(stripped.to_string());
                continue;
            }
        }

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if indent == 0 {
            if in_runtime_vars {
                if let Some((k, v, disabled, _)) = cur_kv.take()
                    && !k.is_empty()
                {
                    let mut kv = KeyValuePair::new(k, v);
                    kv.disabled = disabled;
                    vars.push(kv);
                }
            } else {
                flush_kv(sub, &mut cur_kv, &mut headers, &mut params);
            }
            flush_field(&mut cur_field, &mut form_fields);
            sub = HttpSub::None;
            in_runtime_vars = false;
            section = match field(raw) {
                Some((KEY_INFO, "")) => Section::Info,
                Some((KEY_HTTP, "")) => Section::Http,
                Some((KEY_RUNTIME, "")) => Section::Runtime,
                Some((KEY_SETTINGS, "")) => Section::Settings,
                Some((KEY_DOCS, v)) => {
                    docs_lines.clear();
                    if v.is_empty() || v.starts_with('|') || v.starts_with('>') {
                        in_docs = true;
                    } else {
                        docs = unquote(v);
                    }
                    Section::Other
                }
                _ => Section::Other,
            };
            continue;
        }

        match section {
            Section::Info | Section::Runtime => {
                if indent == 2
                    && field(raw).is_some_and(|(k, v)| k == KEY_VARIABLES && v.is_empty())
                {
                    in_runtime_vars = true;
                    continue;
                }
                if section == Section::Runtime && in_runtime_vars {
                    if let Some(rest) = trimmed.strip_prefix(YAML_LIST_ITEM) {
                        if let Some((k, v, disabled, _)) = cur_kv.take()
                            && !k.is_empty()
                        {
                            let mut kv = KeyValuePair::new(k, v);
                            kv.disabled = disabled;
                            vars.push(kv);
                        }
                        if let Some((k, v)) = field(rest)
                            && k == KEY_NAME
                        {
                            cur_kv = Some((unquote(v), String::new(), false, false));
                        }
                    } else if let Some((k, v)) = field(raw)
                        && let Some(kv) = cur_kv.as_mut()
                    {
                        match k {
                            KEY_NAME => kv.0 = unquote(v),
                            KEY_VALUE => kv.1 = unquote(v),
                            KEY_DISABLED => kv.2 = parse_bool(v),
                            _ => {}
                        }
                    }
                }
            }
            Section::Http => {
                if indent == 2 {
                    flush_kv(sub, &mut cur_kv, &mut headers, &mut params);
                    flush_field(&mut cur_field, &mut form_fields);
                    sub = HttpSub::None;
                    if let Some((k, v)) = field(raw) {
                        match k {
                            KEY_METHOD => method = parse_http_method(v),
                            KEY_URL => url = unquote(v),
                            KEY_PARAMS if v.is_empty() => sub = HttpSub::Params,
                            KEY_HEADERS if v.is_empty() => sub = HttpSub::Headers,
                            KEY_BODY if v.is_empty() => sub = HttpSub::Body,
                            KEY_AUTH => {
                                let val = unquote(v);
                                if val.is_empty() {
                                    auth_block = AuthBlock::new();
                                    sub = HttpSub::Auth;
                                } else {
                                    auth = parse_auth_name(&val);
                                }
                            }
                            _ => {}
                        }
                    }
                    continue;
                }

                match sub {
                    HttpSub::Params | HttpSub::Headers => {
                        if let Some(rest) = trimmed.strip_prefix(YAML_LIST_ITEM) {
                            flush_kv(sub, &mut cur_kv, &mut headers, &mut params);
                            if let Some((k, v)) = field(rest)
                                && k == KEY_NAME
                            {
                                cur_kv = Some((unquote(v), String::new(), false, false));
                            }
                        } else if let Some((k, v)) = field(raw)
                            && let Some(kv) = cur_kv.as_mut()
                        {
                            match k {
                                KEY_NAME => kv.0 = unquote(v),
                                KEY_VALUE => kv.1 = unquote(v),
                                KEY_DISABLED => kv.2 = parse_bool(v),
                                KEY_TYPE => kv.3 = unquote(v).eq_ignore_ascii_case(PARAM_TYPE_PATH),
                                _ => {}
                            }
                        }
                    }
                    HttpSub::Body => {
                        if let Some((k, v)) = field(raw) {
                            match k {
                                KEY_TYPE => body_type = BodyType::parse_name(&unquote(v)),
                                KEY_DATA => {
                                    if v.starts_with('|') || v.starts_with('>') {
                                        sub = HttpSub::BodyDataBlock { indent };
                                        data_lines.clear();
                                    } else if v.is_empty() && body_type.is_kv() {
                                        sub = HttpSub::BodyDataList;
                                    } else {
                                        body = unquote(v);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    HttpSub::BodyDataList => {
                        if let Some(rest) = trimmed.strip_prefix(YAML_LIST_ITEM) {
                            flush_field(&mut cur_field, &mut form_fields);
                            if let Some((k, v)) = field(rest)
                                && k == KEY_NAME
                            {
                                cur_field = Some((unquote(v), String::new(), false, false));
                            }
                        } else if let Some((k, v)) = field(raw)
                            && let Some(item) = cur_field.as_mut()
                        {
                            match k {
                                KEY_NAME => item.0 = unquote(v),
                                KEY_VALUE => item.1 = unquote(v),
                                KEY_DISABLED => item.2 = parse_bool(v),
                                KEY_TYPE => item.3 = unquote(v).eq_ignore_ascii_case(KEY_IS_FILE),
                                _ => {}
                            }
                        }
                    }
                    HttpSub::Auth => {
                        auth_block.handle_line(indent - 2, raw);
                        auth = auth_block.auth.clone();
                    }
                    HttpSub::None | HttpSub::BodyDataBlock { .. } => {}
                }
            }
            Section::None | Section::Settings | Section::Other => {}
        }
    }

    if in_docs {
        while docs_lines.last().is_some_and(|l| l.is_empty()) {
            docs_lines.pop();
        }
        docs = docs_lines.join("\n");
    }
    if !data_lines.is_empty() {
        body = data_lines.join("\n");
    }
    if in_runtime_vars {
        if let Some((k, v, disabled, _)) = cur_kv.take()
            && !k.is_empty()
        {
            let mut kv = KeyValuePair::new(k, v);
            kv.disabled = disabled;
            vars.push(kv);
        }
    } else {
        flush_kv(sub, &mut cur_kv, &mut headers, &mut params);
    }
    flush_field(&mut cur_field, &mut form_fields);

    if url.trim().is_empty() {
        return Err("Invalid OpenCollection YAML: missing http.url".to_string());
    }

    Ok(HttpRequestSpec {
        name,
        method,
        url,
        params,
        headers,
        body,
        auth,
        folder: None,
        body_type,
        form_fields,
        seq,
        vars,
        docs,
    })
}

fn parse_auth_name(name: &str) -> AuthConfig {
    match name.trim().to_ascii_lowercase().as_str() {
        AUTH_NONE => AuthConfig::None,
        AUTH_BEARER => AuthConfig::Bearer {
            token: String::new(),
        },
        AUTH_BASIC => AuthConfig::Basic {
            username: String::new(),
            password: String::new(),
        },
        AUTH_APIKEY => AuthConfig::ApiKey {
            key: String::new(),
            value: String::new(),
            placement: PLACEMENT_HEADER.to_string(),
        },
        _ => AuthConfig::Inherit,
    }
}

pub fn to_oc_request_yml(spec: &HttpRequestSpec) -> String {
    let mut out = String::new();
    out.push_str(KEY_INFO);
    out.push_str(":\n");
    out.push_str(&format!(
        "{YAML_INDENT}{KEY_NAME}: {}\n",
        yaml_quote(&spec.name)
    ));
    out.push_str(&format!("{YAML_INDENT}{KEY_TYPE}: {INFO_TYPE_HTTP}\n"));
    out.push_str(&format!(
        "{YAML_INDENT}{KEY_SEQ}: {}\n",
        spec.seq.unwrap_or(1)
    ));
    out.push('\n');

    out.push_str(KEY_HTTP);
    out.push_str(":\n");
    out.push_str(&format!(
        "{YAML_INDENT}{KEY_METHOD}: {}\n",
        spec.method.as_str()
    ));
    out.push_str(&format!(
        "{YAML_INDENT}{KEY_URL}: {}\n",
        yaml_quote(&spec.url)
    ));

    let params: Vec<&KeyValuePair> = spec
        .params
        .iter()
        .filter(|p| !p.key.trim().is_empty())
        .collect();
    if !params.is_empty() {
        out.push_str(&format!("{YAML_INDENT}{KEY_PARAMS}:\n"));
        for p in params {
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_LIST_ITEM}{KEY_NAME}: {}\n",
                yaml_quote(p.key.trim())
            ));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_VALUE}: {}\n",
                yaml_quote(&p.value)
            ));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_TYPE}: {}\n",
                if p.is_path {
                    PARAM_TYPE_PATH
                } else {
                    PARAM_TYPE_QUERY
                }
            ));
            if p.disabled {
                out.push_str(&format!(
                    "{YAML_INDENT}{YAML_INDENT}{KEY_DISABLED}: {YAML_TRUE}\n"
                ));
            }
        }
    }

    let headers: Vec<&KeyValuePair> = spec
        .headers
        .iter()
        .filter(|h| !h.key.trim().is_empty())
        .collect();
    if !headers.is_empty() {
        out.push_str(&format!("{YAML_INDENT}{KEY_HEADERS}:\n"));
        for h in headers {
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_LIST_ITEM}{KEY_NAME}: {}\n",
                yaml_quote(h.key.trim())
            ));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_VALUE}: {}\n",
                yaml_quote(&h.value)
            ));
            if h.disabled {
                out.push_str(&format!(
                    "{YAML_INDENT}{YAML_INDENT}{KEY_DISABLED}: {YAML_TRUE}\n"
                ));
            }
        }
    }

    let has_body = !matches!(spec.method, HttpMethod::Get | HttpMethod::Head)
        && (spec.body_type != BodyType::None
            || !spec.body.trim().is_empty()
            || !spec.form_fields.is_empty());
    if has_body {
        out.push_str(&format!("{YAML_INDENT}{KEY_BODY}:\n"));
        out.push_str(&format!(
            "{YAML_INDENT}{YAML_INDENT}{KEY_TYPE}: {}\n",
            spec.body_type.yaml_name()
        ));
        match spec.body_type {
            BodyType::FormUrlEncoded | BodyType::MultipartForm => {
                out.push_str(&format!("{YAML_INDENT}{YAML_INDENT}{KEY_DATA}:\n"));
                for f in spec.form_fields.iter().filter(|f| !f.key.trim().is_empty()) {
                    out.push_str(&format!(
                        "{YAML_INDENT}{YAML_INDENT}{YAML_LIST_ITEM}{KEY_NAME}: {}\n",
                        yaml_quote(f.key.trim())
                    ));
                    out.push_str(&format!(
                        "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_VALUE}: {}\n",
                        yaml_quote(&f.value)
                    ));
                    if f.is_file {
                        out.push_str(&format!(
                            "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_TYPE}: {KEY_IS_FILE}\n"
                        ));
                    }
                    if f.disabled {
                        out.push_str(&format!(
                            "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_DISABLED}: {YAML_TRUE}\n"
                        ));
                    }
                }
            }
            BodyType::File => {
                out.push_str(&format!(
                    "{YAML_INDENT}{YAML_INDENT}{KEY_DATA}: {}\n",
                    yaml_quote(&spec.body)
                ));
            }
            _ if !spec.body.is_empty() => {
                out.push_str(&format!(
                    "{YAML_INDENT}{YAML_INDENT}{KEY_DATA}: {YAML_BLOCK_SCALAR}\n"
                ));
                for line in spec.body.lines() {
                    out.push_str(YAML_INDENT);
                    out.push_str(YAML_INDENT);
                    out.push_str(YAML_INDENT);
                    out.push_str(line);
                    out.push('\n');
                }
            }
            _ => {}
        }
    }

    match &spec.auth {
        AuthConfig::None => {
            out.push_str(&format!("{YAML_INDENT}{KEY_AUTH}: {AUTH_NONE}\n"));
        }
        AuthConfig::Inherit => {
            out.push_str(&format!("{YAML_INDENT}{KEY_AUTH}: {AUTH_INHERIT}\n"));
        }
        AuthConfig::Bearer { token } => {
            out.push_str(&format!("{YAML_INDENT}{KEY_AUTH}:\n"));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_TYPE}: {AUTH_BEARER}\n"
            ));
            out.push_str(&format!("{YAML_INDENT}{YAML_INDENT}{KEY_BEARER}:\n"));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_TOKEN}: {}\n",
                yaml_quote(token)
            ));
        }
        AuthConfig::Basic { username, password } => {
            out.push_str(&format!("{YAML_INDENT}{KEY_AUTH}:\n"));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_TYPE}: {AUTH_BASIC}\n"
            ));
            out.push_str(&format!("{YAML_INDENT}{YAML_INDENT}{KEY_BASIC}:\n"));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_USERNAME}: {}\n",
                yaml_quote(username)
            ));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_PASSWORD}: {}\n",
                yaml_quote(password)
            ));
        }
        AuthConfig::ApiKey {
            key,
            value,
            placement,
        } => {
            out.push_str(&format!("{YAML_INDENT}{KEY_AUTH}:\n"));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_TYPE}: {AUTH_APIKEY}\n"
            ));
            out.push_str(&format!("{YAML_INDENT}{YAML_INDENT}{KEY_APIKEY}:\n"));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_KEY}: {}\n",
                yaml_quote(key)
            ));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_VALUE}: {}\n",
                yaml_quote(value)
            ));
            let placement = if placement.eq_ignore_ascii_case(PLACEMENT_QUERY) {
                PLACEMENT_QUERY
            } else {
                PLACEMENT_HEADER
            };
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{YAML_INDENT}{KEY_PLACEMENT}: {placement}\n"
            ));
        }
    }

    let vars: Vec<&KeyValuePair> = spec
        .vars
        .iter()
        .filter(|v| !v.key.trim().is_empty())
        .collect();
    if !vars.is_empty() {
        out.push('\n');
        out.push_str(KEY_RUNTIME);
        out.push_str(":\n");
        out.push_str(&format!("{YAML_INDENT}{KEY_VARIABLES}:\n"));
        for v in vars {
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_LIST_ITEM}{KEY_NAME}: {}\n",
                yaml_quote(v.key.trim())
            ));
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_VALUE}: {}\n",
                yaml_quote(&v.value)
            ));
            if v.disabled {
                out.push_str(&format!(
                    "{YAML_INDENT}{YAML_INDENT}{KEY_DISABLED}: {YAML_TRUE}\n"
                ));
            }
        }
    }

    if !spec.docs.trim().is_empty() {
        out.push('\n');
        out.push_str(KEY_DOCS);
        out.push_str(": ");
        out.push_str(YAML_BLOCK_SCALAR);
        out.push('\n');
        for line in spec.docs.trim_end().lines() {
            if line.is_empty() {
                out.push('\n');
            } else {
                out.push_str(YAML_INDENT);
                out.push_str(line);
                out.push('\n');
            }
        }
    }

    out.push_str(SETTINGS_BLOCK);
    out
}

pub fn to_oc_env_yml(env: &HttpEnvironment) -> String {
    let mut out = format!("{KEY_NAME}: {}\n", yaml_quote(&env.name));
    out.push_str(&format!("{KEY_VARIABLES}:\n"));
    for v in &env.vars {
        if v.key.trim().is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{YAML_INDENT}{YAML_LIST_ITEM}{KEY_NAME}: {}\n",
            yaml_quote(v.key.trim())
        ));
        out.push_str(&format!(
            "{YAML_INDENT}{YAML_INDENT}{KEY_VALUE}: {}\n",
            yaml_quote(&v.value)
        ));
        if v.disabled {
            out.push_str(&format!(
                "{YAML_INDENT}{YAML_INDENT}{KEY_DISABLED}: {YAML_TRUE}\n"
            ));
        }
    }
    out
}

pub fn to_oc_collection_yml(name: &str) -> String {
    format!(
        "{KEY_OPENCOLLECTION}: 1.0.0\n\n{KEY_INFO}:\n{YAML_INDENT}{KEY_NAME}: {}\n",
        yaml_quote(name)
    )
}

pub fn is_oc_request_file(content: &str) -> bool {
    oc_info_type(content)
        .map(|t| t.eq_ignore_ascii_case(INFO_TYPE_HTTP))
        .unwrap_or(false)
        && content
            .lines()
            .any(|l| l.trim_start().starts_with(KEY_HTTP))
}

pub const OC_FILE_NAME: &str = "opencollection.yml";
pub const FOLDER_FILE_NAME: &str = "folder.yml";
pub const ENV_DIR_NAME: &str = KEY_ENVIRONMENTS;
pub const IGNORED_DIRS: [&str; 2] = [".git", "node_modules"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_java_lab_style_request() {
        let yml = r#"info:
  name: createUser
  type: http
  seq: 1
  tags:
    - validation-controller

http:
  method: POST
  url: "{{baseUrl}}/api/validation/users"
  params:
    - name: id
      value: "1"
      type: path
  headers:
    - name: Accept-Language
      value: en-US
      disabled: true
  body:
    type: json
    data: |-
      {
        "username": "alice"
      }
  auth: inherit

settings:
  encodeUrl: true

examples:
  - name: 200 Response
    request:
      url: "{{baseUrl}}/api/validation/other"
      method: DELETE
"#;
        let spec = parse_oc_request_yml(yml, "fallback").unwrap();
        assert_eq!(spec.name, "createUser");
        assert_eq!(spec.seq, Some(1));
        assert_eq!(spec.method, HttpMethod::Post);
        assert_eq!(spec.url, "{{baseUrl}}/api/validation/users");
        assert_eq!(spec.params.len(), 1);
        assert!(spec.params[0].is_path);
        assert_eq!(spec.headers.len(), 1);
        assert!(spec.headers[0].disabled);
        assert_eq!(spec.body_type, BodyType::Json);
        assert!(spec.body.contains("\"alice\""));
        assert!(spec.docs.is_empty());
        assert_eq!(spec.auth, AuthConfig::Inherit);
    }

    #[test]
    fn test_roundtrip_request_with_auth_and_vars() {
        let spec = HttpRequestSpec {
            name: "Api Key Demo".to_string(),
            method: HttpMethod::Put,
            url: "https://example.com/api".to_string(),
            params: vec![KeyValuePair::new("q", "hello")],
            headers: vec![KeyValuePair::new("Accept", "application/json")],
            body: "{\"a\":1}".to_string(),
            body_type: BodyType::Json,
            form_fields: Vec::new(),
            auth: AuthConfig::ApiKey {
                key: "X-Key".to_string(),
                value: "secret".to_string(),
                placement: PLACEMENT_QUERY.to_string(),
            },
            seq: Some(3),
            vars: vec![KeyValuePair::new("token", "abc")],
            folder: None,
            docs: "## 用户列表\n- 分页参数 page\n- 返回 JSON".to_string(),
        };
        let yml = to_oc_request_yml(&spec);
        assert!(yml.contains("docs: |-\n  ## 用户列表\n  - 分页参数 page\n  - 返回 JSON"));
        let parsed = parse_oc_request_yml(&yml, "fallback").unwrap();
        assert_eq!(parsed.docs, spec.docs);
        assert_eq!(parsed.name, spec.name);
        assert_eq!(parsed.method, spec.method);
        assert_eq!(parsed.url, spec.url);
        assert_eq!(parsed.body_type, BodyType::Json);
        assert_eq!(parsed.body, spec.body);
        assert_eq!(parsed.auth, spec.auth);
        assert_eq!(parsed.seq, Some(3));
        assert_eq!(parsed.vars.len(), 1);
        assert_eq!(parsed.vars[0].key, "token");
    }

    #[test]
    fn test_parse_env_and_folder_metadata() {
        let env = parse_oc_env_yml(
            "name: dev\nvariables:\n  - name: baseUrl\n    value: 127.0.0.1:18091\n    description: \"\"\n",
            "fallback",
        )
        .unwrap();
        assert_eq!(env.name, "dev");
        assert_eq!(env.vars[0].key, "baseUrl");
        assert_eq!(env.vars[0].value, "127.0.0.1:18091");
        assert_eq!(
            oc_info_name("info:\n  name: java-lab\n  type: collection\n"),
            Some("java-lab".to_string())
        );
        assert!(is_oc_request_file(
            "info:\n  name: enable\n  type: http\n\nhttp:\n  method: GET\n"
        ));
        assert!(!is_oc_request_file("info:\n  name: web\n  type: folder\n"));
    }

    #[test]
    fn test_generated_code_link_marker_roundtrip() {
        let file = "spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/SysUserController.java";
        let yml = format!(
            "info:\n  name: list\n  type: http\n  seq: 1\n  tags:\n    - sys-user-controller\n\nhttp:\n  method: GET\n  url: \"{{{{baseUrl}}}}/sysUsers\"\n  auth: inherit\n\ndocs: |-\n  <!-- x-code {{\"file\":\"{file}\",\"line\":36,\"symbol\":\"list\"}} -->\n\nsettings:\n  encodeUrl: true\n"
        );
        let spec = parse_oc_request_yml(&yml, "fallback").unwrap();
        let link = crate::modules::http::code_link::parse_doc_link(&spec.docs).unwrap();
        assert_eq!(link.file, file);
        assert_eq!(link.line, Some(36));
        assert_eq!(link.symbol.as_deref(), Some("list"));
        assert!(!link.manual);

        let rendered = to_oc_request_yml(&spec);
        assert!(rendered.contains("docs: |-\n  <!-- x-code "));
        let reparsed = parse_oc_request_yml(&rendered, "fallback").unwrap();
        assert_eq!(reparsed.docs, spec.docs);
    }

    #[test]
    fn test_none_auth_roundtrip_and_default_auth_parsing() {
        let spec = HttpRequestSpec {
            auth: AuthConfig::None,
            ..Default::default()
        };
        let yml = to_oc_request_yml(&spec);
        assert!(yml.contains("  auth: none\n"));
        assert_eq!(
            parse_oc_request_yml(&yml, "fallback").unwrap().auth,
            AuthConfig::None
        );

        let collection = "opencollection: 1.0.0\n\ninfo:\n  name: demo\n\nrequest:\n  auth:\n    type: bearer\n    bearer:\n      token: \"{{token}}\"\n";
        assert_eq!(
            parse_oc_default_auth(collection),
            Some(AuthConfig::Bearer {
                token: "{{token}}".to_string()
            })
        );
        assert_eq!(
            parse_oc_default_auth("info:\n  name: sub\n  type: folder\n\nrequest:\n  auth: none\n"),
            Some(AuthConfig::None)
        );
        assert_eq!(
            parse_oc_default_auth(
                "info:\n  name: sub\n  type: folder\n\nrequest:\n  auth: inherit\n"
            ),
            Some(AuthConfig::Inherit)
        );
        assert_eq!(
            parse_oc_default_auth("info:\n  name: sub\n  type: folder\n"),
            None
        );
    }
}
