use super::*;

// ── Argument builders ──────────────────────────────────────────────────────

pub(super) fn cmd_args(cmd: &[&str]) -> Vec<String> {
    cmd.iter().map(|s| (*s).to_string()).collect()
}

pub(super) fn query_args(cmd: &[&str], fields: &str, extras: &[(&str, &str)]) -> Vec<String> {
    let mut args = cmd_args(cmd);
    args.push(FLAG_LIMIT.to_string());
    args.push(GH_LIST_LIMIT.to_string());
    for (flag, value) in extras {
        args.push((*flag).to_string());
        args.push((*value).to_string());
    }
    args.push(FLAG_JSON.to_string());
    args.push(fields.to_string());
    args
}

pub(super) fn view_args(cmd: &[&str], id: &str, fields: &str) -> Vec<String> {
    let mut args = cmd_args(cmd);
    args.push(id.to_string());
    args.push(FLAG_JSON.to_string());
    args.push(fields.to_string());
    args
}

pub(super) fn id_args(cmd: &[&str], id: u64) -> Vec<String> {
    let mut args = cmd_args(cmd);
    args.push(id.to_string());
    args
}

pub(super) fn repo_view_args() -> Vec<String> {
    let mut args = cmd_args(CMD_REPO_VIEW);
    args.push(FLAG_JSON.to_string());
    args.push(REPO_VIEW_FIELDS.to_string());
    args
}

pub(super) fn pr_list_args(filter: PullFilter) -> Vec<String> {
    let extras: Vec<(&str, &str)> = match filter {
        PullFilter::Open => vec![(FLAG_STATE, GH_STATE_OPEN)],
        PullFilter::ReviewRequested => vec![
            (FLAG_STATE, GH_STATE_OPEN),
            (FLAG_SEARCH, GH_SEARCH_REVIEW_REQUESTED_ME),
        ],
        PullFilter::All => vec![(FLAG_STATE, GH_STATE_ALL)],
    };
    query_args(CMD_PR_LIST, PR_LIST_FIELDS, &extras)
}

pub(super) fn issue_list_args(filter: IssueFilter) -> Vec<String> {
    let extras: Vec<(&str, &str)> = match filter {
        IssueFilter::Assigned => vec![(FLAG_STATE, GH_STATE_OPEN), (FLAG_ASSIGNEE, GH_ASSIGNEE_ME)],
        IssueFilter::Created => vec![(FLAG_STATE, GH_STATE_OPEN), (FLAG_AUTHOR, GH_ASSIGNEE_ME)],
        IssueFilter::All => vec![(FLAG_STATE, GH_STATE_OPEN)],
    };
    query_args(CMD_ISSUE_LIST, ISSUE_LIST_FIELDS, &extras)
}

pub(super) fn pr_detail_args(number: u64) -> Vec<String> {
    view_args(CMD_PR_VIEW, &number.to_string(), PR_DETAIL_FIELDS)
}

pub(super) fn issue_detail_args(number: u64) -> Vec<String> {
    view_args(CMD_ISSUE_VIEW, &number.to_string(), ISSUE_DETAIL_FIELDS)
}

pub(super) fn run_detail_args(id: u64) -> Vec<String> {
    view_args(CMD_RUN_VIEW, &id.to_string(), RUN_DETAIL_FIELDS)
}

pub(super) fn run_log_args(id: u64, flag: &str) -> Vec<String> {
    let mut args = id_args(CMD_RUN_VIEW, id);
    args.push(flag.to_string());
    args
}

pub(super) fn web_args(cmd: &[&str], id: u64) -> Vec<String> {
    let mut args = id_args(cmd, id);
    args.push(FLAG_WEB.to_string());
    args
}

pub(super) fn merge_pr_args(number: u64, method: MergeMethod) -> Vec<String> {
    let mut args = id_args(CMD_PR_MERGE, number);
    args.push(method.flag().to_string());
    args
}

pub(super) fn comment_issue_args(number: u64, body: &str) -> Vec<String> {
    let mut args = id_args(CMD_ISSUE_COMMENT, number);
    args.push(FLAG_BODY.to_string());
    args.push(body.to_string());
    args
}

