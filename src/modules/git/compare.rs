//! Pure data models for the IDEA-style diff comparison views:
//! side-by-side rows, three-column conflict sides and directory-grouped file rows.

use std::collections::BTreeMap;

use super::client::{GitBranchItem, GitStatusItem};
use super::constants::*;
use super::hunk::parse_hunk_header;

/// How a side-by-side row differs between the old and new side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareRowKind {
    Context,
    /// A removed line paired with an added line (in-place change).
    Modified,
    /// Only present on the old side.
    Removed,
    /// Only present on the new side.
    Added,
    /// A header spanning both sides (`diff --git` / `@@`).
    Section,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareRow {
    pub kind: CompareRowKind,
    pub old_no: Option<usize>,
    pub new_no: Option<usize>,
    pub old_text: Option<String>,
    pub new_text: Option<String>,
    pub section: Option<String>,
}

impl CompareRow {
    fn section(text: &str) -> Self {
        Self {
            kind: CompareRowKind::Section,
            old_no: None,
            new_no: None,
            old_text: None,
            new_text: None,
            section: Some(text.to_string()),
        }
    }
}

type PendingLine = (usize, String);

/// Parse a unified diff into aligned old/new rows, IDEA style: consecutive
/// removed and added blocks are paired line-by-line, leftovers keep an empty
/// filler on the opposite side. Hunk/file headers become spanning sections.
pub fn parse_compare_rows(text: &str) -> Vec<CompareRow> {
    let mut rows: Vec<CompareRow> = Vec::new();
    let mut old_no = 0usize;
    let mut new_no = 0usize;
    let mut removed: Vec<PendingLine> = Vec::new();
    let mut added: Vec<PendingLine> = Vec::new();

    for raw in text.lines() {
        if raw.starts_with(CMP_MARKER_HUNK) {
            flush_changes(&mut rows, &mut removed, &mut added);
            if let Some((o, _, n, _)) = parse_hunk_header(raw) {
                old_no = o;
                new_no = n;
            }
            rows.push(CompareRow::section(raw));
            continue;
        }
        if raw.starts_with(CMP_MARKER_DIFF_GIT) {
            flush_changes(&mut rows, &mut removed, &mut added);
            rows.push(CompareRow::section(raw));
            continue;
        }
        if raw.starts_with(CMP_MARKER_INDEX)
            || raw.starts_with(CMP_MARKER_OLD_FILE)
            || raw.starts_with(CMP_MARKER_NEW_FILE)
        {
            continue;
        }
        if let Some(rest) = raw.strip_prefix(CMP_MARKER_CONTEXT_LINE) {
            flush_changes(&mut rows, &mut removed, &mut added);
            rows.push(CompareRow {
                kind: CompareRowKind::Context,
                old_no: Some(old_no),
                new_no: Some(new_no),
                old_text: Some(rest.to_string()),
                new_text: Some(rest.to_string()),
                section: None,
            });
            old_no += 1;
            new_no += 1;
        } else if let Some(rest) = raw.strip_prefix(CMP_MARKER_OLD_LINE) {
            let no = old_no;
            old_no += 1;
            removed.push((no, rest.to_string()));
        } else if let Some(rest) = raw.strip_prefix(CMP_MARKER_NEW_LINE) {
            let no = new_no;
            new_no += 1;
            added.push((no, rest.to_string()));
        } else {
            // Diff metadata, commit headers and no-newline markers: keep the
            // alignment intact but do not render them as code rows.
            flush_changes(&mut rows, &mut removed, &mut added);
        }
    }
    flush_changes(&mut rows, &mut removed, &mut added);
    rows
}

