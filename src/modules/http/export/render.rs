use serde_json::{Value, json};

use crate::modules::http::client::{
    AuthConfig, BodyType, HttpEnvironment, HttpMethod, HttpRequestSpec, KeyValuePair,
};

/// Result of importing a `.bru`, Postman `.json` or Bruno collection `.zip`.
#[derive(Debug, Default, Clone)]
pub struct ImportBundle {
    pub requests: Vec<HttpRequestSpec>,
    /// Folder paths created by the import (parents before children, deduped).
    pub folders: Vec<String>,
    /// Environments imported from Bruno `environments/*.bru` files.
    pub environments: Vec<HttpEnvironment>,
}

pub(crate) fn push_folder_with_ancestors(folders: &mut Vec<String>, path: &str) {
    let mut acc = String::new();
    for seg in path.split('/').filter(|s| !s.is_empty()) {
        if !acc.is_empty() {
            acc.push('/');
        }
        acc.push_str(seg);
        if !folders.iter().any(|f| f == &acc) {
            folders.push(acc.clone());
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Curl,
    Xh,
    Bruno,
    Postman,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 4] = [
        ExportFormat::Curl,
        ExportFormat::Xh,
        ExportFormat::Bruno,
        ExportFormat::Postman,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Curl => "curl",
            ExportFormat::Xh => "xh",
            ExportFormat::Bruno => "Bruno (.bru)",
            ExportFormat::Postman => "Postman (v2.1)",
        }
    }

    pub fn default_extension(self) -> &'static str {
        match self {
            ExportFormat::Curl | ExportFormat::Xh => "sh",
            ExportFormat::Bruno => "bru",
            ExportFormat::Postman => "postman_collection.json",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

pub fn render_export(spec: &HttpRequestSpec, format: ExportFormat) -> String {
    match format {
        ExportFormat::Curl => to_curl(spec),
        ExportFormat::Xh => to_xh(spec),
        ExportFormat::Bruno => to_bruno_bru(spec),
        ExportFormat::Postman => to_postman_v21(spec),
    }
}

fn normalized_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

fn url_with_query(spec: &HttpRequestSpec) -> String {
    let base = normalized_url(&spec.url);
    let params: Vec<String> = spec
        .params
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
        .map(|p| format!("{}={}", p.key.trim(), p.value))
        .collect();

    if params.is_empty() {
        base
    } else if base.contains('?') {
        format!("{base}&{}", params.join("&"))
    } else {
        format!("{base}?{}", params.join("&"))
    }
}

fn shell_escape(s: &str) -> String {
    s.replace('\'', "'\"'\"'")
}

pub fn to_curl(spec: &HttpRequestSpec) -> String {
    let mut parts = vec![format!(
        "curl -X {} '{}'",
        spec.method.as_str(),
        shell_escape(&url_with_query(spec))
    )];

    let is_multipart = spec.body_type == BodyType::FormData
        && !matches!(spec.method, HttpMethod::Get | HttpMethod::Head);

    for h in spec
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.trim().is_empty())
    {
        if is_multipart && h.key.trim().eq_ignore_ascii_case("content-type") {
            continue;
        }
        parts.push(format!(
            "  -H '{}: {}'",
            shell_escape(h.key.trim()),
            shell_escape(&h.value)
        ));
    }

    match &spec.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } if !token.trim().is_empty() => {
            parts.push(format!(
                "  -H 'Authorization: Bearer {}'",
                shell_escape(token.trim())
            ));
        }
        AuthConfig::Basic { username, password } if !username.is_empty() => {
            parts.push(format!(
                "  -u '{}:{}'",
                shell_escape(username),
                shell_escape(password)
            ));
        }
        _ => {}
    }

    if is_multipart {
        for f in spec
            .form_fields
            .iter()
            .filter(|f| f.enabled && !f.key.trim().is_empty())
        {
            let val = if f.is_file {
                format!("@{}", f.value)
            } else {
                f.value.clone()
            };
            parts.push(format!(
                "  -F '{}={}'",
                shell_escape(f.key.trim()),
                shell_escape(&val)
            ));
        }
    } else if !matches!(spec.method, HttpMethod::Get | HttpMethod::Head)
        && !spec.body.trim().is_empty()
    {
        parts.push(format!("  -d '{}'", shell_escape(&spec.body)));
    }

    parts.join(" \\\n")
}

