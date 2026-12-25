//! Unified diff parsing and patch construction for hunk / line staging.

use super::constants::*;

pub const HUNK_CONTEXT_LINES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
    Meta,
}

impl DiffLineKind {
    pub fn from_prefix(c: char) -> Option<Self> {
        match c {
            LINE_DIFF_CTX => Some(Self::Context),
            LINE_DIFF_ADD => Some(Self::Added),
            LINE_DIFF_DEL => Some(Self::Removed),
            LINE_DIFF_NO_NEWLINE => Some(Self::Meta),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
}

impl DiffLine {
    pub fn is_change(&self) -> bool {
        matches!(self.kind, DiffLineKind::Added | DiffLineKind::Removed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffHunk {
    pub header: String,
    pub old_start: usize,
    pub new_start: usize,
    pub lines: Vec<DiffLine>,
}

impl DiffHunk {
    /// Return the half-open `[start, end)` range of diff lines to include when
    /// staging/unstaging a single changed line, keeping up to `context`
    /// adjacent context lines on each side.
    pub fn window_for_line(&self, line_idx: usize, context: usize) -> Option<(usize, usize)> {
        let line = self.lines.get(line_idx)?;
        if !line.is_change() {
            return None;
        }
        let mut start = line_idx;
        let mut end = line_idx + 1;
        while start > 0 && start.saturating_sub(line_idx) < context {
            if self.lines[start - 1].kind != DiffLineKind::Context {
                break;
            }
            start -= 1;
        }
        while end < self.lines.len() && end - (line_idx + 1) < context {
            if self.lines[end].kind != DiffLineKind::Context {
                break;
            }
            end += 1;
        }
        Some((start, end))
    }

    /// Build a standalone unified diff patch covering `lines[start..end]`.
    pub fn build_patch(&self, path: &str, start: usize, end: usize) -> Option<String> {
        let slice = self.lines.get(start..end)?;
        if slice.is_empty() || !slice.iter().any(|l| l.is_change()) {
            return None;
        }
        let mut old_count = 0usize;
        let mut new_count = 0usize;
        let mut first_old = None;
        let mut first_new = None;
        for line in slice {
            match line.kind {
                DiffLineKind::Context => {
                    first_old.get_or_insert(line.old_line?);
                    first_new.get_or_insert(line.new_line?);
                    old_count += 1;
                    new_count += 1;
                }
                DiffLineKind::Removed => {
                    first_old.get_or_insert(line.old_line?);
                    first_new.get_or_insert(line.new_line?);
                    old_count += 1;
                }
                DiffLineKind::Added => {
                    first_old.get_or_insert(line.old_line?);
                    first_new.get_or_insert(line.new_line?);
                    new_count += 1;
                }
                DiffLineKind::Meta => {}
            }
        }
        let base_old = first_old.unwrap_or(self.old_start);
        let base_new = first_new.unwrap_or(self.new_start);
        let old_start = if old_count == 0 {
            base_old.saturating_sub(1)
        } else {
            base_old
        };
        let new_start = if new_count == 0 {
            base_new.saturating_sub(1)
        } else {
            base_new
        };

        let mut patch = String::new();
        patch.push_str(PATCH_DIFF_PREFIX);
        patch.push_str(path);
        patch.push_str(PATCH_DIFF_MIDDLE);
        patch.push_str(path);
        patch.push('\n');
        if slice
            .iter()
            .any(|l| l.kind == DiffLineKind::Added && l.old_line == Some(0))
        {
            patch.push_str(PATCH_NEW_FILE_DEV_NULL);
        } else {
            patch.push_str(PATCH_FROM_PREFIX);
            patch.push_str(path);
        }
        patch.push('\n');
        if slice
            .iter()
            .any(|l| l.kind == DiffLineKind::Removed && l.new_line == Some(0))
        {
            patch.push_str(PATCH_DELETED_FILE_DEV_NULL);
        } else {
            patch.push_str(PATCH_TO_PREFIX);
            patch.push_str(path);
        }
        patch.push('\n');
        patch.push_str(PATCH_HUNK_PREFIX);
        push_hunk_range(&mut patch, old_start, old_count);
        patch.push_str(PATCH_HUNK_MIDDLE);
        push_hunk_range(&mut patch, new_start, new_count);
        patch.push_str(PATCH_HUNK_SUFFIX);
        patch.push('\n');
        for line in slice {
            patch.push_str(&line.text);
            patch.push('\n');
        }
        Some(patch)
    }
}

/// Unified diff omits the `,count` suffix when the range covers exactly one line.
fn push_hunk_range(patch: &mut String, start: usize, count: usize) {
    patch.push_str(&start.to_string());
    if count != HUNK_SINGLE_LINE {
        patch.push(PATCH_HUNK_COUNT_SEPARATOR);
        patch.push_str(&count.to_string());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffFile {
    pub path: String,
    pub hunks: Vec<DiffHunk>,
}

/// Parse the output of `git diff --no-ext-diff --unified=3 -- <path>`.
pub fn parse_diff_files(text: &str) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut current_path: Option<String> = None;
    let mut current_hunk: Option<DiffHunk> = None;
    let mut old_line = 0usize;
    let mut new_line = 0usize;

    for raw in text.lines() {
        if let Some(rest) = raw.strip_prefix(MARKER_DIFF_GIT) {
            finish_hunk(&mut current_hunk, &mut files, current_path.clone());
            current_path = parse_diff_git_path(rest);
            continue;
        }
        if raw.starts_with("--- ") {
            if let Some(path) = raw.strip_prefix("--- ").and_then(clean_git_path)
                && path != DEV_NULL
            {
                current_path = Some(path);
            }
            continue;
        }
        if raw.starts_with("+++ ") {
            continue;
        }
        if raw.starts_with(MARKER_HUNK) {
            finish_hunk(&mut current_hunk, &mut files, current_path.clone());
            if let Some((o, oc, n, _nc)) = parse_hunk_header(raw) {
                old_line = o;
                new_line = n;
                let _ = oc;
                current_hunk = Some(DiffHunk {
                    header: raw.to_string(),
                    old_start: o,
                    new_start: n,
                    lines: Vec::new(),
                });
            }
            continue;
        }
        let Some(hunk) = current_hunk.as_mut() else {
            continue;
        };
        let first = raw.chars().next();
        let Some(kind) = first.and_then(DiffLineKind::from_prefix) else {
            continue;
        };
        let (o_line, n_line) = match kind {
            DiffLineKind::Context => {
                let o = old_line;
                let n = new_line;
                old_line += 1;
                new_line += 1;
                (Some(o), Some(n))
            }
            DiffLineKind::Removed => {
                let o = old_line;
                let n = new_line;
                old_line += 1;
                (Some(o), Some(n))
            }
            DiffLineKind::Added => {
                let o = old_line;
                let n = new_line;
                new_line += 1;
                (Some(o), Some(n))
            }
            DiffLineKind::Meta => (None, None),
        };
        hunk.lines.push(DiffLine {
            kind,
            text: raw.to_string(),
            old_line: o_line,
            new_line: n_line,
        });
    }
    finish_hunk(&mut current_hunk, &mut files, current_path);
    files
}

fn finish_hunk(
    current_hunk: &mut Option<DiffHunk>,
    files: &mut Vec<DiffFile>,
    path: Option<String>,
) {
    let Some(hunk) = current_hunk.take() else {
        return;
    };
    let Some(path) = path else {
        return;
    };
    if let Some(file) = files.iter_mut().find(|f| f.path == path) {
        file.hunks.push(hunk);
    } else {
        files.push(DiffFile {
            path,
            hunks: vec![hunk],
        });
    }
}

/// Parse `@@ -old_start[,old_count] +new_start[,new_count] @@`.
pub fn parse_hunk_header(line: &str) -> Option<(usize, usize, usize, usize)> {
    let rest = line.strip_prefix(MARKER_HUNK)?.trim_start();
    let (old_part, rest) = rest.split_once(' ')?;
    let new_part = rest.split_once(' ').map_or(rest, |(n, _)| n);
    let old = parse_range(old_part.strip_prefix('-')?)?;
    let new = parse_range(new_part.strip_prefix('+')?)?;
    Some((old.0, old.1, new.0, new.1))
}

fn parse_range(s: &str) -> Option<(usize, usize)> {
    let (start, count) = match s.split_once(',') {
        Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
        None => (s.parse().ok()?, 1),
    };
    Some((start, count))
}

fn parse_diff_git_path(rest: &str) -> Option<String> {
    let mut parts = rest.split_whitespace();
    let old = parts.next()?;
    let new = parts.next().unwrap_or(old);
    clean_git_path(new).or_else(|| clean_git_path(old))
}

fn clean_git_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"');
    let path = trimmed
        .strip_prefix("a/")
        .or_else(|| trimmed.strip_prefix("b/"))
        .unwrap_or(trimmed);
    if path.is_empty() {
        None
    } else {
        Some(path.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DIFF: &str = "\
diff --git a/src/main.rs b/src/main.rs
index 1111111..2222222 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,4 +1,6 @@
 fn main() {
-    let x = 1;
+    let x = 2;
+    let y = 3;
     println!(\"{x}\");
 }
";

    #[test]
    fn test_parse_hunk_header() {
        assert_eq!(
            parse_hunk_header("@@ -10,7 +10,8 @@ fn main()"),
            Some((10, 7, 10, 8))
        );
        assert_eq!(parse_hunk_header("@@ -1 +1 @@"), Some((1, 1, 1, 1)));
        assert_eq!(parse_hunk_header("@@ -0,0 +1 @@"), Some((0, 0, 1, 1)));
        assert_eq!(parse_hunk_header("not a hunk"), None);
    }

    #[test]
    fn test_parse_diff_files_and_lines() {
        let files = parse_diff_files(SAMPLE_DIFF);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "src/main.rs");
        assert_eq!(files[0].hunks.len(), 1);
        let hunk = &files[0].hunks[0];
        assert_eq!(hunk.old_start, 1);
        assert_eq!(hunk.new_start, 1);
        assert_eq!(hunk.lines.len(), 6);
        assert_eq!(hunk.lines[0].kind, DiffLineKind::Context);
        assert_eq!(hunk.lines[0].old_line, Some(1));
        assert_eq!(hunk.lines[1].kind, DiffLineKind::Removed);
        assert_eq!(hunk.lines[2].kind, DiffLineKind::Added);
        assert_eq!(hunk.lines[2].new_line, Some(2));
    }

    #[test]
    fn test_window_for_single_added_line() {
        let files = parse_diff_files(SAMPLE_DIFF);
        let hunk = &files[0].hunks[0];
        let (s, e) = hunk.window_for_line(3, HUNK_CONTEXT_LINES).unwrap();
        assert_eq!((s, e), (3, 6));
        let patch = hunk.build_patch(&files[0].path, s, e).unwrap();
        assert!(patch.contains("@@ -3,2 +3,3 @@"));
        assert!(patch.contains("+    let y = 3;"));
        assert!(!patch.contains("-    let x = 1;"));
    }

    #[test]
    fn test_window_for_single_removed_line() {
        let files = parse_diff_files(SAMPLE_DIFF);
        let hunk = &files[0].hunks[0];
        let (s, e) = hunk.window_for_line(1, 1).unwrap();
        assert_eq!((s, e), (0, 2));
        let patch = hunk.build_patch(&files[0].path, s, e).unwrap();
        assert!(patch.contains("@@ -1,2 +1 @@"));
        assert!(patch.contains("-    let x = 1;"));
        assert!(!patch.contains("+    let x = 2;"));
    }

    #[test]
    fn test_build_full_hunk_patch() {
        let files = parse_diff_files(SAMPLE_DIFF);
        let hunk = &files[0].hunks[0];
        let patch = hunk
            .build_patch(&files[0].path, 0, hunk.lines.len())
            .unwrap();
        assert!(patch.contains("@@ -1,4 +1,5 @@"));
        assert!(patch.contains("-    let x = 1;"));
        assert!(patch.contains("+    let y = 3;"));
    }

    #[test]
    fn test_context_only_window_returns_none() {
        let files = parse_diff_files(SAMPLE_DIFF);
        let hunk = &files[0].hunks[0];
        assert_eq!(hunk.window_for_line(0, 3), None);
        assert_eq!(hunk.build_patch("src/main.rs", 0, 1), None);
    }
}
