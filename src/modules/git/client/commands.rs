use super::*;

pub(crate) fn file_diff_args(staged: bool, opts: &DiffOptions, path: &str) -> Vec<String> {
    let mut args: Vec<String> = vec![CMD_DIFF[0].to_string()];
    if staged {
        args.push(DIFF_STAGED_FLAG.to_string());
    }
    if opts.ignore_ws {
        args.push(DIFF_IGNORE_WS_FLAG.to_string());
    }
    args.push(DIFF_NO_EXT_FLAG.to_string());
    args.push(format!("{DIFF_UNIFIED_FLAG}{}", opts.context));
    args.push(DIFF_PATH_SEP.to_string());
    args.push(path.to_string());
    args
}

pub(crate) async fn load_file_diff(
    path: &str,
    staged: bool,
    untracked: bool,
    opts: &DiffOptions,
) -> Result<String, String> {
    if untracked {
        let full = repo_dir().join(path);
        let content = tokio::fs::read_to_string(&full)
            .await
            .map_err(|e| format!("{ERR_READ_FILE}{path}': {e}"))?;
        let mut out = format!("{PATCH_NEW_FILE_DEV_NULL}\n{PATCH_TO_PREFIX}{path}\n");
        for line in content.lines().take(UNTRACKED_DIFF_LINE_LIMIT) {
            out.push(LINE_DIFF_ADD);
            out.push_str(line);
            out.push('\n');
        }
        return Ok(out);
    }

    let diff = run_git_args_quiet(&file_diff_args(staged, opts, path)).await?;
    if diff.trim().is_empty() {
        let cached_diff = run_git_args_quiet(&file_diff_args(true, opts, path)).await?;
        if !cached_diff.trim().is_empty() {
            return Ok(cached_diff);
        }
        Ok(NO_DIFF_TEXT.to_string())
    } else {
        Ok(diff)
    }
}

/// Load the full unified diff used by hunk/line staging (without `git diff`
/// abbreviation quirks) for either the unstaged or staged side.
pub(crate) async fn load_hunk_diff(path: &str, staged: bool) -> Result<Vec<DiffFile>, String> {
    let mut args = if staged {
        CMD_DIFF_STAGED.to_vec()
    } else {
        CMD_DIFF_UNSTAGED.to_vec()
    };
    args.push(path);
    let text = run_git_quiet(&args).await?;
    Ok(parse_diff_files(&text))
}

pub(crate) async fn apply_hunk_patch(
    patch: &str,
    unstage: bool,
    path: &str,
    line_mode: bool,
) -> Result<String, String> {
    if patch.is_empty() {
        return Err(ERR_PATCH_EMPTY.to_string());
    }
    let args = if unstage {
        CMD_APPLY_REVERSE_CACHED
    } else {
        CMD_APPLY_CACHED
    };
    run_git_stdin(args, patch).await?;
    Ok(match (unstage, line_mode) {
        (true, true) => format!("{MSG_UNSTAGED_LINE}{path}"),
        (true, false) => format!("{MSG_UNSTAGED_HUNK}{path}"),
        (false, true) => format!("{MSG_STAGED_LINE}{path}"),
        (false, false) => format!("{MSG_STAGED_HUNK}{path}"),
    })
}

/// Load the three sides of a conflicted file for the IDEA-style merge view:
/// stage 2 (ours), the working tree file with conflict markers (result) and
/// stage 3 (theirs).
pub(crate) async fn load_conflict_sides(path: &str) -> Result<ConflictSides, String> {
    let ours_spec = format!("{CONFLICT_STAGE_OURS}{path}");
    let theirs_spec = format!("{CONFLICT_STAGE_THEIRS}{path}");
    let ours = run_git_quiet(&[CMD_SHOW_STAGE[0], &ours_spec]).await?;
    let theirs = run_git_quiet(&[CMD_SHOW_STAGE[0], &theirs_spec]).await?;
    let result = tokio::fs::read_to_string(repo_dir().join(path))
        .await
        .map_err(|e| format!("{ERR_READ_FILE}{path}': {e}"))?;
    Ok(ConflictSides {
        path: path.to_string(),
        ours: text_lines(&ours),
        result: text_lines(&result),
        theirs: text_lines(&theirs),
    })
}

pub(crate) fn text_lines(text: &str) -> Vec<String> {
    text.lines().map(|line| line.to_string()).collect()
}

pub(crate) async fn load_commit_show(hash: &str) -> Result<CommitDetail, String> {
    let mut args = CMD_SHOW_COMMIT.to_vec();
    args.push(hash);
    let output = run_git_quiet(&args).await?;
    Ok(parse_commit_show(&output))
}

pub(crate) async fn load_blame(path: &str) -> Result<Vec<BlameLine>, String> {
    let mut args = CMD_BLAME.to_vec();
    args.push(path);
    let out = run_git_quiet(&args).await?;
    Ok(parse_blame_porcelain(&out))
}

pub(crate) async fn toggle_stage(path: &str, currently_staged: bool) -> Result<String, String> {
    if currently_staged {
        let mut args = CMD_RESET_PATH.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_UNSTAGED}{path}"))
    } else {
        let mut args = CMD_ADD.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_STAGED}{path}"))
    }
}

/// Stage or unstage every change under a directory row (`Space` on a folder in
/// the Changed Files list). Uses `git add -A -- <dir>` so deletions and
/// untracked files inside the folder are included too.
pub(crate) async fn toggle_stage_dir(path: &str, currently_staged: bool) -> Result<String, String> {
    if currently_staged {
        let mut args = CMD_RESET_PATH.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_UNSTAGED}{path}"))
    } else {
        let mut args = CMD_ADD_ALL_PATH.to_vec();
        args.push(path);
        run_git(&args).await?;
        Ok(format!("{MSG_STAGED}{path}"))
    }
}

