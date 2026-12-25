use super::super::*;
use super::*;

pub fn parse_postman_collection(root: &Value) -> Result<Vec<HttpRequestSpec>, String> {
    let collection_name = root
        .get("info")
        .and_then(|i| i.get("name"))
        .and_then(|v| v.as_str())
        .map(sanitize_folder_segment)
        .filter(|s| !s.is_empty());

    let mut results = Vec::new();
    if let Some(items) = root.get("item").and_then(|v| v.as_array()) {
        collect_postman_items(items, collection_name.as_deref(), &mut results);
    } else if let Some(mut spec) = root.get("request").and_then(|_| parse_postman_item(root)) {
        spec.folder = collection_name;
        results.push(spec);
    }

    if results.is_empty() {
        Err("No valid HTTP requests found in Postman JSON".to_string())
    } else {
        Ok(results)
    }
}

fn collect_postman_items(
    items: &[Value],
    parent_folder: Option<&str>,
    out: &mut Vec<HttpRequestSpec>,
) {
    for item in items {
        if let Some(children) = item.get("item").and_then(|v| v.as_array()) {
            let seg = sanitize_folder_segment(
                item.get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Folder"),
            );
            let path = match (parent_folder, seg.is_empty()) {
                (Some(parent), false) => format!("{parent}/{seg}"),
                (Some(parent), true) => parent.to_string(),
                (None, false) => seg,
                (None, true) => continue,
            };
            collect_postman_items(children, Some(&path), out);
        } else if let Some(mut spec) = parse_postman_item(item) {
            spec.folder = parent_folder.map(|s| s.to_string());
            out.push(spec);
        }
    }
}

fn parse_postman_item(item: &Value) -> Option<HttpRequestSpec> {
    let req = item.get("request")?;
    let name = item
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Imported Request")
        .to_string();

    let method = match req
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("GET")
        .to_uppercase()
        .as_str()
    {
        "POST" => HttpMethod::Post,
        "PUT" => HttpMethod::Put,
        "PATCH" => HttpMethod::Patch,
        "DELETE" => HttpMethod::Delete,
        "HEAD" => HttpMethod::Head,
        _ => HttpMethod::Get,
    };

    let mut params = Vec::new();
    let url = match req.get("url") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(obj)) => {
            if let Some(q_arr) = obj.get("query").and_then(|v| v.as_array()) {
                for q in q_arr {
                    let k = q.get("key").and_then(|v| v.as_str()).unwrap_or("");
                    let v = q.get("value").and_then(|v| v.as_str()).unwrap_or("");
                    let disabled = q.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false);
                    if !k.is_empty() {
                        let mut kv = KeyValuePair::new(k, v);
                        kv.enabled = !disabled;
                        params.push(kv);
                    }
                }
            }
            let raw = obj.get("raw").and_then(|v| v.as_str()).unwrap_or("");
            raw.split('?').next().unwrap_or(raw).to_string()
        }
        _ => String::new(),
    };

    let mut headers = Vec::new();
    if let Some(h_arr) = req.get("header").and_then(|v| v.as_array()) {
        for h in h_arr {
            let k = h.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let v = h.get("value").and_then(|v| v.as_str()).unwrap_or("");
            let disabled = h.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false);
            if !k.is_empty() {
                let mut kv = KeyValuePair::new(k, v);
                kv.enabled = !disabled;
                headers.push(kv);
            }
        }
    }

    let body_obj = req.get("body");
    let body = body_obj
        .and_then(|b| b.get("raw"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut body_type = BodyType::Raw;
    let mut form_fields: Vec<FormField> = Vec::new();
    if body_obj
        .and_then(|b| b.get("mode"))
        .and_then(|v| v.as_str())
        == Some("formdata")
    {
        body_type = BodyType::FormData;
        if let Some(arr) = body_obj
            .and_then(|b| b.get("formdata"))
            .and_then(|v| v.as_array())
        {
            for f in arr {
                let k = f.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let v = f.get("value").and_then(|v| v.as_str()).unwrap_or("");
                let disabled = f.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false);
                let is_file = f.get("type").and_then(|v| v.as_str()) == Some("file");
                if !k.is_empty() {
                    let mut field = FormField::new(k, v, is_file);
                    field.enabled = !disabled;
                    form_fields.push(field);
                }
            }
        }
    }

    let auth = match req
        .get("auth")
        .and_then(|a| a.get("type"))
        .and_then(|v| v.as_str())
    {
        Some("bearer") => {
            let token = req
                .get("auth")
                .and_then(|a| a.get("bearer"))
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .find(|x| x.get("key").and_then(|k| k.as_str()) == Some("token"))
                })
                .and_then(|x| x.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            AuthConfig::Bearer { token }
        }
        Some("basic") => {
            let arr = req
                .get("auth")
                .and_then(|a| a.get("basic"))
                .and_then(|v| v.as_array());
            let find_field = |key: &str| -> String {
                arr.and_then(|a| {
                    a.iter()
                        .find(|x| x.get("key").and_then(|k| k.as_str()) == Some(key))
                })
                .and_then(|x| x.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
            };
            AuthConfig::Basic {
                username: find_field("username"),
                password: find_field("password"),
            }
        }
        _ => AuthConfig::None,
    };

    Some(HttpRequestSpec {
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
    })
}

