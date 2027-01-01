use super::*;

pub(crate) fn parse_porcelain_status(output: &str) -> Vec<GitStatusItem> {
    output
        .lines()
        .filter_map(|line| {
            let bytes = line.as_bytes();
            if bytes.len() < PORCELAIN_LINE_MIN_LEN {
                return None;
            }
            let index_status = bytes[0] as char;
            let worktree_status = bytes[1] as char;
            let raw_path = &line[PORCELAIN_PATH_OFFSET..];
            let path = if let Some((_, new_path)) = raw_path.split_once(MARKER_RENAME) {
                new_path.to_string()
            } else {
                raw_path.to_string()
            };
            Some(GitStatusItem {
                path,
                index_status,
                worktree_status,
            })
        })
        .collect()
}

pub(crate) fn parse_branches(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            if let Some(rest) = trimmed.strip_prefix(MARKER_BRANCH_CURRENT) {
                Some(GitBranchItem::simple(
                    rest.trim().to_string(),
                    true,
                    BranchKind::Local,
                ))
            } else {
                Some(GitBranchItem::simple(
                    trimmed.to_string(),
                    false,
                    BranchKind::Local,
                ))
            }
        })
        .collect()
}

/// Parse `%(upstream:track)` such as `[ahead 1, behind 2]` / `[gone]`.
pub(crate) fn parse_track(track: &str) -> (usize, usize, bool) {
    let trimmed = track.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed == TRACK_GONE_MARKER {
        return (0, 0, true);
    }
    let mut ahead = 0usize;
    let mut behind = 0usize;
    for part in trimmed.split(',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix(TRACK_AHEAD_PREFIX) {
            ahead = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = part.strip_prefix(TRACK_BEHIND_PREFIX) {
            behind = rest.trim().parse().unwrap_or(0);
        }
    }
    (ahead, behind, false)
}

pub(crate) fn parse_local_branch_refs(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(REF_FIELD_SEP).collect();
            if fields.len() < 4 {
                return None;
            }
            let name = fields[1].trim();
            if name.is_empty() {
                return None;
            }
            let (ahead, behind, gone) = parse_track(fields[3]);
            Some(GitBranchItem {
                name: name.to_string(),
                is_current: fields[0].trim() == BRANCH_HEAD_MARK,
                kind: BranchKind::Local,
                upstream: fields[2].trim().to_string(),
                ahead,
                behind,
                gone,
            })
        })
        .collect()
}

/// True for automated pull-request branches (e.g. `origin/dependabot/...`)
/// that should not clutter the Branches list.
pub(crate) fn is_ignored_remote_branch(short_ref: &str) -> bool {
    let branch = short_ref
        .split_once(TREE_PATH_SEPARATOR)
        .map_or(short_ref, |(_, branch)| branch);
    IGNORED_REMOTE_BRANCH_PREFIXES
        .iter()
        .any(|prefix| branch.starts_with(prefix))
}

pub(crate) fn parse_remote_branch_refs(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(REF_FIELD_SEP);
            let name = fields.next()?.trim();
            let symref = fields.next().unwrap_or("").trim();
            if name.is_empty()
                || !symref.is_empty()
                || name.ends_with(REMOTE_HEAD_SUFFIX)
                || is_ignored_remote_branch(name)
            {
                return None;
            }
            Some(GitBranchItem::simple(
                name.to_string(),
                false,
                BranchKind::Remote,
            ))
        })
        .collect()
}

pub(crate) fn parse_tag_refs(output: &str) -> Vec<GitBranchItem> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| GitBranchItem::simple(line.to_string(), false, BranchKind::Tag))
        .collect()
}

/// Build the grouped Branches view from the three `for-each-ref` outputs.
pub(crate) fn parse_branch_refs(local: &str, remote: &str, tags: &str) -> Vec<GitBranchItem> {
    let mut branches = parse_local_branch_refs(local);
    branches.extend(parse_remote_branch_refs(remote));
    branches.extend(parse_tag_refs(tags));
    branches
}

