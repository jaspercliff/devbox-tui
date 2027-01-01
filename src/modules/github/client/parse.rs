use super::*;

pub(super) fn author_login(author: &Option<ActorDto>) -> String {
    author
        .as_ref()
        .map(ActorDto::login_or_unknown)
        .unwrap_or_else(|| FALLBACK_UNKNOWN_AUTHOR.to_string())
}

pub(super) fn label_names(labels: Vec<LabelDto>) -> Vec<String> {
    labels
        .into_iter()
        .map(|label| label.name)
        .filter(|name| !name.is_empty())
        .collect()
}

pub(super) fn assignee_logins(assignees: Vec<ActorDto>) -> Vec<String> {
    assignees
        .into_iter()
        .filter(|actor| !actor.login.is_empty())
        .map(|actor| actor.login)
        .collect()
}

pub(super) fn comments(list: Vec<CommentDto>) -> Vec<GhComment> {
    list.into_iter()
        .map(|c| GhComment {
            author: author_login(&c.author),
            body: c.body,
            created_at: c.created_at,
        })
        .collect()
}

pub(super) fn check_state_from(raw: &str) -> CheckState {
    let value = raw.to_ascii_lowercase();
    if CHECK_PASS_VALUES.contains(&value.as_str()) {
        CheckState::Success
    } else if CHECK_FAIL_VALUES.contains(&value.as_str()) {
        CheckState::Failure
    } else if CHECK_SKIP_VALUES.contains(&value.as_str()) {
        CheckState::Skipped
    } else {
        CheckState::Pending
    }
}

pub(super) fn normalize_check(dto: CheckDto) -> GhCheck {
    let name = dto
        .name
        .filter(|name| !name.is_empty())
        .or_else(|| dto.context.filter(|context| !context.is_empty()))
        .unwrap_or_else(|| FALLBACK_EMPTY_NAME.to_string());
    let raw = dto
        .conclusion
        .filter(|value| !value.is_empty())
        .or_else(|| dto.state.filter(|value| !value.is_empty()))
        .or_else(|| dto.status.filter(|value| !value.is_empty()))
        .unwrap_or_default();
    let state = check_state_from(&raw);
    GhCheck {
        name,
        state,
        raw: raw.to_ascii_uppercase(),
    }
}

pub(super) fn parse_repo(out: &str) -> Result<GhRepo, GhError> {
    let dto: RepoDto = parse_json(out)?;
    Ok(GhRepo {
        name_with_owner: dto.name_with_owner,
        url: dto.url,
        description: dto.description,
        default_branch: dto.default_branch_ref.map(|r| r.name).unwrap_or_default(),
        is_private: dto.is_private,
    })
}

pub(super) fn pr_from_dto(dto: PrDto) -> GhPr {
    GhPr {
        number: dto.number,
        title: dto.title,
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        is_draft: dto.is_draft,
        head_ref: dto.head_ref_name,
        base_ref: dto.base_ref_name,
        review_decision: dto.review_decision.to_ascii_uppercase(),
        updated_at: dto.updated_at,
        url: dto.url,
        labels: label_names(dto.labels),
    }
}

pub(super) fn parse_pulls(out: &str) -> Result<Vec<GhPr>, GhError> {
    let list: Vec<PrDto> = parse_json(out)?;
    Ok(list.into_iter().map(pr_from_dto).collect())
}

pub(super) fn parse_pr_detail(out: &str) -> Result<GhPrDetail, GhError> {
    let dto: PrDetailDto = parse_json(out)?;
    Ok(GhPrDetail {
        number: dto.number,
        title: dto.title,
        body: dto.body.unwrap_or_default(),
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        is_draft: dto.is_draft,
        head_ref: dto.head_ref_name,
        base_ref: dto.base_ref_name,
        review_decision: dto.review_decision.to_ascii_uppercase(),
        mergeable: dto.mergeable.to_ascii_uppercase(),
        merge_state_status: dto.merge_state_status.to_ascii_uppercase(),
        additions: dto.additions,
        deletions: dto.deletions,
        changed_files: dto.changed_files,
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
        labels: label_names(dto.labels),
        assignees: assignee_logins(dto.assignees),
        checks: dto
            .status_check_rollup
            .into_iter()
            .map(normalize_check)
            .collect(),
        comments: comments(dto.comments),
    })
}