pub fn to_xh(spec: &HttpRequestSpec) -> String {
    let mut lines = vec![format!(
        "xh {} '{}'",
        spec.method.as_str(),
        shell_escape(&normalized_url(&spec.url))
    )];

    for p in spec
        .params
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
    {
        lines.push(format!(
            "  '{}=={}'",
            shell_escape(p.key.trim()),
            shell_escape(&p.value)
        ));
    }

    let is_multipart = spec.body_type == BodyType::FormData
        && !matches!(spec.method, HttpMethod::Get | HttpMethod::Head);
    if is_multipart {
        lines.push("  --multipart".to_string());
    }

    for h in spec
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.trim().is_empty())
    {
        if is_multipart && h.key.trim().eq_ignore_ascii_case("content-type") {
            continue;
        }
        lines.push(format!(
            "  '{}:{}'",
            shell_escape(h.key.trim()),
            shell_escape(&h.value)
        ));
    }

    match &spec.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } if !token.trim().is_empty() => {
            lines.push(format!(
                "  --auth-type=bearer --auth='{}'",
                shell_escape(token.trim())
            ));
        }
        AuthConfig::Basic { username, password } if !username.is_empty() => {
            lines.push(format!(
                "  --auth='{}:{}'",
                shell_escape(username),
                shell_escape(password)
            ));
        }
        _ => {}
    }

    if is_multipart {
        for f in spec
            .form_fields
            .iter()
            .filter(|f| f.enabled && !f.key.trim().is_empty())
        {
            let val = if f.is_file {
                format!("@{}", f.value)
            } else {
                f.value.clone()
            };
            lines.push(format!(
                "  '{}={}'",
                shell_escape(f.key.trim()),
                shell_escape(&val)
            ));
        }
    } else if !matches!(spec.method, HttpMethod::Get | HttpMethod::Head)
        && !spec.body.trim().is_empty()
    {
        lines.push(format!("  --raw='{}'", shell_escape(&spec.body)));
    }

    lines.join(" \\\n")
}