fn flush_changes(
    rows: &mut Vec<CompareRow>,
    removed: &mut Vec<PendingLine>,
    added: &mut Vec<PendingLine>,
) {
    let pairs = best_pairs(removed, added);
    let mut ri = 0;
    let mut ai = 0;
    let mut pi = 0;
    while ri < removed.len() || ai < added.len() {
        if pi < pairs.len() && pairs[pi].0 == ri && pairs[pi].1 == ai {
            let (old, old_text) = &removed[ri];
            let (new, new_text) = &added[ai];
            rows.push(CompareRow {
                kind: CompareRowKind::Modified,
                old_no: Some(*old),
                new_no: Some(*new),
                old_text: Some(old_text.clone()),
                new_text: Some(new_text.clone()),
                section: None,
            });
            ri += 1;
            ai += 1;
            pi += 1;
        } else if ai < added.len()
            && (ri >= removed.len() || (pi < pairs.len() && pairs[pi].0 == ri))
        {
            let (no, text) = &added[ai];
            rows.push(CompareRow {
                kind: CompareRowKind::Added,
                old_no: None,
                new_no: Some(*no),
                old_text: None,
                new_text: Some(text.clone()),
                section: None,
            });
            ai += 1;
        } else {
            let (no, text) = &removed[ri];
            rows.push(CompareRow {
                kind: CompareRowKind::Removed,
                old_no: Some(*no),
                new_no: None,
                old_text: Some(text.clone()),
                new_text: None,
                section: None,
            });
            ri += 1;
        }
    }
    removed.clear();
    added.clear();
}

