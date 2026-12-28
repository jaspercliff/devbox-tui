//! Backend source-code binding stored inside an OpenCollection request's
//! `docs` field as a hidden HTML comment:
//!
//! `<!-- x-code {"file":"...","line":31,"symbol":"getById","manual":true} -->`
//!
//! The collection stays valid OpenCollection 1.0 (no extra request-level
//! fields) and Bruno ignores the comment when rendering request docs.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::modules::http::workspace::expand_work_dir;

// --- marker syntax ---
pub const MARKER_PREFIX: &str = "<!-- x-code ";
pub const MARKER_SUFFIX: &str = " -->";
const DOCS_SEPARATOR: &str = "\n\n";

// --- display ---
const PATH_SEPARATOR: char = '/';
const LINE_SEPARATOR: &str = ":";
const SYMBOL_SEPARATOR: &str = " · ";
const MANUAL_SUFFIX: &str = " (manual)";

// --- repository discovery ---
const REPO_MARKERS: &[&str] = &["settings.gradle.kts", "settings.gradle", ".git"];

// --- error messages ---
const MSG_EMPTY_FILE: &str = "Code link has no file path";
const MSG_ABSOLUTE_PATH: &str = "Code link file must be relative to the code repo";
const MSG_PARENT_TRAVERSAL: &str = "Code link file must stay inside the code repo";

// --- editor jump arguments ---
const LINE_FLAG_PREFIX: &str = "+";
const SYMBOL_FLAG_PREFIX: &str = "+/";
const PATTERN_META_CHARS: &[char] = &['.', '*', '[', ']', '^', '$', '\\', '/'];

/// Source location bound to an HTTP request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeLink {
    /// Path relative to the code repository root.
    pub file: String,
    /// 1-based line number inside `file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// Method / class symbol at `line`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// True when the link was chosen manually (`gl`) instead of generated
    /// from the OpenAPI `x-java-handler` extension.
    #[serde(default, skip_serializing_if = "is_false")]
    pub manual: bool,
}

