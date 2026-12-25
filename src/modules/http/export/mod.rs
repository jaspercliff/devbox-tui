use std::fs;

use serde_json::Value;

use crate::modules::http::client::{
    AuthConfig, BodyType, FormField, HttpEnvironment, HttpMethod, HttpRequestSpec, KeyValuePair,
    sanitize_folder_segment,
};

mod curl_import;
mod import;
mod render;
#[cfg(test)]
mod tests;

pub use curl_import::*;
pub use import::*;
#[cfg(test)]
use import::{bundle_from_requests, import_zip};
pub use render::*;

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let (cmd, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("pbcopy", &[])
    } else {
        ("xclip", &["-selection", "clipboard"])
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
