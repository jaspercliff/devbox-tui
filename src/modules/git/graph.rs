//! Parse `git log --graph --oneline --decorate --all` into structured rows.

use super::constants::*;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphRow {
    /// Graph drawing characters including the commit's `*` node.
    pub graph: String,
    pub hash: String,
    /// Decorations such as `(HEAD -> main, origin/main)`, empty if none.
    pub refs: String,
    pub author: String,
    pub date: String,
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
            // Ensure everything before the commit node is graph-drawing glyphs.
            if !line[..star].chars().all(is_graph_char) {
                return None;
            }
            let graph = line[..=star].to_string();
            let fields: Vec<&str> = line[star + 1..]
                .trim_start()
                .split(GRAPH_FIELD_SEPARATOR)
                .collect();
            let hash = fields.first()?.trim();
            if !looks_like_hash(hash) {
                return None;
            }
            let author = fields
                .get(1)
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let date = fields
                .get(2)
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let decorations = fields.get(3).map(|s| s.trim()).unwrap_or_default();
            let subject = fields
                .get(4)
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let refs = if decorations.is_empty() {
                String::new()
            } else {
                format!("({decorations})")
            };
            Some(GraphRow {
                graph,
                hash: hash.to_string(),
                refs,
                author,
                date,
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

    fn graph_line(
        graph: &str,
        hash: &str,
        author: &str,
        date: &str,
        deco: &str,
        subject: &str,
    ) -> String {
        format!(
            "{graph} {hash}{sep}{author}{sep}{date}{sep}{deco}{sep}{subject}",
            sep = GRAPH_FIELD_SEPARATOR
        )
    }

    #[test]
    fn test_parse_graph_log_basic() {
        let raw = [
            graph_line(
                "*",
                "a1b2c3d",
                "Jasper",
                "2 hours ago",
                "HEAD -> main, origin/main",
                "feat: add graph",
            ),
            graph_line(
                "*",
                "d4e5f6a",
                "Jasper",
                "3 hours ago",
                "",
                "Merge branch 'dev'",
            ),
            "|\\  ".to_string(),
            graph_line("| *", "b7c8d9e", "Dev", "yesterday", "dev", "fix: typo"),
            "|/  ".to_string(),
            graph_line("*", "f1e2d3c", "Jasper", "last week", "", "init"),
        ]
        .join("\n");
        let rows = parse_graph_log(&raw);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].graph, "*");
        assert_eq!(rows[0].hash, "a1b2c3d");
        assert_eq!(rows[0].refs, "(HEAD -> main, origin/main)");
        assert_eq!(rows[0].author, "Jasper");
        assert_eq!(rows[0].date, "2 hours ago");
        assert_eq!(rows[0].subject, "feat: add graph");
        assert_eq!(rows[1].graph, "*");
        assert_eq!(rows[1].refs, "");
        assert_eq!(rows[1].subject, "Merge branch 'dev'");
        assert_eq!(rows[2].graph, "| *");
        assert_eq!(rows[2].hash, "b7c8d9e");
        assert_eq!(rows[2].refs, "(dev)");
        assert_eq!(rows[3].graph, "*");
        assert_eq!(rows[3].subject, "init");
    }

    #[test]
    fn test_parse_graph_log_ignores_noise() {
        let raw = format!(
            "* notahash{sep}invalid\n{good}\n",
            sep = GRAPH_FIELD_SEPARATOR,
            good = graph_line("*", "0123abc", "Jasper", "now", "", "ok")
        );
        let rows = parse_graph_log(&raw);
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