/// Align removed/added blocks by maximal total token similarity while keeping
/// the original line order (monotonic matching). Falls back to positional
/// pairing for equal-sized or unusually large blocks.
fn best_pairs(removed: &[PendingLine], added: &[PendingLine]) -> Vec<(usize, usize)> {
    let (n, m) = (removed.len(), added.len());
    if n == 0 || m == 0 {
        return Vec::new();
    }
    if n == m || n > CMP_PAIR_MAX_BLOCK || m > CMP_PAIR_MAX_BLOCK {
        return (0..n.min(m)).map(|i| (i, i)).collect();
    }
    let mut score = vec![vec![0.0f64; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let take = score[i + 1][j + 1] + line_similarity(&removed[i].1, &added[j].1);
            score[i][j] = take.max(score[i + 1][j]).max(score[i][j + 1]);
        }
    }
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        let take = score[i + 1][j + 1] + line_similarity(&removed[i].1, &added[j].1);
        if take >= score[i + 1][j] && take >= score[i][j + 1] {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if score[i + 1][j] >= score[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// One contiguous piece of a modified line that is either unchanged or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WordSegment<'a> {
    pub text: &'a str,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy)]
struct DiffToken<'a> {
    start: usize,
    end: usize,
    text: &'a str,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Split text into word tokens (alphanumeric runs and single punctuation/space).
fn tokenize_for_diff(text: &str) -> Vec<DiffToken<'_>> {
    let mut tokens = Vec::new();
    let mut start = None;
    for (idx, c) in text.char_indices() {
        if is_word_char(c) {
            if start.is_none() {
                start = Some(idx);
            }
        } else {
            if let Some(s) = start.take() {
                tokens.push(DiffToken {
                    start: s,
                    end: idx,
                    text: &text[s..idx],
                });
            }
            let end = idx + c.len_utf8();
            tokens.push(DiffToken {
                start: idx,
                end,
                text: &text[idx..end],
            });
        }
    }
    if let Some(s) = start {
        tokens.push(DiffToken {
            start: s,
            end: text.len(),
            text: &text[s..],
        });
    }
    tokens
}

fn common_prefix_len(a: &str, b: &str) -> usize {
    a.char_indices()
        .zip(b.char_indices())
        .take_while(|((_, ca), (_, cb))| ca == cb)
        .last()
        .map(|((ia, ca), _)| ia + ca.len_utf8())
        .unwrap_or(0)
}

fn common_suffix_len(a: &str, b: &str) -> usize {
    let mut suffix = 0;
    for ((ia, ca), (ib, cb)) in a.char_indices().rev().zip(b.char_indices().rev()) {
        if ca != cb {
            break;
        }
        if ia == 0 || ib == 0 {
            suffix += ca.len_utf8();
            break;
        }
        suffix += ca.len_utf8();
    }
    suffix
}

/// Compute LCS-based unchanged token flags for both sides.
fn lcs_unchanged_flags(old: &[DiffToken<'_>], new: &[DiffToken<'_>]) -> (Vec<bool>, Vec<bool>) {
    let (n, m) = (old.len(), new.len());
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if old[i].text == new[j].text {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut old_flags = vec![false; n];
    let mut new_flags = vec![false; m];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i].text == new[j].text {
            old_flags[i] = true;
            new_flags[j] = true;
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (old_flags, new_flags)
}

fn line_similarity(a: &str, b: &str) -> f64 {
    let old = tokenize_for_diff(a);
    let new = tokenize_for_diff(b);
    if old.is_empty() && new.is_empty() {
        return 1.0;
    }
    let (n, m) = (old.len(), new.len());
    if n.min(m) == 0 {
        return 0.0;
    }
    // Suffix-form 1D LCS: dp[j] = LCS(old[i..], new[j..]) while iterating i
    // backwards; `prev` holds the previous row's dp[j + 1].
    let mut dp = vec![0usize; m + 1];
    for tok in old.iter().rev() {
        let mut prev = 0;
        for j in (0..m).rev() {
            let cur = dp[j];
            dp[j] = if tok.text == new[j].text {
                prev + 1
            } else {
                cur.max(dp[j + 1])
            };
            prev = cur;
        }
    }
    dp[0] as f64 / n.max(m) as f64
}

fn merge_token_segments<'a>(
    mid: &'a str,
    tokens: &[DiffToken<'a>],
    flags: &[bool],
) -> Vec<WordSegment<'a>> {
    let mut segments = Vec::new();
    let mut current: Option<(usize, usize, bool)> = None;
    for (tok, &unchanged) in tokens.iter().zip(flags) {
        let changed = !unchanged;
        match &mut current {
            Some((_, end, flag)) if *flag == changed => *end = tok.end,
            _ => {
                if let Some((start, end, flag)) = current.take() {
                    segments.push(WordSegment {
                        text: &mid[start..end],
                        changed: flag,
                    });
                }
                current = Some((tok.start, tok.end, changed));
            }
        }
    }
    if let Some((start, end, flag)) = current {
        segments.push(WordSegment {
            text: &mid[start..end],
            changed: flag,
        });
    }
    segments
}

fn push_segment<'a>(segs: &mut Vec<WordSegment<'a>>, text: &'a str, changed: bool) {
    if !text.is_empty() {
        segs.push(WordSegment { text, changed });
    }
}

/// Split a modified old/new line pair into unchanged and changed word segments.
/// Common prefix/suffix are kept intact; the middle is aligned via token LCS.
pub fn word_diff_segments<'a>(
    old: &'a str,
    new: &'a str,
) -> (Vec<WordSegment<'a>>, Vec<WordSegment<'a>>) {
    let prefix = common_prefix_len(old, new);
    let old_rest = &old[prefix..];
    let new_rest = &new[prefix..];
    let suffix = common_suffix_len(old_rest, new_rest);
    let old_mid = &old_rest[..old_rest.len() - suffix];
    let new_mid = &new_rest[..new_rest.len() - suffix];

    let mut old_segs = Vec::new();
    let mut new_segs = Vec::new();
    push_segment(&mut old_segs, &old[..prefix], false);
    push_segment(&mut new_segs, &new[..prefix], false);

    let old_tokens = tokenize_for_diff(old_mid);
    let new_tokens = tokenize_for_diff(new_mid);
    if old_tokens.len() > CMP_WORD_DIFF_MAX_TOKENS || new_tokens.len() > CMP_WORD_DIFF_MAX_TOKENS {
        push_segment(&mut old_segs, old_mid, true);
        push_segment(&mut new_segs, new_mid, true);
    } else {
        let (old_flags, new_flags) = lcs_unchanged_flags(&old_tokens, &new_tokens);
        old_segs.extend(merge_token_segments(old_mid, &old_tokens, &old_flags));
        new_segs.extend(merge_token_segments(new_mid, &new_tokens, &new_flags));
    }

    push_segment(&mut old_segs, &old_rest[old_rest.len() - suffix..], false);
    push_segment(&mut new_segs, &new_rest[new_rest.len() - suffix..], false);
    (old_segs, new_segs)
}