pub fn to_bruno_bru(spec: &HttpRequestSpec) -> String {
    let mut out = String::new();
    let method_lower = spec.method.as_str().to_lowercase();
    let has_body = !matches!(spec.method, HttpMethod::Get | HttpMethod::Head);
    let is_multipart = has_body && spec.body_type == BodyType::FormData;
    let body_mode = if is_multipart {
        "multipart-form-data"
    } else if has_body && !spec.body.trim().is_empty() {
        "json"
    } else {
        "none"
    };
    let auth_mode = match &spec.auth {
        AuthConfig::None => "none",
        AuthConfig::Bearer { .. } => "bearer",
        AuthConfig::Basic { .. } => "basic",
    };

    out.push_str(&format!(
        "meta {{\n  name: {}\n  type: http\n  seq: 1\n}}\n\n",
        spec.name
    ));
    out.push_str(&format!(
        "{method_lower} {{\n  url: {}\n  body: {body_mode}\n  auth: {auth_mode}\n}}\n",
        normalized_url(&spec.url)
    ));

    let active_params: Vec<&KeyValuePair> = spec
        .params
        .iter()
        .filter(|p| !p.key.trim().is_empty())
        .collect();
    if !active_params.is_empty() {
        out.push_str("\nparams:query {\n");
        for p in active_params {
            let prefix = if p.enabled { "" } else { "~" };
            out.push_str(&format!("  {prefix}{}: {}\n", p.key.trim(), p.value));
        }
        out.push_str("}\n");
    }

    let active_headers: Vec<&KeyValuePair> = spec
        .headers
        .iter()
        .filter(|h| !h.key.trim().is_empty())
        .collect();
    if !active_headers.is_empty() {
        out.push_str("\nheaders {\n");
        for h in active_headers {
            let prefix = if h.enabled { "" } else { "~" };
            out.push_str(&format!("  {prefix}{}: {}\n", h.key.trim(), h.value));
        }
        out.push_str("}\n");
    }

    match &spec.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            out.push_str(&format!("\nauth:bearer {{\n  token: {token}\n}}\n"));
        }
        AuthConfig::Basic { username, password } => {
            out.push_str(&format!(
                "\nauth:basic {{\n  username: {username}\n  password: {password}\n}}\n"
            ));
        }
    }

    if is_multipart {
        out.push_str("\nbody:multipart-form-data {\n");
        for f in spec.form_fields.iter().filter(|f| !f.key.trim().is_empty()) {
            let prefix = if f.enabled { "" } else { "~" };
            let val = if f.is_file {
                format!("@{}", f.value)
            } else {
                f.value.clone()
            };
            out.push_str(&format!("  {prefix}{}: {val}\n", f.key.trim()));
        }
        out.push_str("}\n");
    } else if has_body && !spec.body.trim().is_empty() {
        out.push_str("\nbody:json {\n");
        for line in spec.body.lines() {
            out.push_str("  ");
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("}\n");
    }

    out
}

pub fn to_postman_v21(spec: &HttpRequestSpec) -> String {
    let headers: Vec<Value> = spec
        .headers
        .iter()
        .filter(|h| !h.key.trim().is_empty())
        .map(|h| {
            json!({
                "key": h.key.trim(),
                "value": h.value,
                "disabled": !h.enabled
            })
        })
        .collect();

    let query: Vec<Value> = spec
        .params
        .iter()
        .filter(|p| !p.key.trim().is_empty())
        .map(|p| {
            json!({
                "key": p.key.trim(),
                "value": p.value,
                "disabled": !p.enabled
            })
        })
        .collect();

    let raw_url = url_with_query(spec);
    let mut url_obj = json!({
        "raw": raw_url
    });
    if !query.is_empty() {
        url_obj["query"] = Value::Array(query);
    }

    let mut req_obj = json!({
        "method": spec.method.as_str(),
        "header": headers,
        "url": url_obj,
    });

    let has_body = !matches!(spec.method, HttpMethod::Get | HttpMethod::Head);
    if has_body && spec.body_type == BodyType::FormData {
        let form: Vec<Value> = spec
            .form_fields
            .iter()
            .filter(|f| !f.key.trim().is_empty())
            .map(|f| {
                json!({
                    "key": f.key.trim(),
                    "value": f.value,
                    "type": if f.is_file { "file" } else { "text" },
                    "disabled": !f.enabled
                })
            })
            .collect();
        req_obj["body"] = json!({ "mode": "formdata", "formdata": form });
    } else if has_body && !spec.body.trim().is_empty() {
        req_obj["body"] = json!({
            "mode": "raw",
            "raw": spec.body,
            "options": {
                "raw": { "language": "json" }
            }
        });
    }

    match &spec.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            req_obj["auth"] = json!({
                "type": "bearer",
                "bearer": [{ "key": "token", "value": token, "type": "string" }]
            });
        }
        AuthConfig::Basic { username, password } => {
            req_obj["auth"] = json!({
                "type": "basic",
                "basic": [
                    { "key": "username", "value": username, "type": "string" },
                    { "key": "password", "value": password, "type": "string" }
                ]
            });
        }
    }

    let collection = json!({
        "info": {
            "name": spec.name,
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [
            {
                "name": spec.name,
                "request": req_obj
            }
        ]
    });

    serde_json::to_string_pretty(&collection).unwrap_or_default()
}
