//! Locate Controller source files and method declaration lines inside a
//! code repository, so generated requests can reference `FQCN#method` from
//! the OpenAPI `x-java-handler` extension.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::modules::http::code_link::CodeLink;

pub const SRC_MAIN_JAVA: &str = "/src/main/java/";
pub const ROOT_SRC_MAIN_JAVA: &str = "src/main/java/";
const JAVA_SUFFIX: &str = ".java";
const HANDLER_SEPARATOR: char = '#';
const WINDOWS_SEPARATOR: char = '\\';
const UNIX_SEPARATOR: &str = "/";
const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".gradle",
    ".idea",
    "build",
    "bin",
    "target",
    "out",
    "node_modules",
];
const LINE_COMMENT_PREFIX: &str = "//";
const BLOCK_COMMENT_PREFIX: &str = "*";
const BLOCK_COMMENT_START: &str = "/*";
const RETURN_PREFIX: &str = "return ";
const NEW_PREFIX: &str = "new ";
const JAVA_MODIFIERS: &[&str] = &[
    "public",
    "protected",
    "private",
    "static",
    "final",
    "abstract",
    "synchronized",
    "native",
    "default",
    "strictfp",
];
const IDENT_EXTRA: &[char] = &['_', '$'];

/// Repository-wide index of `src/main/java` sources keyed by FQCN.
pub struct SourceIndex {
    repo_root: PathBuf,
    fqcn_to_file: Option<HashMap<String, PathBuf>>,
}

impl SourceIndex {
    pub fn new(repo_root: &Path) -> Self {
        Self {
            repo_root: repo_root.to_path_buf(),
            fqcn_to_file: None,
        }
    }

    /// Locate `FQCN#method`; returns `None` when the source file is unknown.
    pub fn locate(&mut self, handler: &str) -> Option<CodeLink> {
        let handler = handler.trim();
        if handler.is_empty() {
            return None;
        }
        let sep = handler.find(HANDLER_SEPARATOR)?;
        if sep == 0 || sep + HANDLER_SEPARATOR.len_utf8() >= handler.len() {
            return None;
        }
        let fqcn = handler[..sep].trim();
        let method = handler[sep + HANDLER_SEPARATOR.len_utf8()..].trim();
        if fqcn.is_empty() || method.is_empty() {
            return None;
        }
        let file = self.index().get(fqcn)?.clone();
        let relative = file
            .strip_prefix(&self.repo_root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace(WINDOWS_SEPARATOR, UNIX_SEPARATOR);
        let line = find_method_line(&file, method);
        let line = u32::try_from(line).ok().filter(|line| *line > 0);
        Some(CodeLink::new(
            relative,
            line,
            Some(method.to_string()),
            false,
        ))
    }

    fn index(&mut self) -> &HashMap<String, PathBuf> {
        if self.fqcn_to_file.is_none() {
            let mut index = HashMap::new();
            if self.repo_root.is_dir() {
                collect_sources(&self.repo_root, &self.repo_root, &mut index);
            }
            self.fqcn_to_file = Some(index);
        }
        self.fqcn_to_file.as_ref().expect("index initialized")
    }
}

/// Module directory prefix before `src/main/java/` (e.g.
/// `spring-boot-third/mybatis-spring-boot-starter`); empty when not a
/// standard Gradle module source.
pub fn module_dir_of(repo_relative_file: &str) -> String {
    match split_module_source(repo_relative_file) {
        Some((module_dir, _)) => module_dir.to_string(),
        None => String::new(),
    }
}

/// Split `module/src/main/java/pkg/Class.java` into
/// `("module", "pkg/Class.java")`.
fn split_module_source(repo_relative_file: &str) -> Option<(&str, &str)> {
    if let Some(index) = repo_relative_file.find(SRC_MAIN_JAVA) {
        let module_dir = &repo_relative_file[..index];
        let tail = &repo_relative_file[index + SRC_MAIN_JAVA.len()..];
        return Some((module_dir, tail));
    }
    repo_relative_file
        .strip_prefix(ROOT_SRC_MAIN_JAVA)
        .map(|tail| ("", tail))
}

fn collect_sources(root: &Path, dir: &Path, index: &mut HashMap<String, PathBuf>) {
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
            if IGNORED_DIRS.contains(&name) || name.starts_with('.') {
                continue;
            }
            collect_sources(root, &path, index);
            continue;
        }
        if !file_type.is_file() || !name.ends_with(JAVA_SUFFIX) {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace(WINDOWS_SEPARATOR, UNIX_SEPARATOR);
        let Some((module_dir, tail)) = split_module_source(&relative) else {
            continue;
        };
        if module_dir
            .split(UNIX_SEPARATOR)
            .any(|segment| IGNORED_DIRS.contains(&segment))
        {
            continue;
        }
        let Some(class_tail) = tail.strip_suffix(JAVA_SUFFIX) else {
            continue;
        };
        let fqcn = class_tail.replace(UNIX_SEPARATOR, ".");
        if !fqcn.is_empty() {
            index.entry(fqcn).or_insert(path);
        }
    }
}