/// The three sides of an unmerged file: index stage 2 (ours), the working
/// tree copy with conflict markers (result) and index stage 3 (theirs).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConflictSides {
    pub path: String,
    pub ours: Vec<String>,
    pub result: Vec<String>,
    pub theirs: Vec<String>,
}

impl ConflictSides {
    pub fn line_count(&self) -> usize {
        self.ours
            .len()
            .max(self.result.len())
            .max(self.theirs.len())
    }
}

/// One unresolved conflict block inside the Result text (`<<<<<<<` .. `>>>>>>>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictHunk {
    /// Line index of the opening `<<<<<<<` marker.
    pub start: usize,
    /// Line index of the closing `>>>>>>>` marker (inclusive).
    pub end: usize,
    pub ours: Vec<String>,
    pub theirs: Vec<String>,
}

/// Which side(s) to keep when resolving one conflict hunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictChoice {
    Ours,
    Theirs,
    Both,
}

/// One side of a conflict hunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictSide {
    Ours,
    Theirs,
}

/// Sides of a conflict hunk merged into the Final Result, in apply order.
/// Both sides can be applied at once: clicking `→` then `←` merges Ours then
/// Theirs; clicking `←` then `→` merges Theirs then Ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AppliedSides {
    first: Option<ConflictSide>,
    second: Option<ConflictSide>,
}

impl AppliedSides {
    pub fn single(side: ConflictSide) -> Self {
        Self {
            first: Some(side),
            second: None,
        }
    }

    pub fn both_ours_first() -> Self {
        Self {
            first: Some(ConflictSide::Ours),
            second: Some(ConflictSide::Theirs),
        }
    }

    pub fn has(self, side: ConflictSide) -> bool {
        self.first == Some(side) || self.second == Some(side)
    }

    pub fn is_empty(self) -> bool {
        self.first.is_none()
    }

    /// Add `side` when absent; remove it when present, keeping the remaining
    /// side (and its order) applied.
    pub fn toggle(self, side: ConflictSide) -> Self {
        match (self.first, self.second) {
            (Some(first), Some(second)) if first == side => Self {
                first: Some(second),
                second: None,
            },
            (Some(first), Some(_)) => Self {
                first: Some(first),
                second: None,
            },
            (Some(first), None) if first == side => Self::default(),
            (Some(first), None) => Self {
                first: Some(first),
                second: Some(side),
            },
            _ => Self::single(side),
        }
    }

    /// Replacement lines for `hunk` built from the applied sides in order.
    pub fn lines(self, hunk: &ConflictHunk) -> Vec<String> {
        let mut out = Vec::new();
        for side in [self.first, self.second].into_iter().flatten() {
            match side {
                ConflictSide::Ours => out.extend(hunk.ours.iter().cloned()),
                ConflictSide::Theirs => out.extend(hunk.theirs.iter().cloned()),
            }
        }
        out
    }
}

pub fn parse_conflict_hunks(lines: &[String]) -> Vec<ConflictHunk> {
    let mut hunks = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        if !lines[i].starts_with(CONFLICT_MARKER_OURS) {
            i += 1;
            continue;
        }
        let start = i;
        let mut ours = Vec::new();
        let mut theirs = Vec::new();
        let mut seen_sep = false;
        let mut end = None;
        let mut j = i + 1;
        while j < lines.len() {
            let line = &lines[j];
            if line.starts_with(CONFLICT_MARKER_THEIRS) {
                end = Some(j);
                break;
            }
            if line.starts_with(CONFLICT_MARKER_SEP) {
                seen_sep = true;
            } else if seen_sep {
                theirs.push(line.clone());
            } else {
                ours.push(line.clone());
            }
            j += 1;
        }
        match end {
            Some(end) => {
                hunks.push(ConflictHunk {
                    start,
                    end,
                    ours,
                    theirs,
                });
                i = end + 1;
            }
            None => break,
        }
    }
    hunks
}

