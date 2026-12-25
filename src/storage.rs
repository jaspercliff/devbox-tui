use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Directory holding all persisted module state (`~/.devbox-tui`).
pub fn state_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".devbox-tui"))
}

/// Write `bytes` to `path` atomically: write a sibling temp file first, then rename it
/// over the destination so a crash mid-write never truncates the existing file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("state");
    let tmp = path.with_file_name(format!(".{file_name}.tmp"));
    fs::write(&tmp, bytes)?;
    if fs::rename(&tmp, path).is_err() {
        // Some platforms refuse to rename over an existing file; retry after removing it.
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path)?;
    }
    Ok(())
}
