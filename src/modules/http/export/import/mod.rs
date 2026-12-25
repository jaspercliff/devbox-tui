use super::*;

pub use postman::{parse_bruno_bru, parse_postman_collection};

mod postman;

fn expand_tilde(path: &str) -> std::path::PathBuf {
    let trimmed = path.trim();
    if let Some(rest) = trimmed.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        std::path::PathBuf::from(home).join(rest)
    } else {
        std::path::PathBuf::from(trimmed)
    }
}

/// Import a `.bru` file, a Postman collection `.json`, or a Bruno collection `.zip`.
pub fn import_from_path(path: &str) -> Result<ImportBundle, String> {
    let expanded = expand_tilde(path);
    let ext = expanded
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "zip" {
        let bytes = fs::read(&expanded)
            .map_err(|e| format!("Failed to read '{}': {e}", expanded.display()))?;
        let stem = expanded
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Collection");
        return import_zip(&bytes, stem);
    }

    let content = fs::read_to_string(&expanded)
        .map_err(|e| format!("Failed to read '{}': {e}", expanded.display()))?;

    if ext == "bru" {
        if let Ok(spec) = parse_bruno_bru(&content) {
            return Ok(ImportBundle {
                requests: vec![spec],
                folders: Vec::new(),
                environments: Vec::new(),
            });
        }
        let stem = expanded
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported");
        if let Some(env) = parse_bruno_env_bru(&content, stem) {
            return Ok(ImportBundle {
                environments: vec![env],
                ..Default::default()
            });
        }
        return Err("Invalid .bru file: missing request URL and variables".to_string());
    }

    if let Ok(json_val) = serde_json::from_str::<Value>(&content)
        && (json_val.get("item").is_some()
            || json_val.get("request").is_some()
            || json_val.get("info").is_some())
    {
        let requests = parse_postman_collection(&json_val)?;
        return Ok(bundle_from_requests(requests));
    }

    if ext == "json" {
        return Err("Unrecognized JSON: expected a Postman collection export".to_string());
    }

    let spec = parse_bruno_bru(&content)?;
    Ok(ImportBundle {
        requests: vec![spec],
        folders: Vec::new(),
        environments: Vec::new(),
    })
}

pub(super) fn bundle_from_requests(requests: Vec<HttpRequestSpec>) -> ImportBundle {
    let mut folders = Vec::new();
    for req in &requests {
        if let Some(folder) = &req.folder {
            push_folder_with_ancestors(&mut folders, folder);
        }
    }
    ImportBundle {
        requests,
        folders,
        environments: Vec::new(),
    }
}

/// Parse a Bruno environment file (`environments/<name>.bru`), extracting
/// `meta { name: ... }` and `vars { key: value }` / `vars:secret { ... }`.
pub fn parse_bruno_env_bru(content: &str, fallback_name: &str) -> Option<HttpEnvironment> {
    let mut name: Option<String> = None;
    let mut vars: Vec<KeyValuePair> = Vec::new();
    let mut block: Option<String> = None;

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
            continue;
        }
        if block.is_none() {
            if let Some(rest) = line.strip_suffix('{').or_else(|| line.strip_suffix('[')) {
                block = Some(rest.trim().to_string());
            }
            continue;
        }
        if line == "}" || line == "]" {
            block = None;
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match block.as_deref() {
            Some("meta") if key == "name" => {
                let cleaned = val.trim_matches('"').trim();
                if !cleaned.is_empty() {
                    name = Some(cleaned.to_string());
                }
            }
            Some("vars" | "vars:secret" | "vars:private" | "secret") => {
                let (enabled, clean_key) = if let Some(rest) = key.strip_prefix('~') {
                    (false, rest.trim())
                } else {
                    (true, key)
                };
                if clean_key.is_empty() {
                    continue;
                }
                let mut kv = KeyValuePair::new(clean_key, val.trim_matches('"'));
                kv.enabled = enabled;
                if let Some(existing) = vars.iter_mut().find(|kv| kv.key == clean_key) {
                    existing.value = kv.value;
                    existing.enabled = enabled;
                } else {
                    vars.push(kv);
                }
            }
            _ => {}
        }
    }

    let name = name
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    if vars.is_empty() {
        None
    } else {
        Some(HttpEnvironment { name, vars })
    }
}