/// Replace one conflict block in `lines` with the chosen side(s).
pub fn resolve_conflict_hunk(
    lines: &[String],
    hunk: &ConflictHunk,
    choice: ConflictChoice,
) -> Vec<String> {
    let replacement: Vec<String> = match choice {
        ConflictChoice::Ours => hunk.ours.clone(),
        ConflictChoice::Theirs => hunk.theirs.clone(),
        ConflictChoice::Both => {
            let mut both = hunk.ours.clone();
            both.extend(hunk.theirs.clone());
            both
        }
    };
    replace_conflict_hunk(lines, hunk, &replacement)
}

/// Replace one conflict block in `lines` with arbitrary lines (used when the
/// user hand-picks lines from the Ours / Theirs panes).
pub fn replace_conflict_hunk(
    lines: &[String],
    hunk: &ConflictHunk,
    replacement: &[String],
) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    out.extend_from_slice(&lines[..hunk.start]);
    out.extend_from_slice(replacement);
    out.extend_from_slice(&lines[hunk.end + 1..]);
    out
}

/// Resolve every conflict hunk in `lines` with the same `choice`.
pub fn resolve_all_conflict_hunks(lines: &[String], choice: ConflictChoice) -> Vec<String> {
    let total = parse_conflict_hunks(lines).len();
    let mut out = lines.to_vec();
    for _ in 0..total {
        let hunks = parse_conflict_hunks(&out);
        let Some(hunk) = hunks.first() else {
            break;
        };
        out = resolve_conflict_hunk(&out, hunk, choice);
    }
    out
}

/// One visible row of the Branches list: a Local/Remote/Tags header or a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRow {
    Section(&'static str, usize),
    Item(usize),
}

/// Build the grouped Branches rows, applying a case-insensitive name filter.
pub fn build_branch_rows(branches: &[GitBranchItem], filter: &str) -> Vec<BranchRow> {
    let needle = filter.trim().to_lowercase();
    let sections = [
        (BRANCH_SECTION_LOCAL, super::client::BranchKind::Local),
        (BRANCH_SECTION_REMOTE, super::client::BranchKind::Remote),
        (BRANCH_SECTION_TAGS, super::client::BranchKind::Tag),
    ];
    let mut rows = Vec::new();
    for (label, kind) in sections {
        let items: Vec<usize> = branches
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                b.kind == kind && (needle.is_empty() || b.name.to_lowercase().contains(&needle))
            })
            .map(|(idx, _)| idx)
            .collect();
        if items.is_empty() {
            continue;
        }
        rows.push(BranchRow::Section(label, items.len()));
        rows.extend(items.into_iter().map(BranchRow::Item));
    }
    rows
}

/// One visible row of the Files list: lazygit-style Unstaged / Staged section
/// headers, plus directory and file rows (`index` refers to `GitModule::files`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileRow {
    Section {
        label: &'static str,
    },
    Dir {
        path: String,
        depth: usize,
        collapsed: bool,
    },
    File {
        index: usize,
        depth: usize,
    },
}

impl FileRow {
    pub fn file_index(&self) -> Option<usize> {
        match self {
            Self::File { index, .. } => Some(*index),
            _ => None,
        }
    }

    pub fn is_selectable(&self) -> bool {
        matches!(self, Self::File { .. } | Self::Dir { .. })
    }
}

fn build_rows_for_entries(
    entries: &[(usize, &str)],
    grouped: bool,
    collapsed: &[String],
) -> Vec<FileRow> {
    if !grouped {
        return entries
            .iter()
            .map(|(index, _)| FileRow::File {
                index: *index,
                depth: 0,
            })
            .collect();
    }
    let mut rows = Vec::new();
    emit_level(entries, "", 0, collapsed, &mut rows);
    rows
}

/// Build the Files rows grouped into lazygit-style `Unstaged changes` and
/// `Staged changes` sections (always both when there is any change), each of
/// which can be flat or directory-grouped. Conflicted files stay unstaged.
pub fn build_status_file_rows(
    files: &[GitStatusItem],
    grouped: bool,
    collapsed: &[String],
) -> Vec<FileRow> {
    if files.is_empty() {
        return Vec::new();
    }
    let unstaged: Vec<(usize, &str)> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.is_staged() || f.is_conflicted())
        .map(|(idx, file)| (idx, file.path.as_str()))
        .collect();
    let staged: Vec<(usize, &str)> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| f.is_staged() && !f.is_conflicted())
        .map(|(idx, file)| (idx, file.path.as_str()))
        .collect();
    let mut rows = Vec::new();
    for (label, group) in [
        (LABEL_UNSTAGED_CHANGES, &unstaged),
        (LABEL_STAGED_CHANGES, &staged),
    ] {
        rows.push(FileRow::Section { label });
        rows.extend(build_rows_for_entries(group, grouped, collapsed));
    }
    rows
}

