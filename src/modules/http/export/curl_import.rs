use crate::modules::http::client::{
    AuthConfig, BodyType, HttpMethod, HttpRequestSpec, KeyValuePair,
};

fn tokenize_shell(input: &str) -> Vec<String> {
    let cleaned = input.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = cleaned.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                cur.push(ch);
            }
        } else if in_double {
            if ch == '"' {
                in_double = false;
            } else if ch == '\\' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else {
                cur.push(ch);
            }
        } else {
            match ch {
                '\'' => in_single = true,
                '"' => in_double = true,
                '\\' => {
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        tokens.push(std::mem::take(&mut cur));
                    }
                }
                c => cur.push(c),
            }
        }
    }

    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

pub fn parse_curl(cmd: &str) -> Result<HttpRequestSpec, String> {
    let tokens = tokenize_shell(cmd.trim());
    if tokens.is_empty() {
        return Err("Empty cURL command".to_string());
    }

    let mut i = if tokens[0] == "curl" { 1 } else { 0 };
    let mut method: Option<HttpMethod> = None;
    let mut url: Option<String> = None;
    let mut headers: Vec<KeyValuePair> = Vec::new();
    let mut body = String::new();
    let mut auth = AuthConfig::None;

    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "-X" | "--request" => {
                i += 1;
                if let Some(m) = tokens.get(i) {
                    method = Some(match m.to_uppercase().as_str() {
                        "POST" => HttpMethod::Post,
                        "PUT" => HttpMethod::Put,
                        "PATCH" => HttpMethod::Patch,
                        "DELETE" => HttpMethod::Delete,
                        "HEAD" => HttpMethod::Head,
                        _ => HttpMethod::Get,
                    });
                }
            }
            "-H" | "--header" => {
                i += 1;
                if let Some(h) = tokens.get(i)
                    && let Some((k, v)) = h.split_once(':')
                {
                    let key = k.trim();
                    let val = v.trim();
                    if key.eq_ignore_ascii_case("authorization")
                        && let Some(token) = val.strip_prefix("Bearer ")
                    {
                        auth = AuthConfig::Bearer {
                            token: token.trim().to_string(),
                        };
                    } else {
                        headers.push(KeyValuePair::new(key, val));
                    }
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" => {
                i += 1;
                if let Some(d) = tokens.get(i) {
                    body = d.clone();
                }
            }
            "-u" | "--user" => {
                i += 1;
                if let Some(u) = tokens.get(i) {
                    let (user, pass) = u.split_once(':').unwrap_or((u, ""));
                    auth = AuthConfig::Basic {
                        username: user.to_string(),
                        password: pass.to_string(),
                    };
                }
            }
            "--url" => {
                i += 1;
                if let Some(u) = tokens.get(i) {
                    url = Some(u.clone());
                }
            }
            s if s.starts_with('-') => {
                // Skip unknown flags cleanly
            }
            s => {
                if url.is_none() {
                    url = Some(s.to_string());
                }
            }
        }
        i += 1;
    }

    let raw_url = url.ok_or_else(|| "No URL found in cURL command".to_string())?;
    let mut params = Vec::new();
    let clean_url = if let Some((base, q)) = raw_url.split_once('?') {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                params.push(KeyValuePair::new(k, v));
            } else if !pair.is_empty() {
                params.push(KeyValuePair::new(pair, ""));
            }
        }
        base.to_string()
    } else {
        raw_url
    };

    let final_method = method.unwrap_or_else(|| {
        if body.is_empty() {
            HttpMethod::Get
        } else {
            HttpMethod::Post
        }
    });

    Ok(HttpRequestSpec {
        name: format!("{} {}", final_method.as_str(), clean_url),
        folder: None,
        method: final_method,
        url: clean_url,
        params,
        headers,
        body_type: BodyType::Raw,
        body,
        form_fields: Vec::new(),
        auth,
    })
}

pub fn extract_json_path(json_text: &str, path: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(json_text).map_err(|e| format!("Response is not valid JSON: {e}"))?;
    let mut cur = &val;
    for seg in path.split('.').filter(|s| !s.is_empty()) {
        if let Ok(idx) = seg.parse::<usize>()
            && let Some(arr_item) = cur.get(idx)
        {
            cur = arr_item;
            continue;
        }
        cur = cur
            .get(seg)
            .ok_or_else(|| format!("JSON path '{path}' not found (missing '{seg}')"))?;
    }

    Ok(match cur {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => "null".to_string(),
        other => other.to_string(),
    })
}
