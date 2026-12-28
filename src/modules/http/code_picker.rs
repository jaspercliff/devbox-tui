//! fzf-lua style backend source picker used by `gl`: scans source files under
//! the code repository, fuzzy-ranks classes / methods, previews the selected
//! file and binds the chosen location back into the request `doc` marker.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::modules::http::code_link::{self, CodeLink};
use crate::modules::http::fuzzy::rank_with_keys;

// --- messages ---
const MSG_NO_REPO: &str = "No code repo found · set code_repo in config.json";
const MSG_REPO_MISSING: &str = "Code repo not found: ";
const MSG_NO_SOURCE: &str = "No source files found under ";

// --- scanning ---
const IGNORED_DIRS: &[&str] = &[
    "build",
    "out",
    "target",
    "bin",
    "dist",
    "node_modules",
    "vendor",
];
const SOURCE_EXTENSIONS: &[&str] = &["java", "kt", "rs", "go", "py", "ts", "tsx", "js", "jsx"];
const JAVA_EXTENSION: &str = "java";
const HIDDEN_PREFIX: char = '.';
const WINDOWS_SEPARATOR: char = '\\';
const UNIX_SEPARATOR: &str = "/";

// --- lightweight Java declaration parsing ---
const JAVA_TYPE_KEYWORDS: &[&str] = &["class", "interface", "enum", "record"];
const JAVA_NON_METHOD_KEYWORDS: &[&str] = &[
    "if",
    "for",
    "while",
    "switch",
    "catch",
    "return",
    "new",
    "throw",
    "else",
    "try",
    "do",
    "case",
    "assert",
    "synchronized",
    "super",
    "this",
    "package",
    "import",
    "class",
    "interface",
    "enum",
    "record",
    "when",
    "yield",
];
const IDENT_EXTRA_CHARS: &[char] = &['_', '$'];
const ANNOTATION_PREFIX: char = '@';
const LINE_COMMENT_PREFIX: &str = "//";
const BLOCK_COMMENT_PREFIX: &str = "*";
const MULTILINE_COMMENT_START: &str = "/*";
const LAMBDA_ARROW: &str = "->";
const PAREN_OPEN: char = '(';
const PAREN_CLOSE: char = ')';
const ASSIGN_EQ: char = '=';
const DOT: char = '.';

// --- preview ---
const PREVIEW_CONTEXT_LINES: usize = 8;
pub(super) const PREVIEW_SCROLL_STEP: isize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeCandidate {
    /// Repository-relative path with `/` separators.
    pub file: String,
    /// 1-based declaration line.
    pub line: u32,
    /// Class or method name.
    pub symbol: String,
}