fn emit_level(
    entries: &[(usize, &str)],
    prefix: &str,
    depth: usize,
    collapsed: &[String],
    rows: &mut Vec<FileRow>,
) {
    let mut dirs: BTreeMap<String, Vec<(usize, &str)>> = BTreeMap::new();
    let mut files: Vec<usize> = Vec::new();
    for &(index, rest) in entries {
        match rest.split_once(TREE_PATH_SEPARATOR) {
            Some((head, tail)) => dirs
                .entry(head.to_string())
                .or_default()
                .push((index, tail)),
            None => files.push(index),
        }
    }
    for (name, children) in dirs {
        let path = format!("{prefix}{name}{TREE_DIR_SUFFIX}");
        let is_collapsed = collapsed.iter().any(|c| c == &path);
        rows.push(FileRow::Dir {
            path: path.clone(),
            depth,
            collapsed: is_collapsed,
        });
        if !is_collapsed {
            emit_level(&children, &path, depth + 1, collapsed, rows);
        }
    }
    for index in files {
        rows.push(FileRow::File { index, depth });
    }
}

/// The list row that displays `file_index`, used to restore selection.
pub fn row_for_file(rows: &[FileRow], file_index: usize) -> Option<usize> {
    rows.iter().position(|r| r.file_index() == Some(file_index))
}