impl CodeLink {
    pub fn new(
        file: impl Into<String>,
        line: Option<u32>,
        symbol: Option<String>,
        manual: bool,
    ) -> Self {
        Self {
            file: file.into(),
            line,
            symbol,
            manual,
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Render the hidden marker line written into request `docs`.
pub fn marker_line(link: &CodeLink) -> String {
    let payload = serde_json::to_string(link).unwrap_or_default();
    format!("{MARKER_PREFIX}{payload}{MARKER_SUFFIX}")
}

fn is_marker_line(line: &str) -> bool {
    line.starts_with(MARKER_PREFIX) && line.ends_with(MARKER_SUFFIX)
}

/// Extract the first valid code link marker from request `docs`.
pub fn parse_doc_link(docs: &str) -> Option<CodeLink> {
    for raw in docs.lines().rev() {
        let line = raw.trim();
        let Some(payload) = line
            .strip_prefix(MARKER_PREFIX)
            .and_then(|rest| rest.strip_suffix(MARKER_SUFFIX))
        else {
            continue;
        };
        let Ok(link) = serde_json::from_str::<CodeLink>(payload.trim()) else {
            continue;
        };
        if let Some(normalized) = normalize_link(link) {
            return Some(normalized);
        }
    }
    None
}

fn normalize_link(mut link: CodeLink) -> Option<CodeLink> {
    link.file = link.file.trim().to_string();
    validate_link_file(&link.file).ok()?;
    link.line = link.line.filter(|line| *line > 0);
    link.symbol = link
        .symbol
        .map(|symbol| symbol.trim().to_string())
        .filter(|symbol| !symbol.is_empty());
    Some(link)
}

/// Remove the hidden code marker lines and trailing blank lines from `docs`.
pub fn strip_doc_marker(docs: &str) -> String {
    let mut kept: Vec<&str> = docs
        .lines()
        .filter(|line| !is_marker_line(line.trim()))
        .collect();
    while kept.last().is_some_and(|line| line.trim().is_empty()) {
        kept.pop();
    }
    kept.join("\n")
}

/// Replace any existing code marker in `docs` with `link` appended as the
/// last line (separated by a blank line when docs have visible text).
pub fn attach_doc_link(docs: &str, link: &CodeLink) -> String {
    let clean = strip_doc_marker(docs);
    let marker = marker_line(link);
    if clean.trim().is_empty() {
        marker
    } else {
        format!("{clean}{DOCS_SEPARATOR}{marker}")
    }
}

fn validate_link_file(file: &str) -> Result<(), String> {
    if file.trim().is_empty() {
        return Err(MSG_EMPTY_FILE.to_string());
    }
    let path = Path::new(file);
    if path.is_absolute() {
        return Err(MSG_ABSOLUTE_PATH.to_string());
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(MSG_PARENT_TRAVERSAL.to_string());
    }
    Ok(())
}

/// Resolve the code repository root: explicit `config.json#code_repo` first
/// (with `~` expansion and relative paths anchored at `workspace_root`), then
/// walk ancestors of the HTTP workspace looking for Gradle / Git markers.
pub fn resolve_repo_root(workspace_root: &Path, configured: Option<&str>) -> Option<PathBuf> {
    if let Some(raw) = configured.map(str::trim).filter(|raw| !raw.is_empty()) {
        let expanded = expand_work_dir(raw);
        let path = if expanded.is_absolute() {
            expanded
        } else {
            workspace_root.join(expanded)
        };
        return Some(normalize_lexical(&path));
    }
    let mut dir = Some(workspace_root);
    while let Some(cur) = dir {
        if repo_has_marker(cur) {
            return Some(cur.to_path_buf());
        }
        dir = cur.parent();
    }
    None
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Resolve a code link to an absolute path below `repo_root`, rejecting
/// absolute paths and parent-directory traversal.
pub fn resolve_link_path(repo_root: &Path, link: &CodeLink) -> Result<PathBuf, String> {
    validate_link_file(&link.file)?;
    Ok(repo_root.join(&link.file))
}

/// Compact label shown in the `doc` pane, e.g. `SysUserController.java:31 · getById`.
pub fn display_target(link: &CodeLink) -> String {
    let base = link
        .file
        .rsplit(PATH_SEPARATOR)
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(&link.file);
    let location = match link.line {
        Some(line) => format!("{base}{LINE_SEPARATOR}{line}"),
        None => base.to_string(),
    };
    let mut out = match &link.symbol {
        Some(symbol) => format!("{location}{SYMBOL_SEPARATOR}{symbol}"),
        None => location,
    };
    if link.manual {
        out.push_str(MANUAL_SUFFIX);
    }
    out
}

/// Arguments passed to Neovim / Vim before the file path: `+<line>` when the
/// line is known, otherwise `+/<symbol>` to jump to the first match.
pub fn editor_jump_args(line: Option<u32>, symbol: Option<&str>) -> Vec<String> {
    if let Some(line) = line.filter(|line| *line > 0) {
        return vec![format!("{LINE_FLAG_PREFIX}{line}")];
    }
    if let Some(symbol) = symbol.map(str::trim).filter(|symbol| !symbol.is_empty()) {
        return vec![format!("{SYMBOL_FLAG_PREFIX}{}", escape_pattern(symbol))];
    }
    Vec::new()
}

fn escape_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if PATTERN_META_CHARS.contains(&ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// True when `dir` contains a code-repo marker (Gradle settings / `.git`).
pub fn repo_has_marker(dir: &Path) -> bool {
    REPO_MARKERS
        .iter()
        .any(|marker| fs::metadata(dir.join(marker)).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(prefix: &str) -> PathBuf {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "xdeck_code_link_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const CONTROLLER_FILE: &str = "spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/SysUserController.java";

    #[test]
    fn test_marker_roundtrip_and_manual_flag() {
        let link = CodeLink::new(
            CONTROLLER_FILE,
            Some(31),
            Some("getById".to_string()),
            false,
        );
        assert_eq!(
            marker_line(&link),
            format!(
                "<!-- x-code {{\"file\":\"{CONTROLLER_FILE}\",\"line\":31,\"symbol\":\"getById\"}} -->"
            )
        );

        let docs = attach_doc_link("## 用户详情\n说明", &link);
        assert!(docs.starts_with("## 用户详情\n说明\n\n<!-- x-code "));
        assert_eq!(parse_doc_link(&docs), Some(link.clone()));
        assert_eq!(strip_doc_marker(&docs), "## 用户详情\n说明");

        let manual = CodeLink::new(CONTROLLER_FILE, Some(36), Some("list".to_string()), true);
        let replaced = attach_doc_link(&docs, &manual);
        assert_eq!(replaced.matches("x-code").count(), 1);
        assert_eq!(parse_doc_link(&replaced), Some(manual));
        assert_eq!(strip_doc_marker(&replaced), "## 用户详情\n说明");

        let marker_only = attach_doc_link("", &link);
        assert_eq!(marker_only, marker_line(&link));
        assert_eq!(parse_doc_link(&marker_only), Some(link));
        assert_eq!(strip_doc_marker(&marker_only), "");
    }

    #[test]
    fn test_invalid_markers_ignored() {
        assert_eq!(parse_doc_link("no marker"), None);
        assert_eq!(parse_doc_link("<!-- x-code not-json -->"), None);
        assert_eq!(parse_doc_link("<!-- x-code {\"file\":\"\"} -->"), None);
        assert_eq!(
            parse_doc_link("<!-- x-code {\"file\":\"/etc/passwd\",\"line\":1} -->"),
            None
        );
        assert_eq!(
            parse_doc_link("<!-- x-code {\"file\":\"../secret.java\",\"line\":1} -->"),
            None
        );
        // A marker with zero line drops the line but keeps the file binding.
        let parsed =
            parse_doc_link("<!-- x-code {\"file\":\"a/B.java\",\"line\":0,\"symbol\":\"\"} -->")
                .unwrap();
        assert_eq!(parsed.file, "a/B.java");
        assert_eq!(parsed.line, None);
        assert_eq!(parsed.symbol, None);
        assert!(!parsed.manual);
    }

    #[test]
    fn test_resolve_repo_root_and_paths() {
        let root = temp_dir("repo");
        let module = root.join("spring-boot-third/mybatis-spring-boot-starter");
        let requests = root.join("requests");
        fs::create_dir_all(module.join("src/main/java")).unwrap();
        fs::create_dir_all(&requests).unwrap();
        fs::write(root.join("settings.gradle.kts"), "").unwrap();
        let source = root.join(CONTROLLER_FILE);
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, "class SysUserController {}").unwrap();

        assert_eq!(resolve_repo_root(&requests, None), Some(root.clone()));
        assert_eq!(resolve_repo_root(&requests, Some("..")), Some(root.clone()));
        assert!(repo_has_marker(&root));
        let configured = root.join("..").join("repo-other");
        fs::create_dir_all(&configured).unwrap();
        assert_eq!(
            resolve_repo_root(&requests, Some(configured.to_str().unwrap())),
            Some(normalize_lexical(&configured))
        );

        let link = CodeLink::new(
            CONTROLLER_FILE,
            Some(31),
            Some("getById".to_string()),
            false,
        );
        let path = resolve_link_path(&root, &link).unwrap();
        assert!(path.is_file());
        assert!(resolve_link_path(&root, &CodeLink::new("../x.java", None, None, false)).is_err());
        assert!(resolve_link_path(&root, &CodeLink::new("/x.java", None, None, false)).is_err());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&configured);
    }

    #[test]
    fn test_display_target_and_editor_args() {
        let link = CodeLink::new(CONTROLLER_FILE, Some(31), Some("getById".to_string()), true);
        assert_eq!(
            display_target(&link),
            "SysUserController.java:31 · getById (manual)"
        );
        let no_symbol = CodeLink::new("a/B.java", Some(7), None, false);
        assert_eq!(display_target(&no_symbol), "B.java:7");

        assert_eq!(
            editor_jump_args(Some(31), Some("getById")),
            vec!["+31".to_string()]
        );
        assert_eq!(
            editor_jump_args(None, Some("getById")),
            vec!["+/getById".to_string()]
        );
        assert_eq!(
            editor_jump_args(None, Some("a.b")),
            vec!["+/a\\.b".to_string()]
        );
        assert!(editor_jump_args(None, None).is_empty());
        assert!(editor_jump_args(Some(0), Some("  ")).is_empty());
    }
}