impl CodeCandidate {
    /// Manual binding always marks `manual: true` so regenerating requests
    /// keeps the hand-picked location.
    pub fn to_code_link(&self) -> CodeLink {
        CodeLink::new(
            self.file.clone(),
            Some(self.line),
            Some(self.symbol.clone()),
            true,
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct CodePickerState {
    pub active: bool,
    pub query: String,
    pub root: Option<PathBuf>,
    pub candidates: Vec<CodeCandidate>,
    /// Indices into `candidates`, best fuzzy match first.
    pub filtered: Vec<usize>,
    /// Index into `filtered`.
    pub selected: usize,
    /// Full file content of the selected candidate for the preview pane.
    pub preview: Vec<String>,
    /// Zero-based target line inside `preview`.
    pub preview_target: usize,
    /// First visible preview line.
    pub preview_scroll: usize,
    /// Lowercased `symbol file:line` haystacks, parallel to `candidates`.
    keys: Vec<String>,
    /// Last scanned repository root; keeps the expensive scan cached between
    /// `gl` opens (use `Ctrl-r` to rescan).
    cache_root: Option<PathBuf>,
}

impl CodePickerState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(
        &mut self,
        workspace_root: &Path,
        configured_repo: Option<&str>,
    ) -> Result<(), String> {
        let Some(root) = code_link::resolve_repo_root(workspace_root, configured_repo) else {
            return Err(MSG_NO_REPO.to_string());
        };
        if !root.is_dir() {
            return Err(format!("{MSG_REPO_MISSING}{}", root.display()));
        }
        let needs_scan =
            self.cache_root.as_deref() != Some(root.as_path()) || self.candidates.is_empty();
        if needs_scan {
            self.load_from(&root)?;
        }
        self.active = true;
        self.query.clear();
        self.root = Some(root);
        self.filtered.clear();
        self.selected = 0;
        self.preview.clear();
        self.preview_target = 0;
        self.preview_scroll = 0;
        self.recompute();
        Ok(())
    }

    /// Rescan the repository root (updates the cached candidates) and keep
    /// the current query.
    pub fn reload(&mut self) -> Result<(), String> {
        let Some(root) = self.root.clone() else {
            return Err(MSG_NO_REPO.to_string());
        };
        self.load_from(&root)?;
        self.recompute();
        Ok(())
    }

    fn load_from(&mut self, root: &Path) -> Result<(), String> {
        let candidates = scan_candidates(root);
        if candidates.is_empty() {
            return Err(format!("{MSG_NO_SOURCE}{}", root.display()));
        }
        self.keys = candidates.iter().map(search_key).collect();
        self.candidates = candidates;
        self.cache_root = Some(root.to_path_buf());
        Ok(())
    }

    pub fn close(&mut self) {
        self.active = false;
        self.query.clear();
        self.filtered.clear();
        self.selected = 0;
        self.preview.clear();
        self.preview_target = 0;
        self.preview_scroll = 0;
    }

    pub fn recompute(&mut self) {
        if self.keys.len() != self.candidates.len() {
            self.keys = self.candidates.iter().map(search_key).collect();
        }
        self.filtered = rank_with_keys(&self.keys, &self.query);
        self.selected = 0;
        self.refresh_preview();
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            self.selected = 0;
            self.preview.clear();
            self.preview_target = 0;
            self.preview_scroll = 0;
            return;
        }
        let len = self.filtered.len() as isize;
        let current = (self.selected as isize).clamp(0, len - 1);
        self.selected = (current + delta).rem_euclid(len) as usize;
        self.refresh_preview();
    }

    pub fn scroll_preview(&mut self, delta: isize) {
        if self.preview.is_empty() {
            self.preview_scroll = 0;
            return;
        }
        let max = self.preview.len().saturating_sub(1) as isize;
        self.preview_scroll = (self.preview_scroll as isize + delta).clamp(0, max) as usize;
    }

    pub fn selected_candidate(&self) -> Option<&CodeCandidate> {
        self.filtered
            .get(self.selected)
            .and_then(|index| self.candidates.get(*index))
    }

    fn refresh_preview(&mut self) {
        self.preview.clear();
        self.preview_target = 0;
        self.preview_scroll = 0;
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some((file, line)) = self
            .selected_candidate()
            .map(|candidate| (candidate.file.clone(), candidate.line))
        else {
            return;
        };
        let Ok(content) = fs::read_to_string(root.join(&file)) else {
            return;
        };
        self.preview = content.lines().map(str::to_string).collect();
        self.preview_target = line.saturating_sub(1) as usize;
        self.preview_scroll = self.preview_target.saturating_sub(PREVIEW_CONTEXT_LINES);
    }
}

/// Recursively collect source symbols below `repo_root` (skips build output,
/// hidden directories, symlinks and non-source files).
pub fn scan_candidates(repo_root: &Path) -> Vec<CodeCandidate> {
    let mut out = Vec::new();
    collect_dir(repo_root, repo_root, &mut out);
    out.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then(a.line.cmp(&b.line))
            .then(a.symbol.cmp(&b.symbol))
    });
    out
}

fn collect_dir(root: &Path, dir: &Path, out: &mut Vec<CodeCandidate>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if name.starts_with(HIDDEN_PREFIX) || IGNORED_DIRS.contains(&name) {
                continue;
            }
            collect_dir(root, &path, out);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        if !SOURCE_EXTENSIONS
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
        {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace(WINDOWS_SEPARATOR, UNIX_SEPARATOR);
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if extension.eq_ignore_ascii_case(JAVA_EXTENSION) {
            let before = out.len();
            parse_java_candidates(&relative, &content, out);
            if out.len() == before {
                push_file_candidate(&path, relative, out);
            }
        } else {
            push_file_candidate(&path, relative, out);
        }
    }
}