/// Last path component (displayed for file rows inside a directory).
pub fn basename(path: &str) -> &str {
    path.rsplit(TREE_PATH_SEPARATOR).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_file_rows(paths: &[&str], grouped: bool, collapsed: &[String]) -> Vec<FileRow> {
        let files: Vec<GitStatusItem> = paths
            .iter()
            .map(|path| GitStatusItem {
                path: (*path).to_string(),
                index_status: ' ',
                worktree_status: 'M',
            })
            .collect();
        build_status_file_rows(&files, grouped, collapsed)
    }

    const SAMPLE: &str = "\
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
    fn test_compare_rows_pair_removed_and_added() {
        let rows = parse_compare_rows(SAMPLE);
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0].kind, CompareRowKind::Section);
        assert_eq!(rows[1].kind, CompareRowKind::Section);
        assert_eq!(rows[2].kind, CompareRowKind::Context);
        assert_eq!(rows[2].old_no, Some(1));
        assert_eq!(rows[3].kind, CompareRowKind::Modified);
        assert_eq!(rows[3].old_text.as_deref(), Some("    let x = 1;"));
        assert_eq!(rows[3].new_text.as_deref(), Some("    let x = 2;"));
        assert_eq!(rows[3].new_no, Some(2));
        assert_eq!(rows[4].kind, CompareRowKind::Added);
        assert_eq!(rows[4].old_text, None);
        assert_eq!(rows[4].new_no, Some(3));
        assert_eq!(rows[5].kind, CompareRowKind::Context);
        assert_eq!(rows[5].old_no, Some(3));
    }

    #[test]
    fn test_compare_rows_unpaired_removed() {
        let diff = "@@ -3,1 +3,1 @@\n ctx\n-old\n+new\n+extra\n";
        let rows = parse_compare_rows(diff);
        assert_eq!(rows[2].kind, CompareRowKind::Modified);
        assert_eq!(rows[3].kind, CompareRowKind::Added);
        assert_eq!(rows[3].new_no, Some(5));
    }

    #[test]
    fn test_compare_rows_ignores_plain_text() {
        assert!(parse_compare_rows("Working tree clean.").is_empty());
    }

    #[test]
    fn test_build_flat_rows() {
        let paths = ["a.rs", "src/b.rs"];
        assert_eq!(
            build_file_rows(&paths, false, &[]),
            vec![
                FileRow::Section {
                    label: LABEL_UNSTAGED_CHANGES
                },
                FileRow::File { index: 0, depth: 0 },
                FileRow::File { index: 1, depth: 0 },
                FileRow::Section {
                    label: LABEL_STAGED_CHANGES
                },
            ]
        );
    }

    #[test]
    fn test_build_rows_splits_staged_and_unstaged_sections() {
        let files = [
            GitStatusItem {
                path: "b.rs".to_string(),
                index_status: 'M',
                worktree_status: ' ',
            },
            GitStatusItem {
                path: "a.rs".to_string(),
                index_status: ' ',
                worktree_status: 'M',
            },
        ];
        let rows = build_status_file_rows(&files, false, &[]);
        assert_eq!(
            rows,
            vec![
                FileRow::Section {
                    label: LABEL_UNSTAGED_CHANGES
                },
                FileRow::File { index: 1, depth: 0 },
                FileRow::Section {
                    label: LABEL_STAGED_CHANGES
                },
                FileRow::File { index: 0, depth: 0 },
            ]
        );
        assert!(rows.iter().any(|row| !row.is_selectable()));
    }

    #[test]
    fn test_build_grouped_rows_and_collapse() {
        let paths = ["src/main.rs", "src/lib/a.rs", "README.md"];
        let rows = build_file_rows(&paths, true, &[]);
        assert_eq!(
            rows[0],
            FileRow::Section {
                label: LABEL_UNSTAGED_CHANGES
            }
        );
        assert_eq!(
            rows[1],
            FileRow::Dir {
                path: "src/".to_string(),
                depth: 0,
                collapsed: false
            }
        );
        assert_eq!(
            rows[2],
            FileRow::Dir {
                path: "src/lib/".to_string(),
                depth: 1,
                collapsed: false
            }
        );
        assert_eq!(rows[3], FileRow::File { index: 1, depth: 2 });
        assert_eq!(rows[4], FileRow::File { index: 0, depth: 1 });
        assert_eq!(rows[5], FileRow::File { index: 2, depth: 0 });
        assert_eq!(
            rows[6],
            FileRow::Section {
                label: LABEL_STAGED_CHANGES
            }
        );
        assert_eq!(row_for_file(&rows, 1), Some(3));

        let collapsed = vec!["src/".to_string()];
        let rows = build_file_rows(&paths, true, &collapsed);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2], FileRow::File { index: 2, depth: 0 });
        assert_eq!(row_for_file(&rows, 0), None);
    }

    #[test]
    fn test_path_helpers() {
        assert_eq!(basename("src/modules/git/state.rs"), "state.rs");
        assert_eq!(basename("README.md"), "README.md");
    }

    #[test]
    fn test_conflict_line_count() {
        let sides = ConflictSides {
            path: "a.txt".to_string(),
            ours: vec!["a".to_string()],
            result: vec!["a".to_string(), "b".to_string(), "c".to_string()],
            theirs: vec!["x".to_string(), "y".to_string()],
        };
        assert_eq!(sides.line_count(), 3);
    }

    const TWO_HUNKS: &str = "\
header
<<<<<<< HEAD
ours-1
=======
theirs-1
>>>>>>> feat
middle
<<<<<<< HEAD
ours-2
=======
theirs-2
>>>>>>> feat
tail
";

    fn two_hunk_lines() -> Vec<String> {
        TWO_HUNKS.lines().map(|l| l.to_string()).collect()
    }

    #[test]
    fn test_resolve_conflict_hunk_supports_left_right_and_both() {
        let lines = two_hunk_lines();
        let hunk = &parse_conflict_hunks(&lines)[0];
        assert_eq!(
            resolve_conflict_hunk(&lines, hunk, ConflictChoice::Ours),
            vec![
                "header",
                "ours-1",
                "middle",
                "<<<<<<< HEAD",
                "ours-2",
                "=======",
                "theirs-2",
                ">>>>>>> feat",
                "tail"
            ]
        );
        assert_eq!(
            resolve_conflict_hunk(&lines, hunk, ConflictChoice::Theirs),
            vec![
                "header",
                "theirs-1",
                "middle",
                "<<<<<<< HEAD",
                "ours-2",
                "=======",
                "theirs-2",
                ">>>>>>> feat",
                "tail"
            ]
        );
        let both = resolve_conflict_hunk(&lines, hunk, ConflictChoice::Both);
        assert_eq!(&both[..4], &["header", "ours-1", "theirs-1", "middle"]);
        assert_eq!(parse_conflict_hunks(&both).len(), 1);
    }

    #[test]
    fn test_replace_conflict_hunk_with_hand_picked_lines() {
        let lines = two_hunk_lines();
        let hunk = &parse_conflict_hunks(&lines)[0];
        let picked = vec!["picked-a".to_string(), "picked-b".to_string()];
        let replaced = replace_conflict_hunk(&lines, hunk, &picked);
        assert_eq!(
            replaced,
            vec![
                "header",
                "picked-a",
                "picked-b",
                "middle",
                "<<<<<<< HEAD",
                "ours-2",
                "=======",
                "theirs-2",
                ">>>>>>> feat",
                "tail"
            ]
        );
        assert_eq!(parse_conflict_hunks(&replaced).len(), 1);
    }

    #[test]
    fn test_resolve_all_conflict_hunks_resolves_every_block() {
        let lines = two_hunk_lines();
        let resolved = resolve_all_conflict_hunks(&lines, ConflictChoice::Both);
        assert_eq!(
            resolved,
            vec![
                "header", "ours-1", "theirs-1", "middle", "ours-2", "theirs-2", "tail"
            ]
        );
        assert!(parse_conflict_hunks(&resolved).is_empty());
        let ours = resolve_all_conflict_hunks(&lines, ConflictChoice::Ours);
        assert_eq!(ours, vec!["header", "ours-1", "middle", "ours-2", "tail"]);
    }

    #[test]
    fn test_word_diff_segments_marks_only_changed_token() {
        let (old, new) = word_diff_segments("let x = 1;", "let x = 2;");
        let old_text: String = old.iter().map(|s| s.text).collect();
        let new_text: String = new.iter().map(|s| s.text).collect();
        assert_eq!(old_text, "let x = 1;");
        assert_eq!(new_text, "let x = 2;");
        assert!(old.iter().any(|s| s.text == "1" && s.changed));
        assert!(new.iter().any(|s| s.text == "2" && s.changed));
        assert!(old.iter().any(|s| s.text == "let x = " && !s.changed));
    }

    #[test]
    fn test_word_diff_segments_handles_utf8_and_insertions() {
        let (old, new) = word_diff_segments("中文=旧值;", "中文=新值;额外");
        assert_eq!(old.iter().map(|s| s.text).collect::<String>(), "中文=旧值;");
        assert_eq!(
            new.iter().map(|s| s.text).collect::<String>(),
            "中文=新值;额外"
        );
        assert!(!old[0].changed);
        assert!(old.iter().any(|s| s.changed));
        assert!(new.iter().any(|s| s.changed));
    }

    #[test]
    fn test_best_pairs_aligns_similar_lines_out_of_position() {
        let removed = vec![
            (1, "fn alpha() {}".to_string()),
            (2, "fn beta() {}".to_string()),
        ];
        let added = vec![
            (1, "let unrelated = 42;".to_string()),
            (2, "fn alpha_v2() {}".to_string()),
            (3, "fn beta() {}".to_string()),
        ];
        let rows = {
            let mut rows = Vec::new();
            let mut r = removed.clone();
            let mut a = added.clone();
            flush_changes(&mut rows, &mut r, &mut a);
            rows
        };
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].kind, CompareRowKind::Added);
        assert_eq!(rows[1].kind, CompareRowKind::Modified);
        assert_eq!(rows[1].old_no, Some(1));
        assert_eq!(rows[1].new_no, Some(2));
        assert_eq!(rows[2].kind, CompareRowKind::Modified);
        assert_eq!(rows[2].old_no, Some(2));
        assert_eq!(rows[2].new_no, Some(3));
    }
}
