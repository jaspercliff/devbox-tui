use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD},
};
use chrono::{DateTime, Utc};
use tokio::sync::mpsc;

use crate::action::Action;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffKind {
    Same,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

pub fn format_json(input: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(input).map_err(|e| format!("JSON parse error: {e}"))?;
    serde_json::to_string_pretty(&val).map_err(|e| format!("JSON format error: {e}"))
}

pub fn minify_json(input: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(input).map_err(|e| format!("JSON parse error: {e}"))?;
    serde_json::to_string(&val).map_err(|e| format!("JSON minify error: {e}"))
}

pub fn base64_encode(input: &str, url_safe: bool) -> String {
    if url_safe {
        URL_SAFE.encode(input.as_bytes())
    } else {
        STANDARD.encode(input.as_bytes())
    }
}

pub fn base64_decode(input: &str, url_safe: bool) -> Result<String, String> {
    let trimmed = input.trim();
    let bytes = if url_safe {
        URL_SAFE.decode(trimmed)
    } else {
        STANDARD.decode(trimmed)
    }
    .map_err(|e| format!("Base64 decode error: {e}"))?;

    String::from_utf8(bytes).map_err(|e| format!("UTF-8 decode error: {e}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortProcess {
    pub command: String,
    pub pid: String,
    pub user: String,
    pub address: String,
}

pub fn parse_lsof_output(output: &str) -> Vec<PortProcess> {
    let mut out = Vec::new();
    for line in output.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            continue;
        }
        let command = cols[0].to_string();
        let pid = cols[1].to_string();
        let user = cols[2].to_string();
        let address = cols[8..].join(" ");
        out.push(PortProcess {
            command,
            pid,
            user,
            address,
        });
    }
    out
}

pub async fn list_listening_ports(port: Option<u16>) -> Result<Vec<PortProcess>, String> {
    let target = match port {
        Some(p) => format!("-iTCP:{p}"),
        None => "-iTCP".to_string(),
    };
    let out = tokio::process::Command::new("lsof")
        .args(["-nP", &target, "-sTCP:LISTEN"])
        .output()
        .await
        .map_err(|e| format!("Failed to run lsof: {e}"))?;

    // lsof exits with 1 when no matching processes are found
    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(parse_lsof_output(&stdout))
}

pub async fn kill_pid(pid: &str, force: bool) -> Result<String, String> {
    let mut cmd = tokio::process::Command::new("kill");
    if force {
        cmd.arg("-9");
    }
    let out = cmd
        .arg(pid)
        .output()
        .await
        .map_err(|e| format!("Failed to run kill: {e}"))?;

    if out.status.success() {
        Ok(format!("Terminated PID {pid}"))
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            format!("Failed to kill PID {pid}")
        } else {
            err
        })
    }
}