pub(super) fn create_issue_args(title: &str, body: &str) -> Vec<String> {
    let mut args = cmd_args(CMD_ISSUE_CREATE);
    args.push(FLAG_TITLE.to_string());
    args.push(title.to_string());
    args.push(FLAG_BODY.to_string());
    args.push(body.to_string());
    args
}

pub(super) fn contributions_args(year: i32) -> Vec<String> {
    let year_text = year.to_string();
    let from = CONTRIB_FROM_FORMAT.replace(PH_YEAR, &year_text);
    let to = CONTRIB_TO_FORMAT.replace(PH_YEAR, &year_text);
    let query = CONTRIBUTIONS_QUERY
        .replace(PH_FROM, &from)
        .replace(PH_TO, &to);
    let mut args = cmd_args(CMD_API_GRAPHQL);
    args.push(FLAG_RAW_FIELD.to_string());
    args.push(format!("{GRAPHQL_QUERY_PREFIX}{query}"));
    args
}

pub(super) fn split_repo_name(name_with_owner: &str) -> Option<(&str, &str)> {
    let (owner, name) = name_with_owner.split_once(REPO_NAME_SEPARATOR)?;
    (!owner.is_empty() && !name.is_empty()).then_some((owner, name))
}

pub(super) fn repo_overview_query(owner: &str, name: &str) -> String {
    REPO_OVERVIEW_QUERY
        .replace(PH_OWNER, owner)
        .replace(PH_NAME, name)
}

pub(super) fn repo_overview_args(owner: &str, name: &str) -> Vec<String> {
    let query = repo_overview_query(owner, name);
    let mut args = cmd_args(CMD_API_GRAPHQL);
    args.push(FLAG_RAW_FIELD.to_string());
    args.push(format!("{GRAPHQL_QUERY_PREFIX}{query}"));
    args
}

pub(super) fn actions_runs_args(name_with_owner: &str) -> Vec<String> {
    let endpoint = OVERVIEW_ACTIONS_ENDPOINT_FORMAT
        .replace(PH_REPO, name_with_owner)
        .replace(PH_PER_PAGE, &OVERVIEW_ACTIONS_PER_PAGE.to_string());
    let mut args = cmd_args(CMD_API);
    args.push(endpoint);
    args
}

// ── Process execution ──────────────────────────────────────────────────────

pub(super) fn repo_cwd() -> PathBuf {
    crate::modules::git::client::repo_dir()
}

/// Remove ANSI CSI sequences and carriage returns, then trim.
pub(super) fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ANSI_ESCAPE {
            if matches!(chars.peek(), Some(&next) if next == ANSI_CSI_INTRODUCER) {
                chars.next();
                for next in chars.by_ref() {
                    if (ANSI_CSI_FINAL_START..=ANSI_CSI_FINAL_END).contains(&next) {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out.trim().to_string()
}

pub(super) fn extract_error_text(stderr: &str, stdout: &str) -> String {
    let err = strip_ansi(stderr);
    if !err.is_empty() {
        return err;
    }
    let out = strip_ansi(stdout);
    if out.is_empty() {
        ERR_GH_UNKNOWN.to_string()
    } else {
        out
    }
}

pub(super) fn classify_failure(text: String) -> GhError {
    let lower = text.to_ascii_lowercase();
    if AUTH_ERROR_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        GhError::NotAuthenticated(text)
    } else {
        GhError::Failed(text)
    }
}

pub(super) async fn run_gh_in(cwd: &Path, args: &[String]) -> Result<String, GhError> {
    let output = Command::new(GH_BIN)
        .current_dir(cwd)
        .args(args)
        .envs(GH_NON_INTERACTIVE_ENV.iter().copied())
        .stdin(Stdio::null())
        .output()
        .await;
    match output {
        Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            Err(classify_failure(extract_error_text(&stderr, &stdout)))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(GhError::MissingCli),
        Err(err) => Err(GhError::Failed(format!("{ERR_GH_SPAWN}{err}"))),
    }
}

pub(super) async fn run_gh(args: &[String]) -> Result<String, GhError> {
    run_gh_in(&repo_cwd(), args).await
}

// ── Parsers ────────────────────────────────────────────────────────────────

pub(super) fn parse_json<T: DeserializeOwned>(out: &str) -> Result<T, GhError> {
    serde_json::from_str(out)
        .map_err(|err| GhError::Failed(format!("{ERR_PARSE_GITHUB_JSON}{err}")))
}
