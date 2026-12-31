//! Pure helpers bridging Todo titles and Git branch names.
//!
//! Nothing here touches the terminal or the filesystem, so the naming rules
//! can be unit-tested independently from the TUI state machine.

use super::constants::*;
use crate::config;
use crate::modules::git::client;

/// Name of the collection that represents the Git repository the app was
/// started in (session-independent).
pub fn repo_collection_name() -> Option<String> {
    client::startup_repo_name()
}

/// Current branch of the active repository (`None` outside a repo or when
/// HEAD is detached).
///
/// This is a silent background probe (polled by the Todo module's tick); it
/// must not report to the CLI command toast.
pub fn current_branch() -> Option<String> {
    let root = client::active_repo_root()?;
    let output = std::process::Command::new(GIT_COMMAND)
        .current_dir(root)
        .args(GIT_CURRENT_BRANCH_ARGS)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!branch.is_empty() && branch != GIT_HEAD_DETACHED).then_some(branch)
}

/// Turn a branch name such as `feat/add-user-login` into a readable todo
/// title (`add user login`).
pub fn branch_to_title(branch: &str) -> String {
    let slug = branch
        .rsplit_once(BRANCH_NAME_SEPARATOR)
        .map_or(branch, |(_, suffix)| suffix);
    let words: Vec<&str> = slug
        .split([SLUG_SEPARATOR, '_'])
        .filter(|part| !part.is_empty())
        .collect();
    if words.is_empty() {
        branch.to_string()
    } else {
        words.join(" ")
    }
}

/// True when a title can be used directly as an English branch name.
/// Any non-ASCII character (Chinese, emoji, …) forces the naming dialog.
pub fn is_ascii_title(title: &str) -> bool {
    title.is_ascii() && title.chars().any(|c| c.is_ascii_alphabetic())
}

/// Characters accepted while typing a branch name in the dialog.
pub fn is_branch_input_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || ASCII_TOKEN_CHARS.contains(&c)
}

/// Branch prefixes offered by the dialog (configurable).
pub fn branch_prefixes() -> Vec<String> {
    config::get().git_branch_prefixes.clone()
}

pub fn branch_name(prefix: &str, slug: &str) -> String {
    format!("{prefix}{BRANCH_NAME_SEPARATOR}{slug}")
}

/// Turn an arbitrary (ASCII) title into a lowercase, hyphen-separated slug.
pub fn slugify(title: &str) -> String {
    let mut out = String::new();
    for c in title.to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(SLUG_SEPARATOR) {
            out.push(SLUG_SEPARATOR);
        }
    }
    let trimmed = out.trim_matches(SLUG_SEPARATOR).to_string();
    if trimmed.len() <= SLUG_MAX_LEN {
        return trimmed;
    }
    // Prefer cutting on a word boundary instead of splitting a word in half.
    let cut = trimmed[..SLUG_MAX_LEN]
        .rfind(SLUG_SEPARATOR)
        .filter(|idx| *idx > 0)
        .unwrap_or(SLUG_MAX_LEN);
    trimmed[..cut].trim_end_matches(SLUG_SEPARATOR).to_string()
}

