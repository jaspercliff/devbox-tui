//! Convert between HTTP requests and `curl` commands.

use super::client::{AuthConfig, BodyType, FormField, HttpMethod, HttpRequestSpec, KeyValuePair};
use super::client::{build_full_url, has_body};

const CURL_BIN: &str = "curl";
const AUTH_BEARER_PREFIX: &str = "bearer ";
const HEADER_AUTHORIZATION: &str = "authorization";
const HEADER_CONTENT_TYPE: &str = "content-type";
const CONTENT_TYPE_OCTET_STREAM: &str = "application/octet-stream";
const CONTENT_TYPE_FORM: &str = "application/x-www-form-urlencoded";
const CONTENT_TYPE_JSON: &str = "application/json";
const AUTH_BEARER_DISPLAY: &str = "Authorization: Bearer ";

const ERR_EMPTY_CURL: &str = "cURL 命令为空";
const ERR_MISSING_URL: &str = "cURL 命令缺少 URL";
const ERR_UNTERMINATED_QUOTE: &str = "cURL 命令引号未闭合";
const ERR_MISSING_ARG: &str = "cURL 选项缺少参数：";
const ERR_BAD_METHOD: &str = "不支持的 HTTP 方法：";
const ERR_BAD_HEADER: &str = "无法解析请求头：";

/// Render a resolved request spec as a runnable shell `curl` command.
pub fn to_curl(spec: &HttpRequestSpec) -> String {
    let mut args: Vec<String> = vec![
        CURL_BIN.to_string(),
        "-X".to_string(),
        spec.method.as_str().to_string(),
    ];
    let mut query: Vec<(String, String)> = spec
        .params
        .iter()
        .filter(|p| !p.disabled && !p.key.trim().is_empty() && !p.is_path)
        .map(|p| (p.key.trim().to_string(), p.value.clone()))
        .collect();
    match &spec.auth {
        AuthConfig::Bearer { token } if !token.trim().is_empty() => {
            args.push("-H".to_string());
            args.push(shell_quote(&format!(
                "{AUTH_BEARER_DISPLAY}{}",
                token.trim()
            )));
        }
        AuthConfig::Basic { username, password } if !username.is_empty() => {
            args.push("-u".to_string());
            args.push(shell_quote(&format!("{username}:{password}")));
        }
        AuthConfig::ApiKey {
            key,
            value,
            placement,
        } if !key.trim().is_empty() => {
            if placement.eq_ignore_ascii_case("query") {
                query.push((key.trim().to_string(), value.clone()));
            } else {
                args.push("-H".to_string());
                args.push(shell_quote(&format!("{}: {}", key.trim(), value)));
            }
        }
        _ => {}
    }

    let mut url = build_full_url(spec).unwrap_or_else(|_| spec.url.trim().to_string());
    if !query.is_empty() {
        let encoded = query
            .iter()
            .map(|(k, v)| format!("{}={}", encode_query(k), encode_query(v)))
            .collect::<Vec<_>>()
            .join("&");
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&encoded);
    }
    args.push(shell_quote(&url));

    let has_explicit_ct = spec
        .headers
        .iter()
        .any(|h| !h.disabled && h.key.trim().eq_ignore_ascii_case(HEADER_CONTENT_TYPE));
    let is_multipart = spec.body_type == BodyType::MultipartForm && has_body(spec.method);
    for h in spec
        .headers
        .iter()
        .filter(|h| !h.disabled && !h.key.trim().is_empty())
    {
        if is_multipart && h.key.trim().eq_ignore_ascii_case(HEADER_CONTENT_TYPE) {
            continue;
        }
        args.push("-H".to_string());
        args.push(shell_quote(&format!("{}: {}", h.key.trim(), h.value)));
    }

    if has_body(spec.method) {
        match spec.body_type {
            BodyType::FormUrlEncoded => {
                for f in spec
                    .form_fields
                    .iter()
                    .filter(|f| !f.disabled && !f.key.trim().is_empty())
                {
                    args.push("--data-urlencode".to_string());
                    args.push(shell_quote(&format!("{}={}", f.key.trim(), f.value)));
                }
            }
            BodyType::MultipartForm => {
                for f in spec
                    .form_fields
                    .iter()
                    .filter(|f| !f.disabled && !f.key.trim().is_empty())
                {
                    let value = if f.is_file {
                        format!("@{}", f.value)
                    } else {
                        f.value.clone()
                    };
                    args.push("-F".to_string());
                    args.push(shell_quote(&format!("{}={value}", f.key.trim())));
                }
            }
            BodyType::File if !spec.body.trim().is_empty() => {
                if !has_explicit_ct {
                    args.push("-H".to_string());
                    args.push(shell_quote(&format!(
                        "Content-Type: {CONTENT_TYPE_OCTET_STREAM}"
                    )));
                }
                args.push("--data-binary".to_string());
                args.push(shell_quote(&format!("@{}", spec.body.trim())));
            }
            BodyType::Json | BodyType::Text | BodyType::Xml | BodyType::Sparql
                if !spec.body.trim().is_empty() =>
            {
                args.push("--data-raw".to_string());
                args.push(shell_quote(&spec.body));
            }
            _ => {}
        }
    }
    args.join(" ")
}