/// Parse `git log -g --pretty=format:%h%x1f%an%x1f%ar%x1f%gd%x1f%gs`.
pub(crate) fn parse_reflog(output: &str) -> Vec<GitCommitItem> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(GRAPH_FIELD_SEPARATOR).collect();
            if fields.len() < 5 {
                return None;
            }
            Some(GitCommitItem {
                hash: fields[0].to_string(),
                author: fields[1].to_string(),
                date: format!("{} · {}", fields[2], fields[3]),
                subject: fields[4].to_string(),
            })
        })
        .collect()
}

pub(crate) fn graph_to_commits(graph: &[GraphRow]) -> Vec<GitCommitItem> {
    graph
        .iter()
        .map(|row| GitCommitItem {
            hash: row.hash.clone(),
            author: row.author.clone(),
            date: row.date.clone(),
            subject: row.subject.clone(),
        })
        .collect()
}

pub(crate) fn parse_commits(output: &str) -> Vec<GitCommitItem> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\t');
            let hash = parts.next()?.to_string();
            let author = parts.next()?.to_string();
            let date = parts.next()?.to_string();
            let subject = parts.next().unwrap_or("").to_string();
            Some(GitCommitItem {
                hash,
                author,
                date,
                subject,
            })
        })
        .collect()
}

/// Split `git show --stat --patch` output into commit metadata and per-file
/// patches for the commit file list. The indented header block before the
/// first `diff --git` provides hash / author / date / full message; each file
/// chunk keeps its full patch text for the diff view.
pub(crate) fn parse_commit_show(output: &str) -> CommitDetail {
    let mut meta = CommitMeta::default();
    let mut message_lines: Vec<String> = Vec::new();
    let mut message_started = false;
    let mut message_finished = false;
    let mut files: Vec<CommitFileItem> = Vec::new();
    let mut current: Option<CommitFileItem> = None;

    for line in output.lines() {
        if line.starts_with(CMP_MARKER_DIFF_GIT) {
            if let Some(file) = current.take() {
                files.push(file);
            }
            current = Some(CommitFileItem {
                path: diff_header_path(line).unwrap_or_default(),
                status: COMMIT_STATUS_MODIFIED,
                patch: String::new(),
            });
            push_patch_line(current.as_mut(), line);
            continue;
        }
        if let Some(file) = current.as_mut() {
            if line.starts_with(SHOW_NEW_FILE_MARKER) {
                file.status = COMMIT_STATUS_ADDED;
            } else if line.starts_with(SHOW_DELETED_FILE_MARKER) {
                file.status = COMMIT_STATUS_DELETED;
            } else if line.starts_with(SHOW_COPY_FROM_MARKER) {
                file.status = COMMIT_STATUS_COPIED;
            } else if line.starts_with(SHOW_RENAME_FROM_MARKER) {
                file.status = COMMIT_STATUS_RENAMED;
            } else if let Some(rest) = line.strip_prefix(SHOW_RENAME_TO_MARKER) {
                file.status = COMMIT_STATUS_RENAMED;
                let renamed = rest.trim();
                if !renamed.is_empty() {
                    file.path = renamed.to_string();
                }
            }
            push_patch_line(Some(file), line);
            continue;
        }
        parse_commit_header_line(
            line,
            &mut meta,
            &mut message_lines,
            &mut message_started,
            &mut message_finished,
        );
    }
    if let Some(file) = current.take() {
        files.push(file);
    }
    while message_lines.last().is_some_and(|l| l.is_empty()) {
        message_lines.pop();
    }
    meta.message = message_lines.join("\n");
    CommitDetail { meta, files }
}

