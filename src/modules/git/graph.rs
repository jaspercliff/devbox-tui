//! Parse `git log --graph --oneline --decorate --all` into structured rows.

use super::constants::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphRow {
    /// Graph drawing characters including the commit's `*` node.
    pub graph: String,
    pub hash: String,
    /// Decorations such as `(HEAD -> main, origin/main)`, empty if none.
    pub refs: String,
    pub subject: String,
}

fn is_graph_char(c: char) -> bool {
    matches!(
        c,
        LINE_GRAPH_STAR
            | LINE_GRAPH_PIPE
            | LINE_GRAPH_SLASH
            | LINE_GRAPH_BACKSLASH
            | LINE_GRAPH_UNDERSCORE
            | LINE_GRAPH_SPACE
    )
}

fn looks_like_hash(s: &str) -> bool {
    s.len() >= BLAME_HASH_MIN_LEN && s.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn parse_graph_log(output: &str) -> Vec<GraphRow> {
    output
        .lines()
        .filter_map(|line| {
            let star = line.find(LINE_GRAPH_STAR)?;
            let after_star = line[star + 1..].trim_start();
            let hash = after_star.split_whitespace().next()?;
            if !looks_like_hash(hash) {
                return None;
            }
            // Ensure everything before the commit node is graph-drawing glyphs.
            if !line[..star].chars().all(is_graph_char) {
                return None;
            }
            let graph = line[..=star].to_string();
            let tail = after_star[hash.len()..].trim_start();
            let (refs, subject) = if let Some(rest) = tail.strip_prefix('(')
                && let Some(end) = rest.find(')')
            {
                (
                    format!("({})", &rest[..end]),
                    rest[end + 1..].trim_start().to_string(),
                )
            } else {
                (String::new(), tail.to_string())
            };
            Some(GraphRow {
                graph,
                hash: hash.to_string(),
                refs,
                subject,
            })
        })
        .collect()
}

/// Color lane index for a graph character based on its column.
pub fn lane_color_index(col: usize) -> usize {
    col % 6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_graph_log_basic() {
        let raw = "\
* a1b2c3d (HEAD -> main, origin/main) feat: add graph
*   d4e5f6a Merge branch 'dev'
|\\  
| * b7c8d9e (dev) fix: typo
|/  
* f1e2d3c init
";
        let rows = parse_graph_log(raw);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].graph, "*");
        assert_eq!(rows[0].hash, "a1b2c3d");
        assert_eq!(rows[0].refs, "(HEAD -> main, origin/main)");
        assert_eq!(rows[0].subject, "feat: add graph");
        assert_eq!(rows[1].graph, "*");
        assert_eq!(rows[1].subject, "Merge branch 'dev'");
        assert_eq!(rows[2].graph, "| *");
        assert_eq!(rows[2].hash, "b7c8d9e");
        assert_eq!(rows[2].refs, "(dev)");
        assert_eq!(rows[3].graph, "*");
        assert_eq!(rows[3].subject, "init");
    }

    #[test]
    fn test_parse_graph_log_ignores_noise() {
        let raw = "* notahash invalid\n* 0123abc ok\n";
        let rows = parse_graph_log(raw);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].hash, "0123abc");
    }

    #[test]
    fn test_lane_color_index_wraps() {
        assert_eq!(lane_color_index(0), 0);
        assert_eq!(lane_color_index(6), 0);
        assert_eq!(lane_color_index(3), 3);
    }
}