fn push_file_candidate(path: &Path, relative: String, out: &mut Vec<CodeCandidate>) {
    let fallback = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(UNIX_SEPARATOR);
    out.push(CodeCandidate {
        file: relative,
        line: 1,
        symbol: fallback.to_string(),
    });
}

fn parse_java_candidates(relative: &str, content: &str, out: &mut Vec<CodeCandidate>) {
    for (index, raw) in content.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with(BLOCK_COMMENT_PREFIX)
            || trimmed.starts_with(LINE_COMMENT_PREFIX)
            || trimmed.starts_with(MULTILINE_COMMENT_START)
            || trimmed.starts_with(ANNOTATION_PREFIX)
        {
            continue;
        }
        let symbol = extract_type_symbol(trimmed).or_else(|| extract_method_symbol(trimmed));
        if let Some(symbol) = symbol {
            out.push(CodeCandidate {
                file: relative.to_string(),
                line: index as u32 + 1,
                symbol,
            });
        }
    }
}

fn extract_type_symbol(line: &str) -> Option<String> {
    let mut tokens = line.split_whitespace();
    while let Some(token) = tokens.next() {
        if JAVA_TYPE_KEYWORDS.contains(&token) {
            let next = tokens.next()?;
            let symbol = next.trim_matches(|ch: char| {
                !(ch.is_alphanumeric() || IDENT_EXTRA_CHARS.contains(&ch))
            });
            return is_identifier(symbol).then(|| symbol.to_string());
        }
    }
    None
}

fn extract_method_symbol(line: &str) -> Option<String> {
    if line.starts_with(ANNOTATION_PREFIX) || line.contains(LAMBDA_ARROW) {
        return None;
    }
    let open = line.find(PAREN_OPEN)?;
    if !line[open..].contains(PAREN_CLOSE) {
        return None;
    }
    let prefix = line[..open].trim();
    if prefix.is_empty() || prefix.contains(ASSIGN_EQ) {
        return None;
    }
    let parts: Vec<&str> = prefix.split_whitespace().collect();
    if parts.len() < 2 || JAVA_NON_METHOD_KEYWORDS.contains(&parts[0]) {
        return None;
    }
    let name = *parts.last()?;
    if name.contains(DOT) || !is_identifier(name) || JAVA_NON_METHOD_KEYWORDS.contains(&name) {
        return None;
    }
    Some(name.to_string())
}

fn is_identifier(raw: &str) -> bool {
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic() || IDENT_EXTRA_CHARS.contains(&first))
        && chars.all(|ch| ch.is_alphanumeric() || IDENT_EXTRA_CHARS.contains(&ch))
}

/// Lowercased search key (`symbol file:line`) for one candidate.
fn search_key(candidate: &CodeCandidate) -> String {
    format!("{} {}:{}", candidate.symbol, candidate.file, candidate.line).to_lowercase()
}