/// Extract lowercase ASCII words from a mixed Chinese/English title.
fn ascii_tokens(title: &str) -> Vec<String> {
    title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Map Chinese keywords to English slugs, consuming matched phrases so
/// overlapping words (e.g. 热修复 / 修复) do not produce duplicates.
fn keyword_slugs(title: &str) -> Vec<String> {
    let mut rest = title.to_string();
    let mut slugs: Vec<String> = Vec::new();
    for (word, slug) in TITLE_KEYWORD_MAP {
        if rest.contains(word) {
            if !slugs.iter().any(|s| s == slug) {
                slugs.push((*slug).to_string());
            }
            rest = rest.replace(word, KEYWORD_CONSUMED);
        }
    }
    slugs
}

fn push_candidate(candidates: &mut Vec<String>, raw: &str) {
    if candidates.len() >= CANDIDATE_LIMIT {
        return;
    }
    let slug = slugify(raw);
    if !slug.is_empty() && !candidates.contains(&slug) {
        candidates.push(slug);
    }
}

/// Suggest short English names for a Chinese (or mixed) title. The dialog
/// lets the user pick one or type their own.
pub fn candidate_names(title: &str) -> Vec<String> {
    let keywords = keyword_slugs(title);
    let tokens = ascii_tokens(title);
    let keyword_slug = keywords.join(SLUG_SEPARATOR_STR);
    let ascii_slug = tokens.join(SLUG_SEPARATOR_STR);
    let mut candidates: Vec<String> = Vec::new();
    push_candidate(&mut candidates, &keyword_slug);
    push_candidate(&mut candidates, &ascii_slug);
    if !keywords.is_empty() && !tokens.is_empty() {
        push_candidate(
            &mut candidates,
            &[keyword_slug, ascii_slug.clone()].join(SLUG_SEPARATOR_STR),
        );
    }
    if keywords.len() > 2 {
        push_candidate(&mut candidates, &keywords[..2].join(SLUG_SEPARATOR_STR));
    }
    if tokens.len() > 1 {
        push_candidate(&mut candidates, &tokens[..2].join(SLUG_SEPARATOR_STR));
    }
    candidates
}

/// Index of the prefix that best matches the todo title, defaulting to 0.
pub fn suggested_prefix_index(title: &str, prefixes: &[String]) -> usize {
    let folded = title.to_ascii_lowercase();
    for (word, prefix) in PREFIX_HINT_KEYWORDS {
        if (folded.contains(word) || title.contains(word))
            && let Some(idx) = prefixes.iter().position(|p| p == prefix)
        {
            return idx;
        }
    }
    0
}

/// Build and validate the full branch name from dialog state.
pub fn branch_from_parts(
    prefixes: &[String],
    prefix_index: usize,
    slug: &str,
) -> Result<String, &'static str> {
    if slug.trim().is_empty() {
        return Err(MSG_BRANCH_EMPTY);
    }
    let prefix = prefixes
        .get(prefix_index)
        .map(String::as_str)
        .unwrap_or(DEFAULT_BRANCH_PREFIX);
    let name = branch_name(prefix, slug.trim());
    validate_branch_name(&name)?;
    Ok(name)
}

/// Split an AI-generated full branch name into a known prefix index and slug.
/// Unknown prefixes fall back to `current_prefix` plus the last path segment.
pub fn split_generated_branch(
    prefixes: &[String],
    current_prefix: usize,
    name: &str,
) -> Option<(usize, String)> {
    for (idx, prefix) in prefixes.iter().enumerate() {
        if let Some(rest) = name
            .strip_prefix(prefix.as_str())
            .and_then(|rest| rest.strip_prefix(BRANCH_NAME_SEPARATOR))
            .map(str::trim)
            .filter(|rest| !rest.is_empty())
        {
            return Some((idx, rest.to_string()));
        }
    }
    let slug = name
        .rsplit_once(BRANCH_NAME_SEPARATOR)
        .map_or(name, |(_, suffix)| suffix)
        .trim();
    (!slug.is_empty()).then(|| (current_prefix, slug.to_string()))
}

