//! Naming and YAML scalar helpers shared by the OpenCollection generator.
//! Quoting rules stay compatible with the OpenCollection reader in
//! `modules::http::oc_yaml`.

const DIR_REPLACEMENT: char = '-';
const DIR_DEFAULT: &str = "default";
const STEM_DEFAULT: &str = "operation";
const BOOLEAN_NULL_LITERALS: &[&str] = &["true", "false", "null", "yes", "no", "~"];
const QUOTE_TRIGGERS: &[char] = &[
    ':', '#', '[', ']', '{', '}', '"', '\'', '\n', '\r', '\t', ',', '&', '*', '!', '?', '|', '>',
    '%', '@', '`',
];
const INVALID_DIR_CHARS: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Directory name: drop filesystem-invalid characters, collapse whitespace
/// into `-`, keep CJK characters.
pub fn dir(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_whitespace() || INVALID_DIR_CHARS.contains(&ch) {
            if !out.ends_with(DIR_REPLACEMENT) {
                out.push(DIR_REPLACEMENT);
            }
        } else {
            out.push(ch);
        }
    }
    let cleaned = out.trim_matches(DIR_REPLACEMENT);
    if cleaned.is_empty() {
        DIR_DEFAULT.to_string()
    } else {
        cleaned.to_string()
    }
}

/// File stem (without `.yml`): keep ASCII alphanumerics, `_`, `-` and CJK.
pub fn file_stem(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        let allowed = ch.is_ascii_alphanumeric()
            || ch == '_'
            || ch == '-'
            || ('\u{4e00}'..='\u{9fff}').contains(&ch);
        if allowed {
            out.push(ch);
        } else if !out.ends_with(DIR_REPLACEMENT) {
            out.push(DIR_REPLACEMENT);
        }
    }
    let cleaned = out.trim_matches(DIR_REPLACEMENT);
    if cleaned.is_empty() {
        STEM_DEFAULT.to_string()
    } else {
        cleaned.to_string()
    }
}

/// YAML scalar: write bare when safe, otherwise double-quote and escape.
pub fn quote(raw: &str) -> String {
    let needs_quote = needs_quote(raw);
    if !needs_quote {
        return raw.to_string();
    }
    let mut escaped = String::with_capacity(raw.len() + 2);
    escaped.push('"');
    for ch in raw.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other => escaped.push(other),
        }
    }
    escaped.push('"');
    escaped
}

fn needs_quote(raw: &str) -> bool {
    if raw.is_empty()
        || raw.chars().any(|ch| QUOTE_TRIGGERS.contains(&ch))
        || raw.starts_with(|ch: char| ch == '-' || ch.is_whitespace())
        || raw.ends_with(char::is_whitespace)
    {
        return true;
    }
    if number_like(raw) {
        return true;
    }
    let lowered = raw.to_ascii_lowercase();
    BOOLEAN_NULL_LITERALS.contains(&lowered.as_str())
}

fn number_like(raw: &str) -> bool {
    let trimmed = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let mut parts = trimmed.split('.');
    let Some(integer) = parts.next() else {
        return false;
    };
    if integer.is_empty() || !integer.chars().all(|ch| ch.is_ascii_digit()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(fraction) => {
            parts.next().is_none()
                && !fraction.is_empty()
                && fraction.chars().all(|ch| ch.is_ascii_digit())
        }
    }
}

/// OpenAPI path template `/users/{id}` → OpenCollection `/users/:id`.
pub fn colon_path(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let mut out = String::with_capacity(path.len());
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] == '{' {
            let mut end = index + 1;
            while end < chars.len() && chars[end] != '}' && chars[end] != '/' {
                end += 1;
            }
            if end < chars.len() && chars[end] == '}' && end > index + 1 {
                out.push(':');
                out.extend(chars[index + 1..end].iter());
                index = end + 1;
                continue;
            }
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dir_sanitizes_invalid_and_keeps_cjk() {
        assert_eq!(dir("sys-user-controller"), "sys-user-controller");
        assert_eq!(dir("a/b:c"), "a-b-c");
        assert_eq!(dir("  用户 管理  "), "用户-管理");
        assert_eq!(dir("   "), "default");
    }

    #[test]
    fn test_file_stem_sanitizes_and_falls_back() {
        assert_eq!(file_stem("getById"), "getById");
        assert_eq!(file_stem("get user"), "get-user");
        assert_eq!(file_stem("---"), "operation");
        assert_eq!(file_stem("用户列表"), "用户列表");
    }

    #[test]
    fn test_quote_matches_opencollection_yaml_rules() {
        assert_eq!(quote("abc"), "abc");
        assert_eq!(quote(""), "\"\"");
        assert_eq!(quote("a:b"), "\"a:b\"");
        assert_eq!(quote("1"), "\"1\"");
        assert_eq!(quote("1.5"), "\"1.5\"");
        assert_eq!(quote("true"), "\"true\"");
        assert_eq!(quote("True"), "\"True\"");
        assert_eq!(quote("null"), "\"null\"");
        assert_eq!(quote(" lead"), "\" lead\"");
        assert_eq!(quote("trail "), "\"trail \"");
        assert_eq!(quote("-dash"), "\"-dash\"");
        assert_eq!(quote("a\nb"), "\"a\\nb\"");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote("http://localhost:8080"), "\"http://localhost:8080\"");
        assert_eq!(quote("2026-01-01"), "2026-01-01");
    }

    #[test]
    fn test_colon_path_converts_variables_only() {
        assert_eq!(colon_path("/sysUsers"), "/sysUsers");
        assert_eq!(colon_path("/sysUsers/{id}"), "/sysUsers/:id");
        assert_eq!(colon_path("/a/{x}/b/{y}"), "/a/:x/b/:y");
        assert_eq!(colon_path("/a/{}/b"), "/a/{}/b");
        assert_eq!(colon_path("/a/{x/y}/b"), "/a/{x/y}/b");
    }
}