pub fn parse_bruno_bru(content: &str) -> Result<HttpRequestSpec, String> {
    let mut spec = HttpRequestSpec {
        name: "Bruno Request".to_string(),
        method: HttpMethod::Get,
        url: String::new(),
        params: Vec::new(),
        headers: Vec::new(),
        body: String::new(),
        auth: AuthConfig::None,
        folder: None,
        body_type: BodyType::Raw,
        form_fields: Vec::new(),
    };

    let mut current_block: Option<String> = None;
    let mut body_lines: Vec<String> = Vec::new();
    let mut body_mode = String::new();
    let mut brace_depth = 0i32;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if current_block.is_none() {
            if let Some(block_name) = trimmed.strip_suffix('{') {
                let b = block_name.trim().to_string();
                match b.as_str() {
                    "get" => spec.method = HttpMethod::Get,
                    "post" => spec.method = HttpMethod::Post,
                    "put" => spec.method = HttpMethod::Put,
                    "patch" => spec.method = HttpMethod::Patch,
                    "delete" => spec.method = HttpMethod::Delete,
                    "head" => spec.method = HttpMethod::Head,
                    _ => {}
                }
                current_block = Some(b);
                brace_depth = 1;
            }
            continue;
        }

        let block = current_block.as_deref().unwrap_or("");
        let is_body_block = block.starts_with("body:");

        if is_body_block {
            let finish_body =
                |spec: &mut HttpRequestSpec, body_lines: &mut Vec<String>, body_mode: &str| {
                    if body_mode == "multipart-form-data" {
                        spec.body_type = BodyType::FormData;
                        for line in body_lines.iter() {
                            let line = line.trim();
                            let (enabled, clean) = if let Some(rest) = line.strip_prefix('~') {
                                (false, rest.trim())
                            } else {
                                (true, line)
                            };
                            if let Some((k, v)) = clean.split_once(':') {
                                let v = v.trim();
                                let is_file = v.starts_with('@');
                                let mut field =
                                    FormField::new(k.trim(), v.trim_start_matches('@'), is_file);
                                field.enabled = enabled;
                                spec.form_fields.push(field);
                            }
                        }
                    } else {
                        spec.body = body_lines.join("\n");
                    }
                    body_lines.clear();
                };
            if trimmed == "}" && brace_depth == 1 {
                current_block = None;
                brace_depth = 0;
                finish_body(&mut spec, &mut body_lines, &body_mode);
            } else {
                for ch in trimmed.chars() {
                    if ch == '{' {
                        brace_depth += 1;
                    } else if ch == '}' {
                        brace_depth -= 1;
                    }
                }
                if brace_depth <= 0 {
                    current_block = None;
                    brace_depth = 0;
                    finish_body(&mut spec, &mut body_lines, &body_mode);
                } else {
                    let dedented = raw_line.strip_prefix("  ").unwrap_or(raw_line);
                    body_lines.push(dedented.to_string());
                }
            }
            continue;
        }

        if trimmed == "}" {
            current_block = None;
            brace_depth = 0;
            continue;
        }

        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            match block {
                "meta" if key == "name" => spec.name = val.to_string(),
                "get" | "post" | "put" | "patch" | "delete" | "head" if key == "url" => {
                    spec.url = val.to_string();
                }
                "get" | "post" | "put" | "patch" | "delete" | "head" if key == "body" => {
                    body_mode = val.to_string();
                }
                "params:query" => {
                    let (enabled, clean_k) = if let Some(rest) = key.strip_prefix('~') {
                        (false, rest)
                    } else {
                        (true, key)
                    };
                    let mut kv = KeyValuePair::new(clean_k, val);
                    kv.enabled = enabled;
                    spec.params.push(kv);
                }
                "headers" => {
                    let (enabled, clean_k) = if let Some(rest) = key.strip_prefix('~') {
                        (false, rest)
                    } else {
                        (true, key)
                    };
                    let mut kv = KeyValuePair::new(clean_k, val);
                    kv.enabled = enabled;
                    spec.headers.push(kv);
                }
                "auth:bearer" if key == "token" => {
                    spec.auth = AuthConfig::Bearer {
                        token: val.to_string(),
                    };
                }
                "auth:basic" => {
                    let (mut u, mut p) = match &spec.auth {
                        AuthConfig::Basic { username, password } => {
                            (username.clone(), password.clone())
                        }
                        _ => (String::new(), String::new()),
                    };
                    if key == "username" {
                        u = val.to_string();
                    } else if key == "password" {
                        p = val.to_string();
                    }
                    spec.auth = AuthConfig::Basic {
                        username: u,
                        password: p,
                    };
                }
                _ => {}
            }
        }
    }

    if spec.url.is_empty() {
        Err("Invalid .bru file: missing request URL".to_string())
    } else {
        Ok(spec)
    }
}