pub(crate) async fn stage_all() -> Result<String, String> {
    run_git(CMD_ADD_ALL).await?;
    Ok(MSG_STAGED_ALL.to_string())
}

pub(crate) async fn unstage_all() -> Result<String, String> {
    run_git(CMD_RESET_ALL).await?;
    Ok(MSG_UNSTAGED_ALL.to_string())
}

/// Add the selected file or directory pattern to the repository root's
/// `.gitignore` (lazygit's `i` action in the Files view). Returns an error
/// when the pattern is already listed so the caller can show a toast.
pub(crate) async fn add_to_gitignore(path: &str) -> Result<String, String> {
    let root = match run_git(CMD_TOPLEVEL).await {
        Ok(top) if !top.trim().is_empty() => PathBuf::from(top.trim()),
        _ => repo_dir(),
    };
    append_gitignore(&root, path).await
}

pub(crate) async fn append_gitignore(root: &Path, pattern: &str) -> Result<String, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err(ERR_NO_FILE_SELECTED.to_string());
    }
    let ignore_file = root.join(GITIGNORE_FILE);
    let existing = match tokio::fs::read_to_string(&ignore_file).await {
        Ok(content) => content,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("{ERR_GITIGNORE_READ}{err}")),
    };
    if existing.lines().any(|line| line.trim() == pattern) {
        return Err(format!("{MSG_GITIGNORE_EXISTS}{pattern}"));
    }
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(pattern);
    updated.push('\n');
    tokio::fs::write(&ignore_file, updated)
        .await
        .map_err(|err| format!("{ERR_GITIGNORE_WRITE}{err}"))?;
    Ok(format!("{MSG_GITIGNORE_ADDED}{pattern}"))
}

pub(crate) async fn discard_file(path: &str, untracked: bool) -> Result<String, String> {
    let mut args = if untracked {
        CMD_CLEAN_PATH.to_vec()
    } else {
        CMD_CHECKOUT_PATH.to_vec()
    };
    args.push(path);
    run_git(&args).await?;
    Ok(format!("{MSG_DISCARDED}{path}"))
}

pub(crate) async fn commit(message: &str) -> Result<String, String> {
    commit_with(message, false).await
}

/// Commit staged changes, optionally amending the current HEAD commit.
pub(crate) async fn commit_with(message: &str, amend: bool) -> Result<String, String> {
    commit_impl(message, amend, true).await
}

pub(crate) async fn commit_impl(
    message: &str,
    amend: bool,
    report: bool,
) -> Result<String, String> {
    let msg = message.trim();
    if msg.is_empty() {
        return Err(ERR_EMPTY_COMMIT.to_string());
    }
    let mut args = CMD_COMMIT.to_vec();
    if amend {
        args.push(CMD_COMMIT_AMEND);
    }
    args.push(msg);
    if report {
        run_git(&args).await?;
    } else {
        run_git_quiet(&args).await?;
    }
    Ok(if amend {
        format!("{MSG_AMENDED}{msg}")
    } else {
        format!("{MSG_COMMITTED}{msg}")
    })
}

/// Commit and immediately push the current branch (no CLI preview popups).
pub(crate) async fn commit_and_push(message: &str, amend: bool) -> Result<String, String> {
    let committed = commit_impl(message, amend, false).await?;
    push().await?;
    Ok(format!("{committed} · {MSG_PUSHED}"))
}

pub(crate) async fn checkout_branch(name: &str) -> Result<String, String> {
    run_git(&[CMD_CHECKOUT_BRANCH[0], name]).await?;
    Ok(format!("{MSG_SWITCHED_BRANCH}{name}"))
}

pub(crate) async fn create_branch(name: &str) -> Result<String, String> {
    let branch = name.trim();
    if branch.is_empty() {
        return Err(ERR_EMPTY_BRANCH.to_string());
    }
    run_git(&[
        CMD_CHECKOUT_NEW_BRANCH[0],
        CMD_CHECKOUT_NEW_BRANCH[1],
        branch,
    ])
    .await?;
    Ok(format!("{MSG_CREATED_BRANCH}{branch}"))
}

/// Diff fed to AI prompts: staged changes first, then working tree changes.
pub(crate) async fn ai_context_diff() -> Result<String, String> {
    let staged = run_git(CMD_DIFF_STAGED).await.unwrap_or_default();
    if !staged.trim().is_empty() {
        return Ok(staged);
    }
    let unstaged = run_git(CMD_DIFF_UNSTAGED).await.unwrap_or_default();
    if !unstaged.trim().is_empty() {
        return Ok(unstaged);
    }
    Err(ERR_NO_AI_CHANGES.to_string())
}