pub(super) fn issue_from_dto(dto: IssueDto) -> GhIssue {
    GhIssue {
        number: dto.number,
        title: dto.title,
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        labels: label_names(dto.labels),
        assignees: assignee_logins(dto.assignees),
        updated_at: dto.updated_at,
        url: dto.url,
    }
}

pub(super) fn parse_issues(out: &str) -> Result<Vec<GhIssue>, GhError> {
    let list: Vec<IssueDto> = parse_json(out)?;
    Ok(list.into_iter().map(issue_from_dto).collect())
}

pub(super) fn parse_issue_detail(out: &str) -> Result<GhIssueDetail, GhError> {
    let dto: IssueDetailDto = parse_json(out)?;
    Ok(GhIssueDetail {
        number: dto.number,
        title: dto.title,
        body: dto.body.unwrap_or_default(),
        author: author_login(&dto.author),
        state: dto.state.to_ascii_uppercase(),
        labels: label_names(dto.labels),
        assignees: assignee_logins(dto.assignees),
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
        comments: comments(dto.comments),
    })
}

pub(super) fn run_from_dto(dto: RunDto) -> GhRun {
    GhRun {
        id: dto.database_id,
        name: dto.name,
        display_title: dto.display_title,
        status: dto.status.to_ascii_lowercase(),
        conclusion: dto.conclusion.to_ascii_lowercase(),
        workflow_name: dto.workflow_name,
        head_branch: dto.head_branch,
        event: dto.event,
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
    }
}

pub(super) fn parse_runs(out: &str) -> Result<Vec<GhRun>, GhError> {
    let list: Vec<RunDto> = parse_json(out)?;
    Ok(list.into_iter().map(run_from_dto).collect())
}

pub(super) fn parse_run_detail(out: &str) -> Result<GhRunDetail, GhError> {
    let dto: RunDetailDto = parse_json(out)?;
    Ok(GhRunDetail {
        id: dto.database_id,
        name: dto.name,
        display_title: dto.display_title,
        status: dto.status.to_ascii_lowercase(),
        conclusion: dto.conclusion.to_ascii_lowercase(),
        workflow_name: dto.workflow_name,
        head_branch: dto.head_branch,
        head_sha: dto.head_sha.to_ascii_lowercase(),
        event: dto.event,
        created_at: dto.created_at,
        updated_at: dto.updated_at,
        url: dto.url,
        jobs: dto
            .jobs
            .into_iter()
            .map(|job| GhJob {
                name: job.name,
                status: job.status.to_ascii_lowercase(),
                conclusion: job.conclusion.to_ascii_lowercase(),
                steps: job
                    .steps
                    .into_iter()
                    .map(|step| GhStep {
                        name: step.name,
                        status: step.status.to_ascii_lowercase(),
                        conclusion: step.conclusion.to_ascii_lowercase(),
                    })
                    .collect(),
            })
            .collect(),
    })
}

pub(super) fn contribution_level_from(raw: &str, count: u32) -> u8 {
    match raw.to_ascii_uppercase().as_str() {
        CONTRIB_LEVEL_NONE => 0,
        CONTRIB_LEVEL_FIRST_QUARTILE => 1,
        CONTRIB_LEVEL_SECOND_QUARTILE => 2,
        CONTRIB_LEVEL_THIRD_QUARTILE => 3,
        CONTRIB_LEVEL_FOURTH_QUARTILE => 4,
        _ if count == 0 => 0,
        _ => 1,
    }
}

