//! Interactive rebase todo list editing and serialization.

use std::collections::VecDeque;

use super::constants::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseTodoItem {
    pub action: &'static str,
    pub hash: String,
    pub subject: String,
    /// Replacement commit message used by `reword`.
    pub message: Option<String>,
}

/// Parse `git log --reverse --format=%h%x09%s <base>..HEAD`.
pub fn parse_todo_log(output: &str) -> Vec<RebaseTodoItem> {
    output
        .lines()
        .filter_map(|line| {
            let (hash, subject) = line.split_once('\t')?;
            let hash = hash.trim();
            if hash.is_empty() {
                return None;
            }
            Some(RebaseTodoItem {
                action: REBASE_ACTION_PICK,
                hash: hash.to_string(),
                subject: subject.trim().to_string(),
                message: None,
            })
        })
        .collect()
}

pub fn render_todo_script(items: &[RebaseTodoItem]) -> String {
    let mut out = String::new();
    out.push_str(REBASE_TODO_COMMENT);
    out.push('\n');
    for item in items {
        out.push_str(item.action);
        out.push(' ');
        out.push_str(&item.hash);
        out.push(' ');
        out.push_str(&item.subject);
        out.push('\n');
    }
    out
}

/// Build the ordered queue of `GIT_EDITOR` responses for a rebase todo list.
///
/// Git invokes the commit-message editor once for each `reword` and `squash`
/// action in todo order. `Some(message)` replaces the editor buffer; `None`
/// leaves the combined message produced by Git untouched.
pub fn encode_editor_queue(items: &[RebaseTodoItem]) -> String {
    let queue: Vec<Option<String>> = items
        .iter()
        .filter_map(|item| match item.action {
            REBASE_ACTION_REWORD => Some(Some(
                item.message.clone().unwrap_or_else(|| item.subject.clone()),
            )),
            REBASE_ACTION_SQUASH => Some(None),
            _ => None,
        })
        .collect();
    serde_json::to_string(&queue).unwrap_or_else(|_| "[]".to_string())
}

pub fn decode_editor_queue(text: &str) -> VecDeque<Option<String>> {
    serde_json::from_str(text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_todo_log() {
        let raw = "aaa111\tfeat: one\nbbb222\tfix: two\n";
        let items = parse_todo_log(raw);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].action, REBASE_ACTION_PICK);
        assert_eq!(items[1].hash, "bbb222");
        assert_eq!(items[1].subject, "fix: two");
    }

    #[test]
    fn test_render_todo_script_and_message_map() {
        let mut items = parse_todo_log("aaa111\tfirst\nbbb222\tsecond\n");
        items[1].action = REBASE_ACTION_REWORD;
        items[1].message = Some("second reworded".to_string());
        let script = render_todo_script(&items);
        assert!(script.contains("pick aaa111 first"));
        assert!(script.contains("reword bbb222 second"));
        let mut queue = decode_editor_queue(&encode_editor_queue(&items));
        assert_eq!(queue.pop_front(), Some(Some("second reworded".to_string())));
        assert!(queue.is_empty());
    }
}
