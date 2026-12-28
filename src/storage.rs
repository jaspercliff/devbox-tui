use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Canonicalize a workspace path when possible, otherwise keep it as-is so
/// state keys stay stable across `~` expansion and symlinked parents.
pub fn canonical_root(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

const STATE_DIR_NAME: &str = ".xdeck";
const LEGACY_STATE_DIR_NAME: &str = ".devbox-tui";

/// Directory holding all persisted module state (`~/.xdeck`).
///
/// Existing `~/.devbox-tui` data from the old project name is migrated once on
/// first launch so upgrades keep todos, HTTP workspaces and session state.
pub fn state_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| state_dir_in(Path::new(&home)))
}

fn state_dir_in(home: &Path) -> PathBuf {
    let dir = home.join(STATE_DIR_NAME);
    let legacy = home.join(LEGACY_STATE_DIR_NAME);
    if !dir.exists() && legacy.is_dir() {
        if fs::rename(&legacy, &dir).is_err() {
            copy_dir_missing(&legacy, &dir);
        }
    }
    dir
}

fn copy_dir_missing(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_missing(&from, &to);
        } else if !to.exists() {
            let _ = fs::copy(&from, &to);
        }
    }
}

#[cfg(test)]
mod state_dir_tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "xdeck_state_migration_{tag}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_legacy_state_dir_migrates_to_xdeck() {
        let home = temp_home("migrate");
        let legacy = home.join(LEGACY_STATE_DIR_NAME);
        fs::create_dir_all(legacy.join("nested")).unwrap();
        fs::write(legacy.join("todos.json"), "{}").unwrap();
        fs::write(legacy.join("nested/file.txt"), "data").unwrap();

        let resolved = state_dir_in(&home);
        assert_eq!(resolved, home.join(STATE_DIR_NAME));
        assert_eq!(
            fs::read_to_string(resolved.join("todos.json")).unwrap(),
            "{}"
        );
        assert_eq!(
            fs::read_to_string(resolved.join("nested/file.txt")).unwrap(),
            "data"
        );
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn test_existing_xdeck_dir_is_not_overwritten() {
        let home = temp_home("existing");
        fs::create_dir_all(home.join(STATE_DIR_NAME)).unwrap();
        fs::write(home.join(STATE_DIR_NAME).join("todos.json"), "new").unwrap();
        fs::create_dir_all(home.join(LEGACY_STATE_DIR_NAME)).unwrap();
        fs::write(home.join(LEGACY_STATE_DIR_NAME).join("todos.json"), "old").unwrap();

        let resolved = state_dir_in(&home);
        assert_eq!(
            fs::read_to_string(resolved.join("todos.json")).unwrap(),
            "new"
        );
        assert!(home.join(LEGACY_STATE_DIR_NAME).exists());
        let _ = fs::remove_dir_all(&home);
    }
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