/// Parse a shell `curl` command into a request spec.
pub fn parse_curl(input: &str) -> Result<HttpRequestSpec, String> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(ERR_EMPTY_CURL.to_string());
    }
    let mut idx = 0;
    let first = &tokens[0];
    let base = std::path::Path::new(first)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(first);
    if base == CURL_BIN {
        idx = 1;
    }

    let mut spec = HttpRequestSpec::default();
    spec.headers.clear();
    spec.url.clear();
    spec.params.clear();
    spec.method = HttpMethod::Get;
    let mut explicit_method = false;
    let mut use_get = false;
    let mut url: Option<String> = None;
    let mut data_parts: Vec<String> = Vec::new();
    let mut data_urlencoded: Vec<KeyValuePair> = Vec::new();
    let mut multipart_fields: Vec<FormField> = Vec::new();
    let mut multipart = false;
    let mut file_body: Option<String> = None;
    let mut content_type: Option<String> = None;
    let mut form_data_flag = false;

    while idx < tokens.len() {
        let token = tokens[idx].as_str();
        idx += 1;
        let next_arg = |idx: &mut usize| -> Result<String, String> {
            let value = tokens
                .get(*idx)
                .cloned()
                .ok_or_else(|| format!("{ERR_MISSING_ARG}{token}"))?;
            *idx += 1;
            Ok(value)
        };
        match token {
            "-X" | "--request" => {
                let method = next_arg(&mut idx)?;
                spec.method = HttpMethod::parse(&method)
                    .ok_or_else(|| format!("{ERR_BAD_METHOD}{method}"))?;
                explicit_method = true;
            }
            "-H" | "--header" => {
                let raw = next_arg(&mut idx)?;
                let (key, value) = raw
                    .split_once(':')
                    .ok_or_else(|| format!("{ERR_BAD_HEADER}{raw}"))?;
                let key = key.trim();
                let value = value.trim();
                if key.eq_ignore_ascii_case(HEADER_AUTHORIZATION)
                    && let Some(rest) = strip_prefix_ignore_case(value, AUTH_BEARER_PREFIX)
                {
                    spec.auth = AuthConfig::Bearer {
                        token: rest.trim().to_string(),
                    };
                    continue;
                }
                if key.eq_ignore_ascii_case(HEADER_CONTENT_TYPE) {
                    content_type = Some(value.to_string());
                }
                spec.headers
                    .push(KeyValuePair::new(key.to_string(), value.to_string()));
            }
            "-u" | "--user" => {
                let raw = next_arg(&mut idx)?;
                let (username, password) = match raw.split_once(':') {
                    Some((u, p)) => (u.to_string(), p.to_string()),
                    None => (raw, String::new()),
                };
                spec.auth = AuthConfig::Basic { username, password };
            }
            "-b" | "--cookie" => {
                let raw = next_arg(&mut idx)?;
                spec.headers.push(KeyValuePair::new("Cookie", raw));
            }
            "-A" | "--user-agent" => {
                let raw = next_arg(&mut idx)?;
                spec.headers.push(KeyValuePair::new("User-Agent", raw));
            }
            "-e" | "--referer" => {
                let raw = next_arg(&mut idx)?;
                spec.headers.push(KeyValuePair::new("Referer", raw));
            }
            "-d" | "--data" | "--data-raw" | "--data-ascii" | "--data-binary" => {
                let raw = next_arg(&mut idx)?;
                if matches!(token, "-d" | "--data" | "--data-ascii") {
                    form_data_flag = true;
                }
                if let Some(path) = raw.strip_prefix('@') {
                    file_body = Some(path.to_string());
                } else {
                    data_parts.push(raw);
                }
            }
            "--data-urlencode" => {
                let raw = next_arg(&mut idx)?;
                if let Some((key, value)) = raw.split_once('=') {
                    data_urlencoded.push(KeyValuePair::new(
                        decode_component(key),
                        decode_component(value),
                    ));
                } else if let Some((key, value)) = raw.split_once('@') {
                    data_urlencoded.push(KeyValuePair::new(key.to_string(), value.to_string()));
                } else {
                    data_parts.push(raw);
                }
            }
            "-F" | "--form" => {
                let raw = next_arg(&mut idx)?;
                multipart = true;
                let (key, value) = raw
                    .split_once('=')
                    .ok_or_else(|| format!("{ERR_BAD_HEADER}{raw}"))?;
                if let Some(path) = value.strip_prefix('@') {
                    multipart_fields.push(FormField::new(key.to_string(), path.to_string(), true));
                } else {
                    multipart_fields.push(FormField::new(
                        key.to_string(),
                        value.to_string(),
                        false,
                    ));
                }
            }
            "--url" => {
                url = Some(next_arg(&mut idx)?);
            }
            "-G" | "--get" => use_get = true,
            "-I" | "--head" => {
                spec.method = HttpMethod::Head;
                explicit_method = true;
            }
            "-o" | "--output" | "-m" | "--max-time" | "--connect-timeout" | "-w"
            | "--write-out" | "--proxy" | "-x" | "--cacert" | "--cert" | "--key" | "--resolve"
            | "--retry" | "--limit-rate" => {
                let _ = next_arg(&mut idx)?;
            }
            "--" => {
                if url.is_none()
                    && let Some(value) = tokens.get(idx)
                {
                    url = Some(value.clone());
                }
                break;
            }
            _ if token.starts_with('-') => {
                // Unknown flag (or bundled short flags like -sSL): ignore it.
            }
            _ => {
                if url.is_none() {
                    url = Some(token.to_string());
                }
            }
        }
    }

    let mut url = url.ok_or_else(|| ERR_MISSING_URL.to_string())?;
    let mut params: Vec<KeyValuePair> = Vec::new();

    if use_get && data_parts.is_empty() && data_urlencoded.is_empty() {
        // nothing to move
    }
    if use_get {
        let joined = data_parts.join("&");
        for pair in joined.split('&').filter(|p| !p.is_empty()) {
            if let Some((k, v)) = pair.split_once('=') {
                params.push(KeyValuePair::new(decode_component(k), decode_component(v)));
            } else {
                params.push(KeyValuePair::new(decode_component(pair), String::new()));
            }
        }
        params.extend(data_urlencoded.iter().cloned());
        data_parts.clear();
        data_urlencoded.clear();
    }

    // Move query string into structured params.
    if let Some((rest, fragment)) = url.split_once('#') {
        let _ = fragment;
        url = rest.to_string();
    }
    if let Some((base, query)) = url.split_once('?') {
        let base = base.to_string();
        let query = query.to_string();
        url = base;
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            if let Some((k, v)) = pair.split_once('=') {
                params.push(KeyValuePair::new(decode_component(k), decode_component(v)));
            } else {
                params.push(KeyValuePair::new(decode_component(pair), String::new()));
            }
        }
    }
    spec.url = url;
    spec.params = params;

    if use_get {
        if !explicit_method {
            spec.method = HttpMethod::Get;
        }
        return Ok(finalize_spec(spec));
    }

    if let Some(path) = file_body {
        spec.body_type = BodyType::File;
        spec.body = path;
    } else if multipart {
        spec.body_type = BodyType::MultipartForm;
        spec.form_fields = multipart_fields;
    } else if !data_urlencoded.is_empty()
        || content_type
            .as_deref()
            .is_some_and(|ct| ct.to_ascii_lowercase().contains(CONTENT_TYPE_FORM))
        || (form_data_flag && data_parts.iter().any(|part| part.contains('=')))
    {
        spec.body_type = BodyType::FormUrlEncoded;
        let mut fields = data_urlencoded;
        for raw in &data_parts {
            for pair in raw.split('&').filter(|p| !p.is_empty()) {
                if let Some((k, v)) = pair.split_once('=') {
                    fields.push(KeyValuePair::new(decode_component(k), decode_component(v)));
                } else {
                    fields.push(KeyValuePair::new(decode_component(pair), String::new()));
                }
            }
        }
        spec.form_fields = fields
            .into_iter()
            .map(|pair| FormField::new(pair.key, pair.value, false))
            .collect();
    } else if !data_parts.is_empty() {
        let body = data_parts.join("&");
        let looks_json = content_type
            .as_deref()
            .is_some_and(|ct| ct.to_ascii_lowercase().contains(CONTENT_TYPE_JSON))
            || serde_json::from_str::<serde_json::Value>(&body).is_ok();
        spec.body_type = if looks_json {
            BodyType::Json
        } else {
            BodyType::Text
        };
        spec.body = body;
    } else if !multipart_fields.is_empty() {
        spec.body_type = BodyType::MultipartForm;
        spec.form_fields = multipart_fields;
    }

    let has_any_body = spec.body_type != BodyType::None;
    if has_any_body && !explicit_method {
        spec.method = HttpMethod::Post;
    }
    Ok(finalize_spec(spec))
}