/// Recent commit subjects used as a style reference for generated messages.
pub(crate) async fn recent_commit_subjects(limit: usize) -> Vec<String> {
    let limit_arg = format!("{CMD_LOG_LIMIT_PREFIX}{limit}");
    let out = run_git(&[CMD_LOG_SUBJECTS, limit_arg.as_str(), CMD_LOG_FORMAT_SUBJECT])
        .await
        .unwrap_or_default();
    out.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// True when `name` is a valid branch ref according to git itself.
pub(crate) async fn is_valid_branch_name(name: &str) -> bool {
    run_git(&[CMD_CHECK_REF_FORMAT[0], CMD_CHECK_REF_FORMAT[1], name])
        .await
        .is_ok()
}

pub(crate) async fn pull() -> Result<String, String> {
    let out = run_git(CMD_PULL).await?;
    Ok(if out.trim().is_empty() {
        MSG_PULLED.to_string()
    } else {
        out.lines().next().unwrap_or(MSG_PULL_COMPLETE).to_string()
    })
}

pub(crate) async fn push() -> Result<String, String> {
    let _ = run_git(CMD_PUSH).await?;
    Ok(MSG_PUSHED.to_string())
}

pub(crate) async fn push_stash(message: &str, include_untracked: bool) -> Result<String, String> {
    let msg = message.trim();
    let mut args = CMD_STASH_PUSH.to_vec();
    if include_untracked {
        args.push(ARG_STASH_INCLUDE_UNTRACKED);
    }
    if !msg.is_empty() {
        args.push(ARG_STASH_MESSAGE);
        args.push(msg);
    }
    run_git(&args).await?;
    Ok(if msg.is_empty() {
        MSG_STASHED.to_string()
    } else {
        format!("{MSG_STASHED_WITH_MSG}{msg}")
    })
}

pub(crate) async fn apply_stash(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[CMD_STASH_APPLY[0], CMD_STASH_APPLY[1], &spec]).await?;
    Ok(format!("{MSG_APPLIED_STASH}{index}}}"))
}

pub(crate) async fn pop_stash(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[CMD_STASH_POP[0], CMD_STASH_POP[1], &spec]).await?;
    Ok(format!("{MSG_POPPED_STASH}{index}}}"))
}

pub(crate) async fn drop_stash(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[CMD_STASH_DROP[0], CMD_STASH_DROP[1], &spec]).await?;
    Ok(format!("{MSG_DROPPED_STASH}{index}}}"))
}

pub(crate) async fn stash_show(index: usize) -> Result<String, String> {
    let spec = format!("{MARKER_STASH_PREFIX}{index}}}");
    run_git(&[
        CMD_STASH_SHOW[0],
        CMD_STASH_SHOW[1],
        CMD_STASH_SHOW[2],
        &spec,
    ])
    .await
}

pub(crate) async fn checkout_ours(path: &str) -> Result<String, String> {
    run_git(&[
        CMD_CHECKOUT_OURS[0],
        CMD_CHECKOUT_OURS[1],
        CMD_CHECKOUT_OURS[2],
        path,
    ])
    .await?;
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(format!("{MSG_RESOLVED_OURS}{path}")).await
}

pub(crate) async fn checkout_theirs(path: &str) -> Result<String, String> {
    run_git(&[
        CMD_CHECKOUT_THEIRS[0],
        CMD_CHECKOUT_THEIRS[1],
        CMD_CHECKOUT_THEIRS[2],
        path,
    ])
    .await?;
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(format!("{MSG_RESOLVED_THEIRS}{path}")).await
}

pub(crate) async fn mark_resolved(path: &str) -> Result<String, String> {
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(format!("{MSG_MARKED_RESOLVED}{path}")).await
}

/// Commit the resolved merge (no editor) once every conflict is staged.
pub(crate) async fn continue_merge() -> Result<String, String> {
    if has_unmerged_files().await? {
        return Err(MSG_MERGE_CONFLICTS_REMAIN.to_string());
    }
    commit_merge().await?;
    Ok(MSG_MERGE_CONCLUDED.to_string())
}

pub(crate) async fn commit_merge() -> Result<(), String> {
    run_git_env(CMD_COMMIT_NO_EDIT, &[(ENV_GIT_EDITOR, EDITOR_NOOP)])
        .await
        .map(|_| ())
}

/// Whether the index still contains unmerged entries.
pub(crate) async fn has_unmerged_files() -> Result<bool, String> {
    let out = run_git_quiet(CMD_LS_FILES_UNMERGED).await?;
    Ok(!out.trim().is_empty())
}

/// Which paused git operation the repository currently has, if any.
pub(crate) fn pending_operation_kind(
    merge: bool,
    cherry_pick: bool,
    revert: bool,
    rebase: bool,
) -> Option<&'static str> {
    if merge {
        Some(FILE_MERGE_HEAD)
    } else if cherry_pick {
        Some(FILE_CHERRY_PICK_HEAD)
    } else if revert {
        Some(FILE_REVERT_HEAD)
    } else if rebase {
        Some(FILE_REBASE_MERGE)
    } else {
        None
    }
}

pub(crate) async fn pending_operation_marker() -> Option<&'static str> {
    let git_dir = run_git_quiet(CMD_GIT_DIR).await.ok()?;
    let git_dir = git_dir.trim();
    let top = repo_dir();
    let merge = state_marker_exists(&top, git_dir, FILE_MERGE_HEAD).await;
    let cherry_pick = state_marker_exists(&top, git_dir, FILE_CHERRY_PICK_HEAD).await;
    let revert = state_marker_exists(&top, git_dir, FILE_REVERT_HEAD).await;
    let rebase = state_marker_exists(&top, git_dir, FILE_REBASE_MERGE).await
        || state_marker_exists(&top, git_dir, FILE_REBASE_APPLY).await
        || state_marker_exists(&top, git_dir, FILE_REBASE_HEAD).await;
    pending_operation_kind(merge, cherry_pick, revert, rebase)
}

