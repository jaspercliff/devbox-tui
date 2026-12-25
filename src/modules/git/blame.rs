//! Parse `git blame --line-porcelain`.

use super::constants::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameLine {
    pub hash: String,
    pub line_no: usize,
    pub author: String,
    pub date: String,
    pub summary: String,
    pub content: String,
}

pub fn parse_blame_porcelain(output: &str) -> Vec<BlameLine> {
    let mut lines = Vec::new();
    let mut hash = String::new();
    let mut line_no = 0usize;
    let mut author = String::new();
    let mut time = 0i64;
    let mut summary = String::new();

    for raw in output.lines() {
        if let Some(content) = raw.strip_prefix(BLAME_CONTENT_PREFIX) {
            if !hash.is_empty() {
                let date = chrono::DateTime::from_timestamp(time, 0)
                    .map(|dt| dt.format(BLAME_DATE_FORMAT).to_string())
                    .unwrap_or_default();
                lines.push(BlameLine {
                    hash: std::mem::take(&mut hash),
                    line_no,
                    author: if author.is_empty() {
                        UNKNOWN_AUTHOR.to_string()
                    } else {
                        std::mem::take(&mut author)
                    },
                    date,
                    summary: std::mem::take(&mut summary),
                    content: content.to_string(),
                });
                time = 0;
            }
            continue;
        }
        if hash.is_empty() {
            let mut parts = raw.split_whitespace();
            let h = parts.next().unwrap_or_default();
            let _orig = parts.next();
            let final_line = parts.next().and_then(|s| s.parse().ok());
            if h.len() >= BLAME_HASH_MIN_LEN && h.chars().all(|c| c.is_ascii_hexdigit()) {
                hash = h.to_string();
                line_no = final_line.unwrap_or(0);
            }
            continue;
        }
        if let Some(a) = raw.strip_prefix(BLAME_AUTHOR_PREFIX) {
            author = a.to_string();
        } else if let Some(t) = raw.strip_prefix(BLAME_AUTHOR_TIME_PREFIX) {
            time = t.trim().parse().unwrap_or(0);
        } else if let Some(s) = raw.strip_prefix(BLAME_SUMMARY_PREFIX) {
            summary = s.to_string();
        }
    }
    lines
}

/// Stable color bucket for a commit hash, so lines from the same commit share a color.
pub fn blame_color_index(hash: &str) -> usize {
    let mut acc = 0usize;
    for b in hash.bytes() {
        acc = acc
            .wrapping_mul(BLAME_HASH_FOLD_PRIME)
            .wrapping_add(b as usize);
    }
    acc % BLAME_COLOR_BUCKETS
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
abc12345 1 1 2
author Alice
author-time 1700000000
summary feat: initial
\tfn main() {
abc12345 2 2
author Alice
author-time 1700000000
summary feat: initial
\t    println!(\"hi\");
def67890 3 3
author Bob
author-time 1700086400
summary fix: typo
\t}
";

    #[test]
    fn test_parse_blame_porcelain() {
        let lines = parse_blame_porcelain(SAMPLE);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].hash, "abc12345");
        assert_eq!(lines[0].author, "Alice");
        assert_eq!(lines[0].line_no, 1);
        assert_eq!(lines[0].content, "fn main() {");
        assert_eq!(lines[1].summary, "feat: initial");
        assert_eq!(lines[2].hash, "def67890");
        assert_eq!(lines[2].author, "Bob");
        assert_eq!(lines[2].date, "2023-11-15");
        assert_eq!(lines[2].content, "}");
    }

    #[test]
    fn test_blame_color_stability() {
        assert_eq!(blame_color_index("abc12345"), blame_color_index("abc12345"));
        assert!(blame_color_index("abc12345") < BLAME_COLOR_BUCKETS);
    }
}