/// Validate a full branch name against the rules checked by
/// `git check-ref-format`: no spaces / control chars / `~^:?*[\`, no `..`,
/// `//` or `@{`, no leading dot, no empty path segment, no `.lock` suffix.
pub fn validate_branch_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err(MSG_BRANCH_EMPTY);
    }
    if !name.is_ascii() || name.chars().any(|c| c.is_ascii_control()) {
        return Err(MSG_BRANCH_ASCII_ONLY);
    }
    if name.len() > REF_MAX_LEN
        || name.contains(REF_DOUBLE_DOT)
        || name.contains(REF_DOUBLE_SLASH)
        || name.contains(REF_AT_BRACE)
        || name.starts_with(REF_LEADING_DOT)
        || name.starts_with(REF_SLASH)
        || name.ends_with(REF_SLASH)
        || name.ends_with(REF_LEADING_DOT)
        || name.ends_with(REF_LOCK_SUFFIX)
        || name.chars().any(|c| REF_FORBIDDEN_CHARS.contains(&c))
        || name.split(REF_SLASH).any(str::is_empty)
    {
        return Err(MSG_BRANCH_INVALID);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_normalizes_english_titles() {
        assert_eq!(slugify("Add User Login"), "add-user-login");
        assert_eq!(slugify("  Fix: OAuth2 / JWT!! "), "fix-oauth2-jwt");
        assert_eq!(slugify("---"), "");
        assert!(slugify(&"a".repeat(200)).len() <= SLUG_MAX_LEN);
    }

    #[test]
    fn ascii_titles_skip_the_dialog() {
        assert!(is_ascii_title("add user login"));
        assert!(!is_ascii_title("修复登录页面"));
        assert!(!is_ascii_title("Add 登录"));
        assert!(!is_ascii_title("12345"));
    }

    #[test]
    fn candidates_mix_keyword_mapping_and_ascii_tokens() {
        let candidates = candidate_names("修复 Kafka offset 闪退问题");
        assert!(!candidates.is_empty());
        assert!(candidates.len() <= CANDIDATE_LIMIT);
        assert!(candidates.iter().any(|c| c.contains("kafka")));
        assert!(candidates.iter().all(|c| validate_branch_name(c).is_ok()));
    }

    #[test]
    fn candidates_are_deduplicated() {
        let candidates = candidate_names("修复登录页面");
        let mut deduped = candidates.clone();
        deduped.sort();
        deduped.dedup();
        assert_eq!(candidates.len(), deduped.len());
    }

    #[test]
    fn suggested_prefix_follows_keywords() {
        let prefixes = vec!["feat", "fix", "refactor"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        assert_eq!(suggested_prefix_index("修复登录闪退", &prefixes), 1);
        assert_eq!(suggested_prefix_index("重构用户模块", &prefixes), 2);
        assert_eq!(suggested_prefix_index("新增导出功能", &prefixes), 0);
    }

    #[test]
    fn branch_name_and_validation() {
        assert_eq!(branch_name("feat", "add-login"), "feat/add-login");
        assert!(validate_branch_name("feat/add-login").is_ok());
        assert!(validate_branch_name("hotfix/oauth_2").is_ok());
        assert_eq!(validate_branch_name(""), Err(MSG_BRANCH_EMPTY));
        assert_eq!(
            validate_branch_name("feat/中文"),
            Err(MSG_BRANCH_ASCII_ONLY)
        );
        assert_eq!(
            validate_branch_name("feat/bad name"),
            Err(MSG_BRANCH_INVALID)
        );
        assert_eq!(validate_branch_name("feat/a..b"), Err(MSG_BRANCH_INVALID));
        assert_eq!(validate_branch_name("feat//a"), Err(MSG_BRANCH_INVALID));
        assert_eq!(validate_branch_name("feat/a.lock"), Err(MSG_BRANCH_INVALID));
        assert_eq!(validate_branch_name("/feat"), Err(MSG_BRANCH_INVALID));
    }

    #[test]
    fn input_char_filter_accepts_git_safe_characters() {
        assert!(is_branch_input_char('a'));
        assert!(is_branch_input_char('-'));
        assert!(is_branch_input_char('/'));
        assert!(!is_branch_input_char(' '));
        assert!(!is_branch_input_char('中'));
    }

    #[test]
    fn branch_to_title_strips_prefix_and_separators() {
        assert_eq!(branch_to_title("feat/add-user-login"), "add user login");
        assert_eq!(branch_to_title("fix_oauth"), "fix oauth");
        assert_eq!(branch_to_title("main"), "main");
        assert_eq!(branch_to_title("hotfix/"), "hotfix/");
    }
}