/// Extract the `name:` inside a `.bru` `meta { ... }` block.
fn bru_meta_name(content: &str) -> Option<String> {
    let mut in_meta = false;
    for raw in content.lines() {
        let line = raw.trim();
        if !in_meta {
            if line == "meta {" || line == "meta{" {
                in_meta = true;
            }
            continue;
        }
        if line == "}" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.trim() == "name"
        {
            let name = v.trim().trim_matches('"').trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn normalize_zip_entry(name: &str) -> String {
    let cleaned = name.replace('\\', "/");
    cleaned
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string()
}

pub(super) fn import_zip(bytes: &[u8], fallback_name: &str) -> Result<ImportBundle, String> {
    use std::io::{Cursor, Read};

    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| format!("Invalid zip archive: {e}"))?;

    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("Failed reading zip entry: {e}"))?;
        let raw_name = file.name().map(|n| n.to_string()).unwrap_or_default();
        let name = normalize_zip_entry(&raw_name);
        if name.is_empty()
            || file.is_dir()
            || name.starts_with("__MACOSX/")
            || name.ends_with(".DS_Store")
        {
            continue;
        }
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)
            .map_err(|e| format!("Failed reading '{name}' from zip: {e}"))?;
        files.push((name, buf));
    }

    if files.is_empty() {
        return Err("Zip archive is empty".to_string());
    }

    let has_bruno = files.iter().any(|(n, _)| {
        let lower = n.to_ascii_lowercase();
        lower.ends_with("bruno.json") || lower.ends_with(".bru")
    });

    if has_bruno {
        import_bruno_zip(&files, fallback_name)
    } else {
        // Maybe a zipped Postman collection JSON.
        for (_, data) in &files {
            if let Ok(text) = std::str::from_utf8(data)
                && let Ok(val) = serde_json::from_str::<Value>(text)
                && (val.get("item").is_some() || val.get("request").is_some())
            {
                let requests = parse_postman_collection(&val)?;
                return Ok(bundle_from_requests(requests));
            }
        }
        Err("No Bruno or Postman collection found in zip".to_string())
    }
}