#[cfg(test)]
pub fn rank_candidates(candidates: &[CodeCandidate], query: &str) -> Vec<usize> {
    let keys: Vec<String> = candidates.iter().map(search_key).collect();
    rank_with_keys(&keys, query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::http::fuzzy::fuzzy_score;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    const CONTROLLER_PATH: &str = "spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/SysUserController.java";
    const CONTROLLER_SOURCE: &str = r#"package com.jasper.controller;

@RestController
@RequestMapping("/sysUsers")
public class SysUserController {

    @GetMapping
    public List<SysUser> list() {
        return service.list();
    }

    @GetMapping("/{id}")
    public SysUser getById(@PathVariable Long id) {
        return service.getById(id);
    }
}"#;

    fn temp_repo() -> PathBuf {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("xdeck_code_picker_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("requests")).unwrap();
        fs::write(root.join("settings.gradle.kts"), "").unwrap();
        let source = root.join(CONTROLLER_PATH);
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, CONTROLLER_SOURCE).unwrap();
        root
    }

    #[test]
    fn test_scan_candidates_parses_java_and_ignores_build_dirs() {
        let root = temp_repo();
        let build_file = root.join("build/generated/GeneratedController.java");
        fs::create_dir_all(build_file.parent().unwrap()).unwrap();
        fs::write(
            &build_file,
            "public class GeneratedController {\n  public void leaked() {}\n}\n",
        )
        .unwrap();
        let hidden_file = root.join(".git/Ignored.java");
        fs::create_dir_all(hidden_file.parent().unwrap()).unwrap();
        fs::write(&hidden_file, "public class Ignored {\n}\n").unwrap();

        let candidates = scan_candidates(&root);
        let controller: Vec<&CodeCandidate> = candidates
            .iter()
            .filter(|candidate| candidate.file == CONTROLLER_PATH)
            .collect();
        let symbols: Vec<(&str, u32)> = controller
            .iter()
            .map(|candidate| (candidate.symbol.as_str(), candidate.line))
            .collect();
        assert_eq!(
            symbols,
            vec![("SysUserController", 5), ("list", 8), ("getById", 13)]
        );
        assert!(
            candidates
                .iter()
                .all(|candidate| !candidate.file.contains("build/"))
        );
        assert!(
            candidates
                .iter()
                .all(|candidate| !candidate.file.contains(".git/"))
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_fuzzy_ranking_prefers_symbol_matches() {
        let root = temp_repo();
        let candidates = scan_candidates(&root);

        let by_symbol = rank_candidates(&candidates, "getbyid");
        assert_eq!(candidates[by_symbol[0]].symbol, "getById");

        let by_list = rank_candidates(&candidates, "list");
        assert_eq!(candidates[by_list[0]].symbol, "list");

        let multi_token = rank_candidates(&candidates, "controller getby");
        assert_eq!(candidates[multi_token[0]].symbol, "getById");

        assert!(rank_candidates(&candidates, "zzzzzz").is_empty());
        assert_eq!(rank_candidates(&candidates, "   ").len(), candidates.len());
        assert!(fuzzy_score("sysusercontroller list", "suc").is_some());
        assert!(fuzzy_score("sysusercontroller", "xyz").is_none());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_picker_open_query_preview_and_close() {
        let root = temp_repo();
        let mut picker = CodePickerState::new();
        picker.open(&root.join("requests"), None).unwrap();
        assert!(picker.active);
        assert_eq!(picker.root.as_deref(), Some(root.as_path()));
        assert!(picker.filtered.len() >= 3);
        assert_eq!(
            picker.selected_candidate().unwrap().symbol,
            "SysUserController"
        );
        assert_eq!(picker.preview_target, 4);
        assert!(picker.preview[4].contains("class SysUserController"));

        picker.query = "getbyid".to_string();
        picker.recompute();
        assert_eq!(picker.selected_candidate().unwrap().symbol, "getById");
        assert_eq!(picker.preview_target, 12);
        assert!(picker.preview[12].contains("public SysUser getById"));

        picker.scroll_preview(-100);
        assert_eq!(picker.preview_scroll, 0);
        picker.scroll_preview(PREVIEW_SCROLL_STEP);
        assert!(picker.preview_scroll <= PREVIEW_SCROLL_STEP as usize);

        picker.query = "no-such-symbol".to_string();
        picker.recompute();
        assert!(picker.selected_candidate().is_none());
        assert!(picker.preview.is_empty());
        picker.move_selection(1);

        picker.close();
        assert!(!picker.active);
        assert!(picker.query.is_empty());
        assert!(picker.filtered.is_empty());
        assert!(!picker.candidates.is_empty());

        // Reopening reuses the cached scan; Ctrl-r (reload) picks up new files.
        let extra = root.join(
            "spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/ExtraController.java",
        );
        fs::write(&extra, "public class ExtraController {\n}\n").unwrap();
        picker.open(&root.join("requests"), None).unwrap();
        assert!(
            picker
                .candidates
                .iter()
                .all(|candidate| candidate.symbol != "ExtraController")
        );
        picker.reload().unwrap();
        assert!(
            picker
                .candidates
                .iter()
                .any(|candidate| candidate.symbol == "ExtraController")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_picker_open_errors() {
        let empty =
            std::env::temp_dir().join(format!("xdeck_code_picker_empty_{}", std::process::id()));
        let _ = fs::remove_dir_all(&empty);
        fs::create_dir_all(&empty).unwrap();
        let mut picker = CodePickerState::new();
        assert!(picker.open(&empty, None).is_err());
        assert!(!picker.active);
        let _ = fs::remove_dir_all(&empty);
    }
}