/// 1-based declaration line of `method` inside `file`, or -1 when not found.
///
/// Prefers a line that starts with Java modifiers; otherwise keeps the first
/// candidate that does not look like a call site.
pub fn find_method_line(file: &Path, method: &str) -> i32 {
    let Ok(content) = fs::read_to_string(file) else {
        return -1;
    };
    let mut fallback = -1i32;
    for (index, raw) in content.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.starts_with(LINE_COMMENT_PREFIX)
            || trimmed.starts_with(BLOCK_COMMENT_PREFIX)
            || trimmed.starts_with(BLOCK_COMMENT_START)
        {
            continue;
        }
        if !contains_method_call(trimmed, method) {
            continue;
        }
        if is_declaration_line(trimmed, method) {
            return index as i32 + 1;
        }
        if fallback < 0
            && !trimmed.ends_with(';')
            && !trimmed.starts_with(RETURN_PREFIX)
            && !trimmed.contains('=')
            && !trimmed.starts_with(NEW_PREFIX)
        {
            fallback = index as i32 + 1;
        }
    }
    fallback
}

/// `\bmethod\s*\(` without pulling in a regex dependency.
fn contains_method_call(line: &str, method: &str) -> bool {
    if method.is_empty() {
        return false;
    }
    for (index, _) in line.match_indices(method) {
        let boundary = match line[..index].chars().next_back() {
            None => true,
            Some(previous) => !is_ident_char(previous),
        };
        if !boundary {
            continue;
        }
        let after = &line[index + method.len()..];
        if after.trim_start().starts_with('(') {
            return true;
        }
    }
    false
}

fn is_declaration_line(line: &str, method: &str) -> bool {
    let mut rest = line;
    let mut modifiers = 0usize;
    while let Some(next) = strip_modifier(rest) {
        rest = next;
        modifiers += 1;
    }
    modifiers > 0 && contains_method_call(rest, method)
}

fn strip_modifier(rest: &str) -> Option<&str> {
    for modifier in JAVA_MODIFIERS {
        let Some(after) = rest.strip_prefix(modifier) else {
            continue;
        };
        let mut chars = after.chars();
        let Some(separator) = chars.next() else {
            continue;
        };
        if separator.is_whitespace() {
            return Some(chars.as_str().trim_start());
        }
    }
    None
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || IDENT_EXTRA.contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

    const CONTROLLER_FILE: &str =
        "spring-boot-third/demo/src/main/java/com/example/DemoController.java";
    const CONTROLLER_SOURCE: &str = r#"package com.example;

public class DemoController {
    private final Service service;

    public String list() {
        return service.list();
    }

    public String getById(Long id) {
        return service.getById(id);
    }
}
"#;

    fn temp_repo() -> PathBuf {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("xdeck_ocgen_source_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&root);
        let controller = root.join(CONTROLLER_FILE);
        fs::create_dir_all(controller.parent().unwrap()).unwrap();
        fs::write(&controller, CONTROLLER_SOURCE).unwrap();
        // Build output must never be indexed.
        let stale = root.join("spring-boot-third/demo/build/generated/DemoController.java");
        fs::create_dir_all(stale.parent().unwrap()).unwrap();
        fs::write(&stale, "class DemoController {}").unwrap();
        root
    }

    #[test]
    fn test_locate_source_file_and_method_line() {
        let repo = temp_repo();
        let mut index = SourceIndex::new(&repo);

        let link = index
            .locate("com.example.DemoController#getById")
            .expect("handler located");
        assert_eq!(link.file, CONTROLLER_FILE);
        assert_eq!(link.line, Some(10));
        assert_eq!(link.symbol.as_deref(), Some("getById"));
        assert!(!link.manual);
        assert_eq!(module_dir_of(&link.file), "spring-boot-third/demo");

        let missing = index
            .locate("com.example.DemoController#missing")
            .expect("file located");
        assert_eq!(missing.line, None);
        assert!(index.locate("com.example.Unknown#x").is_none());
        assert!(index.locate("").is_none());
        assert!(index.locate("no-separator").is_none());

        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn test_module_dir_of_handles_root_level_source() {
        assert_eq!(
            module_dir_of("spring-boot-third/mybatis-spring-boot-starter/src/main/java/A.java"),
            "spring-boot-third/mybatis-spring-boot-starter"
        );
        assert_eq!(module_dir_of("src/main/java/A.java"), "");
        assert_eq!(module_dir_of("random/A.java"), "");
    }
}