pub async fn kill_port(port: u16, force: bool) -> Result<String, String> {
    let procs = list_listening_ports(Some(port)).await?;
    if procs.is_empty() {
        return Ok(format!("Port {port} is not in use"));
    }
    let mut pids: Vec<String> = procs.into_iter().map(|p| p.pid).collect();
    pids.sort();
    pids.dedup();
    let count = pids.len();
    for pid in pids {
        kill_pid(&pid, force).await?;
    }
    Ok(format!("Cleaned port {port} ({count} process(es) killed)"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtDecoded {
    pub header_pretty: String,
    pub payload_pretty: String,
    pub signature: String,
    pub exp_status: Option<(String, bool)>, // (human-readable message, is_expired)
    pub iat_str: Option<String>,
}

pub fn decode_jwt(token: &str) -> Result<JwtDecoded, String> {
    let cleaned = token.trim().strip_prefix("Bearer ").unwrap_or(token.trim());
    let parts: Vec<&str> = cleaned.split('.').collect();
    if parts.len() != 3 {
        return Err(format!(
            "Invalid JWT: expected 3 dot-separated parts, got {}",
            parts.len()
        ));
    }

    let decode_part = |part: &str, label: &str| -> Result<serde_json::Value, String> {
        let bytes = URL_SAFE_NO_PAD
            .decode(part)
            .or_else(|_| URL_SAFE.decode(part))
            .map_err(|e| format!("Invalid {label} base64url: {e}"))?;
        let text = String::from_utf8(bytes).map_err(|e| format!("Invalid {label} UTF-8: {e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("Invalid {label} JSON: {e}"))
    };

    let header_val = decode_part(parts[0], "header")?;
    let payload_val = decode_part(parts[1], "payload")?;

    let header_pretty = serde_json::to_string_pretty(&header_val)
        .map_err(|e| format!("Header format error: {e}"))?;
    let payload_pretty = serde_json::to_string_pretty(&payload_val)
        .map_err(|e| format!("Payload format error: {e}"))?;

    let now_ts = Utc::now().timestamp();
    let exp_status = payload_val.get("exp").and_then(|v| v.as_i64()).map(|ts| {
        let dt_str = DateTime::<Utc>::from_timestamp(ts, 0)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| ts.to_string());
        if ts < now_ts {
            (format!("EXPIRED at {dt_str}"), true)
        } else {
            let rem = ts - now_ts;
            let hrs = rem / 3600;
            let mins = (rem % 3600) / 60;
            (format!("VALID until {dt_str} ({hrs}h {mins}m left)"), false)
        }
    });

    let iat_str = payload_val.get("iat").and_then(|v| v.as_i64()).map(|ts| {
        DateTime::<Utc>::from_timestamp(ts, 0)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| ts.to_string())
    });

    Ok(JwtDecoded {
        header_pretty,
        payload_pretty,
        signature: parts[2].to_string(),
        exp_status,
        iat_str,
    })
}

/// Line-by-line LCS diff for clean, dependency-free unified diff output.
pub fn compute_line_diff(old_text: &str, new_text: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old_text.lines().collect();
    let b: Vec<&str> = new_text.lines().collect();
    let n = a.len();
    let m = b.len();

    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                1 + dp[i + 1][j + 1]
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut old_ln, mut new_ln) = (1, 1);

    while i < n && j < m {
        if a[i] == b[j] {
            out.push(DiffLine {
                kind: DiffKind::Same,
                old_line: Some(old_ln),
                new_line: Some(new_ln),
                text: a[i].to_string(),
            });
            i += 1;
            j += 1;
            old_ln += 1;
            new_ln += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine {
                kind: DiffKind::Removed,
                old_line: Some(old_ln),
                new_line: None,
                text: a[i].to_string(),
            });
            i += 1;
            old_ln += 1;
        } else {
            out.push(DiffLine {
                kind: DiffKind::Added,
                old_line: None,
                new_line: Some(new_ln),
                text: b[j].to_string(),
            });
            j += 1;
            new_ln += 1;
        }
    }

    while i < n {
        out.push(DiffLine {
            kind: DiffKind::Removed,
            old_line: Some(old_ln),
            new_line: None,
            text: a[i].to_string(),
        });
        i += 1;
        old_ln += 1;
    }

    while j < m {
        out.push(DiffLine {
            kind: DiffKind::Added,
            old_line: None,
            new_line: Some(new_ln),
            text: b[j].to_string(),
        });
        j += 1;
        new_ln += 1;
    }

    out
}

const CLIPBOARD_MACOS: &str = "pbcopy";
const CLIPBOARD_X11: &str = "xclip";
const CLIPBOARD_X11_ARG: &str = "-selection";
const CLIPBOARD_CLIPBOARD: &str = "clipboard";

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let (cmd, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        (CLIPBOARD_MACOS, &[])
    } else {
        (CLIPBOARD_X11, &[CLIPBOARD_X11_ARG, CLIPBOARD_CLIPBOARD])
    };

    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Clipboard tool '{cmd}' unavailable: {e}"))?;

    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("Failed writing to clipboard: {e}"))?;
    }

    let status = child
        .wait()
        .map_err(|e| format!("Clipboard command failed: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Clipboard command exited with {status}"))
    }
}