/// Parse one header line of `git show` before the first `diff --git`.
pub(crate) fn parse_commit_header_line(
    line: &str,
    meta: &mut CommitMeta,
    message_lines: &mut Vec<String>,
    message_started: &mut bool,
    message_finished: &mut bool,
) {
    if let Some(rest) = line.strip_prefix(SHOW_COMMIT_PREFIX) {
        meta.hash = rest
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string();
    } else if let Some(rest) = line.strip_prefix(SHOW_AUTHOR_PREFIX) {
        meta.author = rest
            .split(SHOW_AUTHOR_EMAIL_PREFIX)
            .next()
            .unwrap_or(rest)
            .trim()
            .to_string();
    } else if let Some(rest) = line.strip_prefix(SHOW_DATE_PREFIX) {
        meta.date = rest.trim().to_string();
    } else if let Some(rest) = line.strip_prefix(SHOW_MESSAGE_INDENT) {
        if !*message_finished {
            *message_started = true;
            message_lines.push(rest.to_string());
        }
    } else if *message_started && !line.trim().is_empty() {
        // `---` / stat lines after the message end the indented block.
        *message_finished = true;
    }
}

pub(crate) fn push_patch_line(file: Option<&mut CommitFileItem>, line: &str) {
    if let Some(file) = file {
        file.patch.push_str(line);
        file.patch.push('\n');
    }
}

pub(crate) fn diff_header_path(line: &str) -> Option<String> {
    let rest = line.strip_prefix(CMP_MARKER_DIFF_GIT)?.trim_start();
    let raw_new = rest
        .rsplit_once(SHOW_B_PATH_PREFIX)
        .map(|(_, new)| new)
        .or_else(|| rest.split_whitespace().last())
        .unwrap_or(rest);
    let path = raw_new
        .trim()
        .trim_matches('"')
        .strip_prefix(SHOW_PATH_PREFIX_B)
        .or_else(|| {
            raw_new
                .trim()
                .trim_matches('"')
                .strip_prefix(SHOW_PATH_PREFIX_A)
        })
        .unwrap_or(raw_new.trim().trim_matches('"'));
    (!path.is_empty()).then(|| path.to_string())
}

pub(crate) fn parse_stashes(output: &str) -> Vec<GitStashItem> {
    output
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (index_str, message) = trimmed.split_once(':')?;
            let index = index_str
                .trim()
                .strip_prefix(MARKER_STASH_PREFIX)?
                .trim_end_matches('}')
                .parse()
                .ok()?;
            Some(GitStashItem {
                index,
                message: message.trim().to_string(),
            })
        })
        .collect()
}

pub(crate) async fn state_marker_exists(dir: &Path, git_dir: &str, marker: &str) -> bool {
    let resolved = Path::new(git_dir);
    let full = if resolved.is_absolute() {
        resolved.join(marker)
    } else {
        dir.join(resolved).join(marker)
    };
    tokio::fs::metadata(full).await.is_ok() || tokio::fs::metadata(dir.join(marker)).await.is_ok()
}