fn import_bruno_zip(
    files: &[(String, Vec<u8>)],
    fallback_name: &str,
) -> Result<ImportBundle, String> {
    // Locate the collection root (directory containing bruno.json, if any).
    let bruno_json = files
        .iter()
        .find(|(n, _)| n.to_ascii_lowercase().ends_with("bruno.json"));
    let root_dir = bruno_json
        .map(|(n, _)| {
            let idx = n.to_ascii_lowercase().rfind("bruno.json").unwrap_or(0);
            n[..idx].trim_end_matches('/').to_string()
        })
        .unwrap_or_default();

    // Collection folder name: bruno.json `name`, else collection.bru meta name,
    // else zip root directory name, else the zip file stem.
    let mut collection_name = bruno_json
        .and_then(|(_, data)| serde_json::from_slice::<Value>(data).ok())
        .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(String::from));
    if collection_name
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        collection_name = files
            .iter()
            .find(|(n, _)| {
                let rel = strip_root(n, &root_dir);
                rel.eq_ignore_ascii_case("collection.bru")
            })
            .and_then(|(_, data)| std::str::from_utf8(data).ok())
            .and_then(bru_meta_name);
    }
    let root_segment = collection_name
        .as_deref()
        .map(sanitize_folder_segment)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            root_dir
                .rsplit('/')
                .next()
                .map(sanitize_folder_segment)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| sanitize_folder_segment(fallback_name));
    let root_segment = if root_segment.is_empty() {
        "Bruno Collection".to_string()
    } else {
        root_segment
    };

    // folder.bru overrides for directory display names.
    let mut folder_names: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut explicit_dirs: Vec<String> = Vec::new();
    for (name, data) in files {
        let rel = strip_root(name, &root_dir);
        if rel.is_empty() {
            continue;
        }
        if rel.rsplit('/').next() == Some("folder.bru") {
            let dir = rel
                .rsplit_once('/')
                .map(|(d, _)| d.to_string())
                .unwrap_or_default();
            if let Ok(text) = std::str::from_utf8(data)
                && let Some(meta) = bru_meta_name(text)
            {
                folder_names.insert(dir.clone(), sanitize_folder_segment(&meta));
            }
            if !dir.is_empty() {
                explicit_dirs.push(dir);
            }
        }
    }

    let mut folders: Vec<String> = Vec::new();
    let mut folder_cache: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut requests: Vec<HttpRequestSpec> = Vec::new();
    let mut environments: Vec<HttpEnvironment> = Vec::new();

    let mut ordered: Vec<&(String, Vec<u8>)> = files.iter().collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));

    for (name, data) in ordered {
        let rel = strip_root(name, &root_dir);
        if rel.is_empty() {
            continue;
        }
        let lower = rel.to_ascii_lowercase();
        if !lower.ends_with(".bru") {
            continue;
        }
        let base = rel.rsplit('/').next().unwrap_or(rel);
        if base.eq_ignore_ascii_case("collection.bru") || base.eq_ignore_ascii_case("folder.bru") {
            continue;
        }
        // Bruno environments live under environments/*.bru; convert to env vars.
        if lower.starts_with("environments/") {
            if let Ok(text) = std::str::from_utf8(data) {
                let stem = base.trim_end_matches(".bru");
                if let Some(env) = parse_bruno_env_bru(text, stem) {
                    environments.push(env);
                }
            }
            continue;
        }
        let Ok(text) = std::str::from_utf8(data) else {
            continue;
        };
        let Ok(mut spec) = parse_bruno_bru(text) else {
            continue;
        };
        if spec.name.trim().is_empty() || spec.name == "Bruno Request" {
            let stem = base.trim_end_matches(".bru");
            if !stem.is_empty() {
                spec.name = stem.to_string();
            }
        }

        let dir = rel
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default();
        let folder_path = if dir.is_empty() {
            root_segment.clone()
        } else {
            if let Some(cached) = folder_cache.get(&dir) {
                cached.clone()
            } else {
                // Build each ancestor segment using folder.bru names when present.
                let mut acc = root_segment.clone();
                let mut rel_dir = String::new();
                for seg in dir.split('/').filter(|s| !s.is_empty()) {
                    if !rel_dir.is_empty() {
                        rel_dir.push('/');
                    }
                    rel_dir.push_str(seg);
                    let display = folder_names
                        .get(&rel_dir)
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| sanitize_folder_segment(seg));
                    if !display.is_empty() {
                        acc.push('/');
                        acc.push_str(&display);
                    }
                }
                folder_cache.insert(dir.clone(), acc.clone());
                acc
            }
        };
        push_folder_with_ancestors(&mut folders, &folder_path);
        spec.folder = Some(folder_path);
        requests.push(spec);
    }

    for dir in &explicit_dirs {
        let mut acc = root_segment.clone();
        let mut rel_dir = String::new();
        for seg in dir.split('/').filter(|s| !s.is_empty()) {
            if !rel_dir.is_empty() {
                rel_dir.push('/');
            }
            rel_dir.push_str(seg);
            let display = folder_names
                .get(&rel_dir)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| sanitize_folder_segment(seg));
            if !display.is_empty() {
                acc.push('/');
                acc.push_str(&display);
            }
        }
        push_folder_with_ancestors(&mut folders, &acc);
    }

    if requests.is_empty() && environments.is_empty() {
        return Err("No valid .bru requests or environments found in zip".to_string());
    }
    Ok(ImportBundle {
        requests,
        folders,
        environments,
    })
}

fn strip_root<'a>(name: &'a str, root: &str) -> &'a str {
    if root.is_empty() {
        name
    } else {
        name.strip_prefix(root)
            .map(|rest| rest.trim_start_matches('/'))
            .unwrap_or("")
    }
}