pub(super) fn graphql_error(errors: &[GraphQlErrorDto]) -> Option<GhError> {
    if errors.is_empty() {
        return None;
    }
    let message = errors
        .iter()
        .map(|error| error.message.trim())
        .filter(|message| !message.is_empty())
        .collect::<Vec<_>>()
        .join(GRAPHQL_ERROR_JOIN);
    let message = if message.is_empty() {
        ERR_GH_UNKNOWN.to_string()
    } else {
        message
    };
    Some(classify_failure(message))
}

pub(super) fn parse_repo_overview(out: &str) -> Result<GhRepoOverview, GhError> {
    let dto: RepoOverviewResponseDto = parse_json(out)?;
    if let Some(err) = graphql_error(&dto.errors) {
        return Err(err);
    }
    let Some(repo) = dto.data.and_then(|data| data.repository) else {
        return Err(GhError::Failed(ERR_OVERVIEW_MISSING_DATA.to_string()));
    };
    let open_pulls = repo
        .pull_requests
        .map(|counts| counts.total_count)
        .unwrap_or_default();
    let open_issues = repo
        .issues
        .map(|counts| counts.total_count)
        .unwrap_or_default();
    let last_merge = repo
        .merged
        .map(|connection| connection.nodes)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|node| {
            let merged_at = node.merged_at.filter(|value| !value.is_empty())?;
            Some(GhMergeInfo {
                number: node.number,
                title: node.title,
                merged_at,
            })
        })
        .max_by(|left, right| left.merged_at.cmp(&right.merged_at));
    Ok(GhRepoOverview {
        open_pulls,
        open_issues,
        last_merge,
        actions_total: 0,
        actions_success: 0,
    })
}

pub(super) fn summarize_actions_runs(out: &str, now: DateTime<Utc>) -> Result<(u32, u32), GhError> {
    let dto: ActionsRunsResponseDto = parse_json(out)?;
    let cutoff = now - Duration::days(OVERVIEW_ACTIONS_WINDOW_DAYS);
    let mut total = 0u32;
    let mut success = 0u32;
    for run in dto.workflow_runs {
        let Ok(created) = DateTime::parse_from_rfc3339(&run.created_at) else {
            continue;
        };
        if created.with_timezone(&Utc) < cutoff {
            continue;
        }
        if run.status.to_ascii_lowercase() != RUN_STATUS_COMPLETED {
            continue;
        }
        let conclusion = run.conclusion.unwrap_or_default().to_ascii_lowercase();
        if conclusion == RUN_CONCLUSION_EMPTY
            || conclusion == RUN_CONCLUSION_SKIPPED
            || conclusion == RUN_CONCLUSION_NEUTRAL
        {
            continue;
        }
        total += 1;
        if conclusion == RUN_CONCLUSION_SUCCESS {
            success += 1;
        }
    }
    Ok((total, success))
}

pub(super) fn parse_contributions(out: &str, year: i32) -> Result<GhContributionCalendar, GhError> {
    let dto: ContributionsResponseDto = parse_json(out)?;
    if let Some(err) = graphql_error(&dto.errors) {
        return Err(err);
    }
    let Some(viewer) = dto.data.and_then(|data| data.viewer) else {
        return Err(GhError::Failed(ERR_CONTRIB_MISSING_DATA.to_string()));
    };
    let Some(calendar) = viewer
        .contributions_collection
        .and_then(|collection| collection.contribution_calendar)
    else {
        return Err(GhError::Failed(ERR_CONTRIB_MISSING_DATA.to_string()));
    };
    let weeks = calendar
        .weeks
        .into_iter()
        .map(|week| GhContributionWeek {
            days: week
                .contribution_days
                .into_iter()
                .filter(|day| !day.date.is_empty())
                .map(|day| GhContributionDay {
                    date: day.date,
                    count: day.contribution_count,
                    level: contribution_level_from(&day.contribution_level, day.contribution_count),
                    weekday: day.weekday.min(6),
                })
                .collect(),
        })
        .collect();
    Ok(GhContributionCalendar {
        login: viewer.login,
        year,
        total: calendar.total_contributions,
        weeks,
    })
}

// ── High-level loaders ─────────────────────────────────────────────────────