pub(crate) async fn load_snapshot() -> Result<GitSnapshot, String> {
    let top = run_git_quiet(CMD_TOPLEVEL).await?;
    let top = top.trim();
    let top_path = PathBuf::from(top);
    let repo_name = top_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(DEFAULT_REPO_NAME)
        .to_string();

    let branch = run_git_quiet(CMD_HEAD_BRANCH)
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| DEFAULT_BRANCH.to_string());

    let status_out = run_git_quiet(CMD_STATUS).await?;
    let files = parse_porcelain_status(&status_out);

    let local_out = run_git_quiet(CMD_LOCAL_BRANCH_REFS)
        .await
        .unwrap_or_default();
    let remote_out = run_git_quiet(CMD_REMOTE_BRANCH_REFS)
        .await
        .unwrap_or_default();
    let tag_out = run_git_quiet(CMD_TAG_REFS).await.unwrap_or_default();
    let mut branches = parse_branch_refs(&local_out, &remote_out, &tag_out);
    if branches.is_empty() {
        let branch_out = run_git_quiet(CMD_BRANCH_LIST).await.unwrap_or_default();
        branches = parse_branches(&branch_out);
    }
    let (ahead, behind) = branches
        .iter()
        .find(|b| b.is_current && b.kind == BranchKind::Local)
        .map(|b| (b.ahead, b.behind))
        .unwrap_or((0, 0));

    let remote_info_out = run_git_quiet(CMD_REMOTE_VERBOSE).await.unwrap_or_default();
    let remotes = parse_remotes(&remote_info_out);

    let log_out = run_git_quiet(CMD_LOG).await.unwrap_or_default();
    let commits = parse_commits(&log_out);

    let graph_out = run_git_quiet(CMD_GRAPH_LOG).await.unwrap_or_default();
    let graph = parse_graph_log(&graph_out);

    let worktree_out = run_git_quiet(CMD_WORKTREE_LIST).await.unwrap_or_default();
    let mut worktrees = parse_worktree_list(&worktree_out, top);
    if let Ok(merged_out) = run_git_quiet(CMD_LOCAL_BRANCH_MERGED).await {
        apply_merged_branches(&mut worktrees, &merged_out);
    }

    let stash_out = run_git_quiet(CMD_STASH_LIST).await.unwrap_or_default();
    let stashes = parse_stashes(&stash_out);

    let git_dir = run_git_quiet(CMD_GIT_DIR)
        .await
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| DEFAULT_GIT_DIR.to_string());
    let git_dir_path = {
        let resolved = Path::new(&git_dir);
        if resolved.is_absolute() {
            resolved.to_path_buf()
        } else {
            top_path.join(resolved)
        }
    };
    let last_fetch = last_fetch_label(&git_dir_path).await;
    let merge_in_progress = state_marker_exists(&top_path, &git_dir, FILE_MERGE_HEAD).await;
    let cherry_pick_in_progress =
        state_marker_exists(&top_path, &git_dir, FILE_CHERRY_PICK_HEAD).await;
    let revert_in_progress = state_marker_exists(&top_path, &git_dir, FILE_REVERT_HEAD).await;
    let rebase_in_progress = state_marker_exists(&top_path, &git_dir, FILE_REBASE_MERGE).await
        || state_marker_exists(&top_path, &git_dir, FILE_REBASE_APPLY).await
        || state_marker_exists(&top_path, &git_dir, FILE_REBASE_HEAD).await;

    Ok(GitSnapshot {
        repo_name,
        branch,
        files,
        branches,
        remotes,
        commits,
        graph,
        worktrees,
        stashes,
        merge_in_progress,
        rebase_in_progress,
        cherry_pick_in_progress,
        revert_in_progress,
        ahead,
        behind,
        last_fetch,
    })
}

/// Age of `.git/FETCH_HEAD` rendered as `just now` / `5m ago` / `2h ago`.
pub(crate) async fn last_fetch_label(git_dir: &Path) -> Option<String> {
    let meta = tokio::fs::metadata(git_dir.join(FETCH_HEAD_FILE))
        .await
        .ok()?;
    let modified = meta.modified().ok()?;
    let secs = modified.elapsed().ok()?.as_secs();
    Some(format_elapsed(secs))
}

pub(crate) fn format_elapsed(secs: u64) -> String {
    if secs < FETCH_MINUTE_SECS {
        return FETCH_JUST_NOW.to_string();
    }
    let (value, unit) = if secs < FETCH_HOUR_SECS {
        (secs / FETCH_MINUTE_SECS, FETCH_UNIT_MINUTE)
    } else if secs < FETCH_DAY_SECS {
        (secs / FETCH_HOUR_SECS, FETCH_UNIT_HOUR)
    } else {
        (secs / FETCH_DAY_SECS, FETCH_UNIT_DAY)
    };
    format!("{value}{unit}{FETCH_AGO_SUFFIX}")
}
