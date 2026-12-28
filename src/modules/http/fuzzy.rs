//! Shared fzf-style fuzzy ranking for HTTP module pickers (`gl` source picker
//! and `:workspaces` favorite workspace picker).

const FUZZY_SEPARATORS: &[char] = &[' ', '/', '.', ':', '_', '-', '#'];
const SCORE_MATCH: i64 = 1;
const SCORE_CONSECUTIVE: i64 = 8;
const SCORE_BOUNDARY: i64 = 10;
const SCORE_LENGTH_DIVISOR: i64 = 4;
const SUBSTRING_BONUS: i64 = 20;

/// Rank candidate indices for a whitespace-separated fuzzy query. Every token
/// must match the candidate's search key as an ordered subsequence; substring
/// and boundary matches score higher.
pub(crate) fn rank_with_keys(keys: &[String], query: &str) -> Vec<usize> {
    let tokens: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if tokens.is_empty() {
        return (0..keys.len()).collect();
    }
    let mut ranked: Vec<(i64, usize)> = keys
        .iter()
        .enumerate()
        .filter_map(|(index, haystack)| {
            let mut total = 0i64;
            for token in &tokens {
                total += fuzzy_score(haystack, token)?;
                if haystack.contains(token.as_str()) {
                    total += SUBSTRING_BONUS;
                }
            }
            Some((total, index))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    ranked.into_iter().map(|(_, index)| index).collect()
}

/// Ordered-subsequence fuzzy match over already-lowercased strings.
pub(crate) fn fuzzy_score(haystack: &str, query: &str) -> Option<i64> {
    if query.is_empty() {
        return Some(0);
    }
    let hay = haystack.as_bytes();
    let needle = query.as_bytes();
    let mut query_index = 0usize;
    let mut previous: Option<usize> = None;
    let mut score = 0i64;
    for (index, &byte) in hay.iter().enumerate() {
        if byte != needle[query_index] {
            continue;
        }
        score += SCORE_MATCH;
        if index > 0 && previous == Some(index - 1) {
            score += SCORE_CONSECUTIVE;
        }
        if index == 0 || FUZZY_SEPARATORS.contains(&(hay[index - 1] as char)) {
            score += SCORE_BOUNDARY;
        }
        previous = Some(index);
        query_index += 1;
        if query_index == needle.len() {
            break;
        }
    }
    if query_index == needle.len() {
        Some(score - (hay.len() as i64 / SCORE_LENGTH_DIVISOR))
    } else {
        None
    }
}