/// Conclude whatever operation is paused (merge / cherry-pick / revert /
/// rebase) after the last conflicted file has been staged. Returns `None`
/// when no operation is pending or other conflicts remain.
pub(crate) async fn conclude_operation_if_ready() -> Result<Option<String>, String> {
    if has_unmerged_files().await? {
        return Ok(None);
    }
    let Some(marker) = pending_operation_marker().await else {
        return Ok(None);
    };
    let message = match marker {
        FILE_MERGE_HEAD => {
            commit_merge().await?;
            MSG_MERGE_CONCLUDED
        }
        FILE_CHERRY_PICK_HEAD => {
            run_git_env(CMD_CHERRY_PICK_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
            MSG_CHERRY_PICK_CONTINUED
        }
        FILE_REVERT_HEAD => {
            run_git_env(CMD_REVERT_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
            MSG_REVERT_CONTINUED
        }
        _ => {
            run_git_env(CMD_REBASE_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
            MSG_REBASE_CONTINUED
        }
    };
    Ok(Some(message.to_string()))
}

pub(crate) async fn finish_resolution(message: String) -> Result<String, String> {
    match conclude_operation_if_ready().await? {
        Some(concluded) => Ok(format!("{message}{MSG_PART_SEPARATOR}{concluded}")),
        None => Ok(message),
    }
}

pub(crate) async fn abort_merge() -> Result<String, String> {
    run_git(CMD_MERGE_ABORT).await?;
    Ok(MSG_MERGE_ABORTED.to_string())
}

pub(crate) async fn abort_rebase() -> Result<String, String> {
    run_git(CMD_REBASE_ABORT).await?;
    Ok(MSG_REBASE_ABORTED.to_string())
}

pub(crate) async fn continue_rebase() -> Result<String, String> {
    run_git_env(CMD_REBASE_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
    Ok(MSG_REBASE_CONTINUED.to_string())
}

pub(crate) async fn cherry_pick(hash: &str) -> Result<String, String> {
    run_git_env(
        &[CMD_CHERRY_PICK[0], hash],
        &[(ENV_GIT_EDITOR, EDITOR_NOOP)],
    )
    .await?;
    Ok(format!("{MSG_CHERRY_PICKED}{hash}"))
}

pub(crate) async fn abort_cherry_pick() -> Result<String, String> {
    run_git(CMD_CHERRY_PICK_ABORT).await?;
    Ok(MSG_CHERRY_PICK_ABORTED.to_string())
}

pub(crate) async fn continue_cherry_pick() -> Result<String, String> {
    run_git_env(CMD_CHERRY_PICK_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
    Ok(MSG_CHERRY_PICK_CONTINUED.to_string())
}

pub(crate) async fn revert(hash: &str) -> Result<String, String> {
    run_git_env(
        &[CMD_REVERT[0], CMD_REVERT[1], hash],
        &[(ENV_GIT_EDITOR, EDITOR_NOOP)],
    )
    .await?;
    Ok(format!("{MSG_REVERTED}{hash}"))
}

pub(crate) async fn abort_revert() -> Result<String, String> {
    run_git(CMD_REVERT_ABORT).await?;
    Ok(MSG_REVERT_ABORTED.to_string())
}

pub(crate) async fn continue_revert() -> Result<String, String> {
    run_git_env(CMD_REVERT_CONTINUE, &[(ENV_GIT_EDITOR, EDITOR_NOOP)]).await?;
    Ok(MSG_REVERT_CONTINUED.to_string())
}

/// Ensure the selected commit is on the current branch, then build the rebase
/// todo list (`<parent>..HEAD`, or `--root..HEAD` equivalent).
pub(crate) async fn load_rebase_todo(
    hash: &str,
) -> Result<(Option<String>, Vec<RebaseTodoItem>), String> {
    let mut ancestor_args = CMD_IS_ANCESTOR.to_vec();
    ancestor_args.push(hash);
    ancestor_args.push(HEAD_SPEC);
    cli_trace::report(GIT_BIN, &ancestor_args);
    let ancestor = Command::new(GIT_BIN)
        .current_dir(repo_dir())
        .args(&ancestor_args)
        .envs(GIT_NON_INTERACTIVE_ENV)
        .status()
        .await
        .map_err(|e| format!("{ERR_GIT_LAUNCH}{e}"))?;
    if !ancestor.success() {
        return Err(ERR_COMMIT_NOT_ANCESTOR.to_string());
    }
    let parent = run_git(&[
        CMD_REV_PARSE_SPEC[0],
        &format!("{hash}{COMMIT_SPEC_PARENT_SUFFIX}"),
    ])
    .await
    .ok()
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty());
    let range = match parent.as_deref() {
        Some(p) => format!("{p}{RANGE_SEPARATOR}{HEAD_SPEC}"),
        None => HEAD_SPEC.to_string(),
    };
    let mut args = CMD_TODO_LOG.to_vec();
    args.push(&range);
    let out = run_git(&args).await?;
    Ok((parent, parse_todo_log(&out)))
}

/// Execute `git rebase -i` using our own todo script via the hidden editor CLI.
pub(crate) async fn run_interactive_rebase(
    base: Option<&str>,
    items: &[RebaseTodoItem],
) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("{}{}", REBASE_TMP_DIR_PREFIX, std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{ERR_REBASE_EDITOR}: {e}"))?;
    let todo_path = dir.join(REBASE_TODO_FILE);
    let map_path = dir.join(REBASE_EDITOR_QUEUE_FILE);
    std::fs::write(&todo_path, render_todo_script(items))
        .map_err(|e| format!("{ERR_TODO_WRITE}: {e}"))?;
    std::fs::write(&map_path, encode_editor_queue(items))
        .map_err(|e| format!("{ERR_TODO_WRITE}: {e}"))?;

    let seq_editor = sequence_editor_command(&todo_path)?;
    let msg_editor = message_editor_command(&map_path)?;
    let mut args = CMD_REBASE_INTERACTIVE.to_vec();
    match base {
        Some(b) => args.push(b),
        None => args.push(CMD_REBASE_ROOT),
    }
    let result = run_git_env(
        &args,
        &[
            (ENV_GIT_SEQUENCE_EDITOR, seq_editor.as_str()),
            (ENV_GIT_EDITOR, msg_editor.as_str()),
        ],
    )
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    result?;
    Ok(MSG_REBASE_DONE.to_string())
}

pub(crate) async fn add_worktree(path: &str, branch: Option<&str>) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err(ERR_EMPTY_PATH.to_string());
    }
    let mut args = CMD_WORKTREE_ADD.to_vec();
    args.push(path);
    if let Some(b) = branch.filter(|s| !s.trim().is_empty()) {
        args.push(b);
    }
    run_git(&args).await?;
    Ok(format!("{MSG_WORKTREE_ADDED}{path}"))
}

/// Arguments for `git worktree remove`. Two `--force` flags let the removal
/// succeed for worktrees with uncommitted / untracked files as well as locked
/// worktrees (git requires `-f -f` to override a lock).
pub(crate) fn worktree_remove_args(path: &str) -> Vec<&str> {
    let mut args = CMD_WORKTREE_REMOVE.to_vec();
    args.push(ARG_FORCE);
    args.push(ARG_FORCE);
    args.push(path);
    args
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

pub(crate) async fn remove_worktree(path: &str) -> Result<String, String> {
    if path.trim().is_empty() {
        return Err(ERR_EMPTY_PATH.to_string());
    }
    if same_path(Path::new(path), &repo_dir()) {
        return Err(MSG_WORKTREE_REMOVE_CURRENT_REASON.to_string());
    }
    let args = worktree_remove_args(path);
    run_git(&args).await?;
    Ok(format!("{MSG_WORKTREE_REMOVED}{path}"))
}

// ── Scoped Log queries ─────────────────────────────────────────────────────

/// Revision arguments selecting local or remote refs for the `All` scope.
/// Local excludes remote-tracking refs from the walk while keeping HEAD and
/// local branches / tags (also valid on an unborn repository).
pub(crate) fn log_ref_args(scope: &LogScope, side: LogRefSide) -> Vec<String> {
    match scope {
        LogScope::All if side.is_remote() => vec![ARG_REMOTES.to_string()],
        LogScope::All => vec![ARG_EXCLUDE_REMOTES.to_string(), ARG_ALL.to_string()],
        _ => Vec::new(),
    }
}

pub(crate) async fn load_log(
    limit: usize,
    scope: &LogScope,
    side: LogRefSide,
    grep: &str,
) -> Result<LogData, String> {
    let mut args: Vec<String> = vec![GIT_LOG_CMD.to_string()];
    match scope {
        LogScope::Reflog => args.push(ARG_REFLOG_WALK.to_string()),
        LogScope::FileHistory(_) => {}
        _ if scope.uses_graph() => {
            args.push(ARG_GRAPH.to_string());
            args.push(ARG_DECORATE.to_string());
        }
        _ => {}
    }
    args.push(CMD_LOG_LIMIT_FLAG.to_string());
    args.push(limit.to_string());
    args.extend(log_ref_args(scope, side));
    match scope {
        LogScope::All | LogScope::CurrentBranch => {}
        LogScope::CurrentUser => {
            let user = run_git_quiet(CMD_CONFIG_USER_NAME)
                .await
                .unwrap_or_default()
                .trim()
                .to_string();
            let author = if user.is_empty() {
                LOG_SCOPE_USER_FALLBACK.to_string()
            } else {
                user
            };
            args.push(format!("{ARG_AUTHOR_PREFIX}{author}"));
        }
        LogScope::Reflog | LogScope::FileHistory(_) => {}
    }
    let grep = grep.trim();
    if !grep.is_empty() {
        args.push(format!("{ARG_GREP_PREFIX}{grep}"));
    }
    match scope {
        LogScope::Reflog => args.push(CMD_REFLOG_PRETTY_FORMAT.to_string()),
        LogScope::FileHistory(path) => {
            args.push(CMD_LOG_FOLLOW.to_string());
            args.push(CMD_LOG_PRETTY_FORMAT.to_string());
            args.push(CMD_LOG_PATH_SEP.to_string());
            args.push(path.clone());
        }
        _ if scope.uses_graph() => args.push(CMD_GRAPH_PRETTY_FORMAT.to_string()),
        _ => args.push(CMD_LOG_PRETTY_FORMAT.to_string()),
    }
    let out = run_git_args_quiet(&args).await?;
    let graph = if scope.uses_graph() {
        parse_graph_log(&out)
    } else {
        Vec::new()
    };
    let commits = match scope {
        LogScope::Reflog => parse_reflog(&out),
        _ if scope.uses_graph() => graph_to_commits(&graph),
        _ => parse_commits(&out),
    };
    Ok(LogData { commits, graph })
}

// ── Branches, tags and sync ────────────────────────────────────────────────

pub(crate) async fn fetch() -> Result<String, String> {
    run_git(CMD_FETCH).await?;
    Ok(MSG_FETCHED.to_string())
}

pub(crate) async fn merge_ref(name: &str) -> Result<String, String> {
    let mut prefix = String::new();
    if pending_operation_marker().await == Some(FILE_MERGE_HEAD) {
        let concluded = continue_merge().await?;
        prefix = format!("{concluded}{MSG_PART_SEPARATOR}");
    }
    run_git_env(
        &[CMD_MERGE[0], ARG_NO_EDIT, name],
        &[(ENV_GIT_EDITOR, EDITOR_NOOP)],
    )
    .await?;
    Ok(format!("{prefix}{MSG_MERGED}{name}"))
}

pub(crate) async fn rebase_onto(name: &str) -> Result<String, String> {
    run_git(&[CMD_REBASE_ONTO[0], name]).await?;
    Ok(format!("{MSG_REBASED_ONTO}{name}"))
}

/// User-facing explanation for a local branch that is checked out elsewhere.
pub(crate) fn branch_used_by_worktree_reason(path: &str) -> String {
    MSG_BRANCH_USED_BY_WORKTREE.replace(PH_PATH, path)
}

/// Translate raw `git branch -d` stderr into an actionable explanation.
/// Unknown failures fall back to the trimmed git message.
pub(crate) fn explain_branch_delete_error(err: &str) -> String {
    if let Some((_, tail)) = err.split_once(GIT_ERROR_USED_BY_WORKTREE) {
        let path = tail.trim().trim_matches(GIT_ERROR_QUOTE);
        return branch_used_by_worktree_reason(path);
    }
    if err.contains(GIT_ERROR_NOT_FULLY_MERGED) {
        return MSG_BRANCH_NOT_FULLY_MERGED.to_string();
    }
    err.trim().to_string()
}

pub(crate) async fn delete_branch_with_flag(flag: &str, name: &str) -> Result<String, String> {
    run_git(&[CMD_BRANCH_DELETE[0], flag, name])
        .await
        .map_err(|err| explain_branch_delete_error(&err))?;
    Ok(format!("{MSG_DELETED_BRANCH}{name}"))
}

pub(crate) async fn delete_branch(name: &str) -> Result<String, String> {
    delete_branch_with_flag(CMD_BRANCH_DELETE[1], name).await
}

/// Force-delete a branch (`git branch -D`), discarding unmerged commits.
/// Used after removing the worktree that held the branch.
pub(crate) async fn delete_branch_force(name: &str) -> Result<String, String> {
    delete_branch_with_flag(CMD_BRANCH_FORCE_DELETE[1], name).await
}

pub(crate) async fn delete_remote_branch(full: &str) -> Result<String, String> {
    let Some((remote, branch)) = full.split_once('/') else {
        return Err(ERR_REMOTE_BRANCH_FORMAT.to_string());
    };
    run_git(&[CMD_PUSH[0], remote, CMD_PUSH_DELETE_FLAG, branch]).await?;
    Ok(format!("{MSG_DELETED_REMOTE_BRANCH}{full}"))
}

pub(crate) async fn rename_branch(old: &str, new: &str) -> Result<String, String> {
    let new = new.trim();
    if new.is_empty() {
        return Err(ERR_EMPTY_BRANCH.to_string());
    }
    run_git(&[CMD_BRANCH_RENAME[0], CMD_BRANCH_RENAME[1], old, new]).await?;
    Ok(format!(
        "{MSG_RENAMED_BRANCH}{old}{BRANCH_RENAME_ARROW}{new}"
    ))
}

pub(crate) async fn create_tag(name: &str, rev: Option<&str>) -> Result<String, String> {
    let tag = name.trim();
    if tag.is_empty() {
        return Err(ERR_EMPTY_TAG.to_string());
    }
    let full = format!("{REF_TAGS_PREFIX}{tag}");
    run_git(&[CMD_CHECK_REF_FORMAT_TAG[0], &full])
        .await
        .map_err(|_| ERR_INVALID_TAG.to_string())?;
    let mut args = CMD_TAG.to_vec();
    args.push(tag);
    if let Some(rev) = rev {
        args.push(rev);
    }
    run_git(&args).await?;
    Ok(format!("{MSG_CREATED_TAG}{tag}"))
}

pub(crate) async fn delete_tag(name: &str) -> Result<String, String> {
    run_git(&[CMD_TAG_DELETE[0], CMD_TAG_DELETE[1], name]).await?;
    Ok(format!("{MSG_DELETED_TAG}{name}"))
}

/// Checkout a remote branch, creating a local tracking branch of the same name.
pub(crate) async fn checkout_remote_tracking(full: &str) -> Result<String, String> {
    let Some((_, local)) = full.split_once('/') else {
        return Err(ERR_REMOTE_BRANCH_FORMAT.to_string());
    };
    run_git(&[CMD_CHECKOUT_BRANCH[0], ARG_TRACK, full]).await?;
    Ok(format!("{MSG_CREATED_TRACKING_BRANCH}{local}"))
}

pub(crate) async fn checkout_tag(name: &str) -> Result<String, String> {
    let spec = format!("{TAG_CHECKOUT_PREFIX}{name}");
    run_git(&[CMD_CHECKOUT_BRANCH[0], &spec]).await?;
    Ok(format!("{MSG_CHECKED_OUT_TAG}{name}{MSG_DETACHED_HEAD}"))
}

pub(crate) async fn checkout_revision(rev: &str) -> Result<String, String> {
    run_git(&[CMD_CHECKOUT_BRANCH[0], rev]).await?;
    Ok(format!(
        "{MSG_CHECKED_OUT_REVISION}{rev}{MSG_DETACHED_HEAD}"
    ))
}

/// Create a branch starting at `base` and check it out.
pub(crate) async fn create_branch_at(name: &str, base: &str) -> Result<String, String> {
    let branch = name.trim();
    if branch.is_empty() {
        return Err(ERR_EMPTY_BRANCH.to_string());
    }
    run_git(&[
        CMD_CHECKOUT_NEW_BRANCH[0],
        CMD_CHECKOUT_NEW_BRANCH[1],
        branch,
        base,
    ])
    .await?;
    Ok(format!("{MSG_CREATED_BRANCH}{branch}"))
}

// ── Reset / undo / push variants ───────────────────────────────────────────

pub(crate) async fn reset_to(rev: &str, mode: ResetMode) -> Result<String, String> {
    let mut args = mode.args().to_vec();
    args.push(rev);
    run_git(&args).await?;
    Ok(format!(
        "{MSG_RESET_DONE}{rev}{RESET_MODE_OPEN}{}{RESET_MODE_CLOSE}",
        mode.label()
    ))
}

pub(crate) async fn undo_last_commit() -> Result<String, String> {
    let verify_ok = run_git(&[
        CMD_REV_VERIFY_REF[0],
        CMD_REV_VERIFY_REF[1],
        CMD_REV_VERIFY_REF[2],
        RESET_HEAD_PARENT,
    ])
    .await
    .is_ok();
    if !verify_ok {
        return Err(ERR_NO_PARENT_COMMIT.to_string());
    }
    let mut args = CMD_RESET_SOFT.to_vec();
    args.push(RESET_HEAD_PARENT);
    run_git(&args).await?;
    Ok(MSG_UNDID_COMMIT.to_string())
}

pub(crate) async fn push_force_lease() -> Result<String, String> {
    run_git(CMD_PUSH_FORCE_LEASE).await?;
    Ok(MSG_FORCE_PUSH_DONE.to_string())
}

pub(crate) async fn push_set_upstream(branch: &str) -> Result<String, String> {
    run_git(&[
        CMD_PUSH_SET_UPSTREAM[0],
        CMD_PUSH_SET_UPSTREAM[1],
        REMOTE_DEFAULT,
        branch,
    ])
    .await?;
    Ok(format!(
        "{MSG_PUSHED_SET_UPSTREAM}{REMOTE_DEFAULT}/{branch}"
    ))
}

// ── Commit helpers: template, history, amend ───────────────────────────────

pub(crate) async fn load_commit_template() -> Option<String> {
    let configured = run_git_quiet(CMD_CONFIG_GET_TEMPLATE)
        .await
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let path = match configured {
        Some(path) => {
            let candidate = PathBuf::from(&path);
            if candidate.is_absolute() {
                candidate
            } else {
                repo_dir().join(candidate)
            }
        }
        None => repo_dir().join(GITMESSAGE_FILE),
    };
    tokio::fs::read_to_string(path)
        .await
        .ok()
        .map(|text| text.trim_end().to_string())
        .filter(|text| !text.is_empty())
}

/// Full messages of the most recent commits, newest first (for `↑` recall).
pub(crate) async fn load_commit_history(limit: usize) -> Vec<String> {
    let limit_arg = format!("{CMD_LOG_LIMIT_FLAG}{limit}");
    let out = run_git_quiet(&[CMD_LOG_MESSAGES, limit_arg.as_str(), LOG_MESSAGES_FORMAT])
        .await
        .unwrap_or_default();
    out.split(COMMIT_MESSAGE_SEP)
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect()
}

// ── Diff-range viewers ─────────────────────────────────────────────────────

pub(crate) fn non_empty_diff(out: String) -> String {
    if out.trim().is_empty() {
        MSG_NO_DIFF_TO_SHOW.to_string()
    } else {
        out
    }
}

pub(crate) async fn diff_with_working_tree(hash: &str) -> Result<String, String> {
    let out = run_git(&[CMD_DIFF[0], hash]).await?;
    Ok(non_empty_diff(out))
}

pub(crate) async fn compare_with_current(hash: &str) -> Result<String, String> {
    let out = run_git(&[CMD_DIFF[0], hash, HEAD_SPEC]).await?;
    Ok(non_empty_diff(out))
}

pub(crate) async fn show_commit_diff(hash: &str) -> Result<String, String> {
    let mut args = CMD_SHOW_STAT_PATCH.to_vec();
    args.push(hash);
    let out = run_git(&args).await?;
    Ok(non_empty_diff(out))
}

/// Revert a hunk (or the selected line window) in the working tree.
pub(crate) async fn revert_hunk_patch(
    patch: &str,
    path: &str,
    line_mode: bool,
) -> Result<String, String> {
    if patch.is_empty() {
        return Err(ERR_PATCH_EMPTY.to_string());
    }
    run_git_stdin(CMD_APPLY_REVERSE_WORKTREE, patch).await?;
    Ok(if line_mode {
        format!("{MSG_REVERTED_LINE}{path}")
    } else {
        format!("{MSG_REVERTED_HUNK}{path}")
    })
}

// ── Stash files & partial apply ────────────────────────────────────────────

pub(crate) fn stash_spec(index: usize) -> String {
    format!("{MARKER_STASH_PREFIX}{index}}}")
}

pub(crate) async fn load_stash_files(index: usize) -> Result<Vec<CommitFileItem>, String> {
    let spec = stash_spec(index);
    let mut args = CMD_STASH_SHOW_STAT_PATCH.to_vec();
    args.push(&spec);
    let out = run_git_quiet(&args).await?;
    Ok(parse_commit_show(&out).files)
}

pub(crate) async fn stash_file_patch(index: usize, path: &str) -> Result<String, String> {
    let spec = stash_spec(index);
    let mut args = CMD_STASH_SHOW.to_vec();
    args.push(&spec);
    args.push(DIFF_PATH_SEP);
    args.push(path);
    run_git(&args).await
}

pub(crate) async fn apply_stash_file(index: usize, path: &str) -> Result<String, String> {
    let patch = stash_file_patch(index, path).await?;
    if patch.trim().is_empty() {
        return Err(ERR_PATCH_EMPTY.to_string());
    }
    run_git_stdin(CMD_APPLY_WORKTREE, &patch).await?;
    Ok(format!("{MSG_APPLIED_STASH_FILE}{path}"))
}

// ── Conflict result persistence ────────────────────────────────────────────

/// Write the resolved Result text back to the working tree and stage it.
/// When this was the last conflicted file, the pending merge / cherry-pick /
/// revert / rebase is concluded as well.
pub(crate) async fn write_conflict_result(path: &str, lines: &[String]) -> Result<String, String> {
    let mut content = lines.join("\n");
    content.push('\n');
    tokio::fs::write(repo_dir().join(path), content)
        .await
        .map_err(|e| format!("{ERR_CONFLICT_WRITE}{e}"))?;
    run_git(&[CMD_ADD[0], CMD_ADD[1], path]).await?;
    finish_resolution(MSG_CONFLICT_RESOLVED_HUNK.to_string()).await
}

/// Resolve every conflict block in `path` by keeping both sides and stage it.
pub(crate) async fn accept_conflict_both(path: &str) -> Result<String, String> {
    let content = tokio::fs::read_to_string(repo_dir().join(path))
        .await
        .map_err(|e| format!("{ERR_READ_FILE}{path}': {e}"))?;
    let lines = text_lines(&content);
    let resolved = resolve_all_conflict_hunks(&lines, ConflictChoice::Both);
    write_conflict_result(path, &resolved).await
}

/// Whether a failed git operation stopped because it produced merge conflicts.
pub(crate) fn is_conflict_error(err: &str) -> bool {
    GIT_CONFLICT_ERROR_MARKERS
        .iter()
        .any(|marker| err.contains(marker))
}

// ── Multi-repo status, fetch-all & pull-all ─────────────────────────────────

pub(crate) fn repo_display_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(path)
        .to_string()
}

pub(crate) fn parse_ahead_behind(output: &str) -> (usize, usize) {
    let mut parts = output.split_whitespace();
    let ahead = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let behind = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (ahead, behind)
}

pub(crate) async fn load_repo_status(path: &str) -> RepoStatus {
    let dir = Path::new(path);
    let name = repo_display_name(path);
    let status = run_git_in_quiet(dir, CMD_STATUS).await;
    match status {
        Err(err) => RepoStatus {
            path: path.to_string(),
            name,
            branch: String::new(),
            ahead: 0,
            behind: 0,
            dirty: false,
            error: Some(err),
        },
        Ok(status_out) => {
            let branch = run_git_in_quiet(dir, CMD_HEAD_BRANCH)
                .await
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let dirty = !status_out.trim().is_empty();
            let range = format!("{HEAD_SPEC}{RANGE_THREE_DOTS}{UPSTREAM_SPEC}");
            let mut args = CMD_REV_LIST_AHEAD.to_vec();
            args.push(&range);
            let (ahead, behind) = run_git_in_quiet(dir, &args)
                .await
                .map(|out| parse_ahead_behind(&out))
                .unwrap_or((0, 0));
            RepoStatus {
                path: path.to_string(),
                name,
                branch,
                ahead,
                behind,
                dirty,
                error: None,
            }
        }
    }
}

pub(crate) async fn load_repo_statuses(repos: &[String]) -> Vec<RepoStatus> {
    let mut out = Vec::with_capacity(repos.len());
    for path in repos {
        out.push(load_repo_status(path).await);
    }
    out
}

pub(crate) fn repo_batch_result(ok: Vec<String>, failed: Vec<String>, prefix: &str) -> String {
    if ok.is_empty() && failed.is_empty() {
        return format!("{prefix}{}", MSG_REPO_STATUS_ERROR);
    }
    let mut message = format!("{prefix}{}", ok.join(REPO_LIST_SEP));
    if !failed.is_empty() {
        message.push_str(&format!(
            "{MSG_FETCHED_REPOS_FAILURES}{}{REPO_RESULT_CLOSE}",
            failed.join(REPO_LIST_SEP)
        ));
    }
    message
}

pub(crate) async fn fetch_repos(repos: &[String]) -> Result<String, String> {
    let mut ok = Vec::new();
    let mut failed = Vec::new();
    for path in repos {
        let name = repo_display_name(path);
        match run_git_in(Path::new(path), CMD_FETCH).await {
            Ok(_) => ok.push(name),
            Err(_) => failed.push(name),
        }
    }
    Ok(repo_batch_result(ok, failed, MSG_FETCHED_REPOS_PREFIX))
}

pub(crate) async fn pull_repos(repos: &[String]) -> Result<String, String> {
    let mut ok = Vec::new();
    let mut failed = Vec::new();
    for path in repos {
        let name = repo_display_name(path);
        match run_git_in_with(Path::new(path), CMD_PULL, false).await {
            Ok(_) => ok.push(name),
            Err(_) => failed.push(name),
        }
    }
    Ok(repo_batch_result(ok, failed, MSG_PULLED_REPOS_PREFIX))
}

// ── AI context builders ────────────────────────────────────────────────────

pub(crate) async fn ai_explain_context(hash: Option<&str>) -> Result<String, String> {
    match hash {
        Some(hash) => show_commit_diff(hash).await,
        None => ai_context_diff().await,
    }
}

pub(crate) async fn ai_pr_context() -> Result<String, String> {
    let mut base: Option<&str> = None;
    for candidate in AI_BRANCH_BASES {
        let verify = run_git(&[
            CMD_REV_VERIFY_REF[0],
            CMD_REV_VERIFY_REF[1],
            CMD_REV_VERIFY_REF[2],
            candidate,
        ])
        .await;
        if verify.is_ok() {
            base = Some(candidate);
            break;
        }
    }
    let Some(base) = base else {
        return Err(ERR_NO_AI_CHANGES.to_string());
    };
    let range = format!("{base}{RANGE_THREE_DOTS}{HEAD_SPEC}");
    let log = run_git(&[CMD_LOG_ONELINE[0], CMD_LOG_ONELINE[1], &range])
        .await
        .unwrap_or_default();
    let stat = run_git(&[CMD_DIFF_STAT[0], CMD_DIFF_STAT[1], &range])
        .await
        .unwrap_or_default();
    if log.trim().is_empty() && stat.trim().is_empty() {
        return Err(ERR_NO_AI_CHANGES.to_string());
    }
    Ok(format!("{log}\n{stat}"))
}