pub const MSG_ERROR_COPIED: &str = "已复制报错信息到剪贴板";
pub const MSG_ERROR_COPY_FAILED_PREFIX: &str = "复制报错信息失败：";

/// Copy an error message to the clipboard and report the outcome via `Action::Notify`.
pub fn copy_error_to_clipboard(text: &str, tx: &mpsc::UnboundedSender<Action>) {
    let notify = match copy_to_clipboard(text) {
        Ok(()) => Action::Notify {
            message: MSG_ERROR_COPIED.to_string(),
            is_error: false,
        },
        Err(err) => Action::Notify {
            message: format!("{MSG_ERROR_COPY_FAILED_PREFIX}{err}"),
            is_error: true,
        },
    };
    let _ = tx.send(notify);
}

pub fn extract_json_path(json_text: &str, path: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(json_text).map_err(|e| format!("Response is not valid JSON: {e}"))?;
    let mut cur = &val;
    for seg in path.split('.').filter(|s| !s.is_empty()) {
        if let Ok(idx) = seg.parse::<usize>()
            && let Some(arr_item) = cur.get(idx)
        {
            cur = arr_item;
            continue;
        }
        cur = cur
            .get(seg)
            .ok_or_else(|| format!("JSON path '{path}' not found (missing '{seg}')"))?;
    }

    Ok(match cur {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => "null".to_string(),
        other => other.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_format_and_minify() {
        let raw = r#"{"b":1,"a":[true,null]}"#;
        let pretty = format_json(raw).expect("valid json");
        assert!(pretty.contains('\n'));
        let mini = minify_json(&pretty).expect("valid json");
        assert_eq!(mini, r#"{"a":[true,null],"b":1}"#);
    }

    #[test]
    fn test_base64_roundtrip() {
        let orig = "hello xdeck!";
        let enc = base64_encode(orig, false);
        assert_eq!(base64_decode(&enc, false).unwrap(), orig);

        let url_enc = base64_encode("a+b/c=", true);
        assert_eq!(base64_decode(&url_enc, true).unwrap(), "a+b/c=");
    }

    #[test]
    fn test_line_diff() {
        let old = "line1\nline2\nline3";
        let new = "line1\nline2_mod\nline3\nline4";
        let diff = compute_line_diff(old, new);
        let added = diff.iter().filter(|d| d.kind == DiffKind::Added).count();
        let removed = diff.iter().filter(|d| d.kind == DiffKind::Removed).count();
        assert_eq!(added, 2);
        assert_eq!(removed, 1);
    }

    #[test]
    fn test_jwt_decode() {
        // {"alg":"HS256","typ":"JWT"} . {"sub":"123","exp":4102444800} . sig
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(r#"{"sub":"123","exp":4102444800}"#);
        let token = format!("{header}.{payload}.mysig");

        let decoded = decode_jwt(&token).expect("valid jwt");
        assert!(decoded.header_pretty.contains("HS256"));
        assert!(decoded.payload_pretty.contains("\"123\""));
        assert_eq!(decoded.signature, "mysig");
        assert_eq!(decoded.exp_status.as_ref().map(|x| x.1), Some(false));
    }

    #[test]
    fn test_parse_lsof_output() {
        let sample = "\
COMMAND     PID   USER   FD   TYPE             DEVICE SIZE/OFF NODE NAME
node      12345 jasper   22u  IPv4 0x1234567890abcdef      0t0  TCP *:3000 (LISTEN)
python3   67890 jasper    3u  IPv6 0xabcdef1234567890      0t0  TCP [::1]:8080 (LISTEN)
";
        let procs = parse_lsof_output(sample);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[0].command, "node");
        assert_eq!(procs[0].pid, "12345");
        assert_eq!(procs[0].address, "*:3000 (LISTEN)");
        assert_eq!(procs[1].pid, "67890");
    }
}
