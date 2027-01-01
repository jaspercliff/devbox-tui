use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Canonicalize a workspace path when possible, otherwise keep it as-is so
/// state keys stay stable across `~` expansion and symlinked parents.
pub fn canonical_root(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

const STATE_DIR_NAME: &str = ".xdeck";
const LEGACY_STATE_DIR_NAME: &str = ".devbox-tui";
const INSTANCE_LOCK_FILE: &str = ".lock";
static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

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
    if !dir.exists() && legacy.is_dir() && fs::rename(&legacy, &dir).is_err() {
        copy_dir_missing(&legacy, &dir);
    }
    dir
}

fn copy_dir_missing(src: &Path, dst: &Path) {
    let _ = create_private_dir(dst);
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

fn create_private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Write `bytes` to `path` atomically: write a unique sibling temp file, fsync
/// it, then rename it over the destination so a crash mid-write never
/// truncates the existing file. New files are created user-private (0600).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        create_private_dir(parent)?;
    }
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("state");
    let nonce = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce));

    let result = (|| -> io::Result<()> {
        let mut file = create_private_file(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        #[cfg(not(windows))]
        fs::rename(&tmp, path)?;
        // Windows refuses to rename over an existing file.
        #[cfg(windows)]
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path)?;
        }
        // Make the rename durable as well.
        if let Some(parent) = path.parent()
            && let Ok(dir) = File::open(parent)
        {
            let _ = dir.sync_all();
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Exclusive advisory lock held for the lifetime of the process, preventing two
/// TUI instances from overwriting each other's state files.
pub struct InstanceLock {
    _file: File,
}

impl InstanceLock {
    /// Acquire the lock for the current user's state directory.
    ///
    /// Returns `ErrorKind::WouldBlock` when another xdeck instance already
    /// holds the lock.
    pub fn acquire() -> io::Result<Self> {
        let dir = state_dir().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "HOME is not set; cannot locate state directory",
            )
        })?;
        Self::acquire_in(&dir)
    }

    fn acquire_in(dir: &Path) -> io::Result<Self> {
        create_private_dir(dir)?;
        let path = dir.join(INSTANCE_LOCK_FILE);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)?;
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            // SAFETY: `flock` only reads the valid file descriptor owned by
            // `file`; the lock is released automatically when `file` closes.
            let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self { _file: file })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("xdeck_state_test_{tag}_{}", std::process::id()));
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

    #[test]
    fn test_write_atomic_replaces_and_cleans_temp_files() {
        let dir = temp_home("atomic");
        let path = dir.join("nested/state.json");
        write_atomic(&path, b"first").unwrap();
        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second");

        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp files leaked: {leftovers:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn test_state_files_and_dirs_are_private() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_home("perms");
        let state = dir.join("state");
        let path = state.join("todos.json");
        write_atomic(&path, b"{}").unwrap();
        let file_mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        let dir_mode = fs::metadata(&state).unwrap().permissions().mode() & 0o777;
        assert_eq!(file_mode, 0o600);
        assert_eq!(dir_mode, 0o700);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_instance_lock_is_exclusive_and_released_on_drop() {
        let dir = temp_home("lock");
        let first = InstanceLock::acquire_in(&dir).unwrap();
        let err = match InstanceLock::acquire_in(&dir) {
            Ok(_) => panic!("second instance lock should fail"),
            Err(err) => err,
        };
        assert_eq!(err.kind(), io::ErrorKind::WouldBlock);
        drop(first);
        let second = InstanceLock::acquire_in(&dir).unwrap();
        drop(second);
        let _ = fs::remove_dir_all(&dir);
    }
}