fn finalize_spec(mut spec: HttpRequestSpec) -> HttpRequestSpec {
    if spec.name.trim().is_empty() || spec.name == super::client::DEFAULT_REQUEST_NAME {
        spec.name = derive_name(&spec);
    }
    spec
}

fn derive_name(spec: &HttpRequestSpec) -> String {
    let path = spec
        .url
        .trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|seg| !seg.is_empty() && !seg.contains(':'))
        .unwrap_or("Imported Request");
    format!("{} {path}", spec.method.as_str())
}

fn strip_prefix_ignore_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let head = value.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &value[prefix.len()..])
}

/// POSIX-ish shell tokenizer supporting single/double quotes and backslash
/// escapes, plus `\`-newline line continuations.
fn tokenize(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    if next == '\n' || next == '\r' {
                        continue;
                    }
                    current.push(next);
                    started = true;
                } else {
                    current.push('\\');
                    started = true;
                }
            }
            '\'' => {
                started = true;
                let mut closed = false;
                for next in chars.by_ref() {
                    if next == '\'' {
                        closed = true;
                        break;
                    }
                    current.push(next);
                }
                if !closed {
                    return Err(ERR_UNTERMINATED_QUOTE.to_string());
                }
            }
            '"' => {
                started = true;
                let mut closed = false;
                while let Some(next) = chars.next() {
                    match next {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => {
                            if let Some(escaped) = chars.next()
                                && escaped != '\n'
                                && escaped != '\r'
                            {
                                current.push(escaped);
                            }
                        }
                        other => current.push(other),
                    }
                }
                if !closed {
                    return Err(ERR_UNTERMINATED_QUOTE.to_string());
                }
            }
            c if c.is_whitespace() => {
                if started {
                    tokens.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }
    if started {
        tokens.push(current);
    }
    Ok(tokens)
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn encode_query(value: &str) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

fn decode_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = &value[i + 1..i + 3];
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_post() -> HttpRequestSpec {
        HttpRequestSpec {
            name: "Create".to_string(),
            method: HttpMethod::Post,
            url: "https://api.example.com/users".to_string(),
            headers: vec![KeyValuePair::new("Accept", "application/json")],
            body: "{\"name\":\"Ada\"}".to_string(),
            body_type: BodyType::Json,
            ..Default::default()
        }
    }

    #[test]
    fn to_curl_renders_method_url_header_and_body() {
        let curl = to_curl(&sample_post());
        assert!(curl.starts_with("curl -X POST 'https://api.example.com/users'"));
        assert!(curl.contains("-H 'Accept: application/json'"));
        assert!(curl.contains("--data-raw '{\"name\":\"Ada\"}'"));
    }

    #[test]
    fn to_curl_adds_query_params_and_bearer_auth() {
        let mut spec = sample_post();
        spec.method = HttpMethod::Get;
        spec.params = vec![KeyValuePair::new("q", "hello world")];
        spec.auth = AuthConfig::Bearer {
            token: "tok".to_string(),
        };
        let curl = to_curl(&spec);
        assert!(curl.contains("'https://api.example.com/users?q=hello%20world'"));
        assert!(curl.contains("-H 'Authorization: Bearer tok'"));
    }

    #[test]
    fn to_curl_escapes_single_quotes() {
        let mut spec = sample_post();
        spec.body = "it's".to_string();
        let curl = to_curl(&spec);
        assert!(curl.contains("--data-raw 'it'\\''s'"));
    }

    #[test]
    fn parse_curl_reads_headers_body_and_method() {
        let spec = parse_curl(
            "curl -X POST 'https://api.example.com/users?page=2' -H 'Accept: application/json' -H 'Content-Type: application/json' -H 'Authorization: Bearer abc' --data-raw '{\"name\":\"Ada\"}'",
        )
        .unwrap();
        assert_eq!(spec.method, HttpMethod::Post);
        assert_eq!(spec.url, "https://api.example.com/users");
        assert_eq!(spec.params.len(), 1);
        assert_eq!(spec.params[0].key, "page");
        assert_eq!(spec.params[0].value, "2");
        assert_eq!(spec.body_type, BodyType::Json);
        assert_eq!(spec.body, "{\"name\":\"Ada\"}");
        assert!(matches!(spec.auth, AuthConfig::Bearer { token } if token == "abc"));
    }

    #[test]
    fn parse_curl_reads_form_and_basic_auth() {
        let spec = parse_curl("curl https://example.com/login -u 'user:p@ss' -d 'a=1&b=two+words'")
            .unwrap();
        assert_eq!(spec.method, HttpMethod::Post);
        assert!(
            matches!(spec.auth, AuthConfig::Basic { username, password } if username == "user" && password == "p@ss")
        );
        assert_eq!(spec.body_type, BodyType::FormUrlEncoded);
        assert_eq!(spec.form_fields.len(), 2);
        assert_eq!(spec.form_fields[1].value, "two words");
    }

    #[test]
    fn parse_curl_reads_multipart() {
        let spec =
            parse_curl("curl -F 'name=Ada' -F 'file=@/tmp/a.txt' https://example.com/upload")
                .unwrap();
        assert_eq!(spec.method, HttpMethod::Post);
        assert_eq!(spec.body_type, BodyType::MultipartForm);
        assert_eq!(spec.form_fields.len(), 2);
        assert!(spec.form_fields[1].is_file);
        assert_eq!(spec.form_fields[1].value, "/tmp/a.txt");
    }

    #[test]
    fn parse_curl_handles_line_continuation() {
        let spec = parse_curl("curl -X PUT \\\n  'https://example.com/x' \\\n  -H \"X-Test: hi\"")
            .unwrap();
        assert_eq!(spec.method, HttpMethod::Put);
        assert_eq!(spec.url, "https://example.com/x");
        assert_eq!(spec.headers[0].key, "X-Test");
    }

    #[test]
    fn parse_curl_rejects_empty_and_unterminated() {
        assert!(parse_curl("   ").is_err());
        assert!(parse_curl("curl 'https://x").is_err());
        assert!(parse_curl("curl -X POST").is_err());
    }

    #[test]
    fn roundtrip_preserves_core_request() {
        let spec = sample_post();
        let parsed = parse_curl(&to_curl(&spec)).unwrap();
        assert_eq!(parsed.method, spec.method);
        assert_eq!(parsed.url, spec.url);
        assert_eq!(parsed.body_type, BodyType::Json);
        assert_eq!(parsed.body, spec.body);
    }
}
