//! Client config file helpers (format-preserving JSON/TOML read/write).

/// Verified, drift-preserving embedded configuration compaction.
pub(crate) mod compaction;
pub mod hooks;
pub mod json;
/// Scoped MCP document operations preserving JSONC/TOML syntax.
pub mod mcp;
pub mod toml;

use crate::core::error::KedvioError;

/// Atomically replaces a file using a synced temporary file in the same directory.
///
/// Existing symlinks are followed and existing target permissions are retained.
/// New files are private on Unix. Failed writes leave the destination intact and
/// remove the temporary file. Ones that a killed process left behind are removed a day later.
///
/// # Errors
/// Returns an I/O error if resolving, creating, syncing, or replacing the file fails.
pub fn atomic_write(path: &std::path::Path, content: &[u8]) -> std::io::Result<()> {
    atomic_write_before_rename(path, content, || Ok(()))
}

/// The bytes of the file at `path`, or `None` if there is no file.
pub(crate) fn contents(path: &std::path::Path) -> std::io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Backs up the user's settings file at `path` and replaces it with `content`, unless it no longer
/// holds `before`, the bytes the change was made from.
///
/// # Errors
/// Returns [`KedvioError::ConfigRace`] if another program changed the file in the meantime, and an
/// I/O error if copying or replacing it fails.
pub(crate) fn replace(
    client: &str,
    path: &std::path::Path,
    before: Option<&[u8]>,
    content: &[u8],
    backup: &std::path::Path,
) -> Result<(), KedvioError> {
    back_up(path, backup)?;
    if !replace_unchanged(path, before, content)? {
        return Err(KedvioError::ConfigRace {
            client: client.into(),
        });
    }
    Ok(())
}

/// Atomically replaces the file at `path`, unless it no longer holds `before`. Returns whether it
/// did. A save that lands at the last moment is put back.
pub(crate) fn replace_unchanged(
    path: &std::path::Path,
    before: Option<&[u8]>,
    content: &[u8],
) -> std::io::Result<bool> {
    let mut done = false;
    write_through(path, content, |temporary, destination| {
        if contents(destination)?.as_deref() == before {
            done = swap_unchanged(temporary, destination, before, content)?;
        }
        Ok(())
    })?;
    Ok(done)
}

/// Exchanges the two files, so the one that was really replaced can be compared, and exchanges them
/// back if it isn't `before`. Checking first and renaming then would lose a save in between.
///
/// A replaced file is deleted only when it is `before`, or a save that a later one followed.
#[cfg(unix)]
fn swap_unchanged(
    temporary: &std::path::Path,
    destination: &std::path::Path,
    before: Option<&[u8]>,
    content: &[u8],
) -> std::io::Result<bool> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    let Some(before) = before else {
        return match renameat_with(CWD, temporary, CWD, destination, RenameFlags::NOREPLACE) {
            Ok(()) => Ok(true),
            Err(Errno::EXIST) => Ok(false),
            // Not every file system can do this.
            Err(Errno::NOTSUP | Errno::INVAL | Errno::NOSYS) => {
                std::fs::rename(temporary, destination).map(|()| true)
            }
            Err(error) => Err(error.into()),
        };
    };
    // Under this name a file is never swept up as an abandoned one: it may be the user's.
    let mut name = destination.file_name().unwrap_or_default().to_os_string();
    name.push(".kedvio-replaced");
    if let Some(unique) = temporary.file_name().and_then(|name| name.to_str()) {
        name.push(unique.trim_start_matches(".kedvio-write"));
    }
    let held = destination.with_file_name(name);
    std::fs::rename(temporary, &held)?;
    let exchange = || renameat_with(CWD, &held, CWD, destination, RenameFlags::EXCHANGE);
    match exchange() {
        Ok(()) => {}
        Err(Errno::NOTSUP | Errno::INVAL | Errno::NOSYS) => {
            return std::fs::rename(&held, destination).map(|()| true);
        }
        Err(error) => {
            let _ = std::fs::remove_file(&held);
            // Deleted since it was read.
            return if error == Errno::NOENT {
                Ok(false)
            } else {
                Err(error.into())
            };
        }
    }
    let kept = |error: std::io::Error| {
        std::io::Error::new(
            error.kind(),
            format!(
                "{error}. A version of your file is kept in {}",
                held.display()
            ),
        )
    };
    let mut newest = std::fs::read(&held).map_err(kept)?;
    if newest == before {
        std::fs::remove_file(&held)?;
        return Ok(true);
    }
    // Another program saved in that moment. Its version goes back, and so does any later one.
    let mut superseded = content.to_vec();
    for _ in 0..8 {
        exchange().map_err(|error| kept(error.into()))?;
        let replaced = std::fs::read(&held).map_err(kept)?;
        if replaced == superseded {
            std::fs::remove_file(&held)?;
            return Ok(false);
        }
        superseded = std::mem::replace(&mut newest, replaced);
    }
    Err(kept(std::io::Error::other(format!(
        "{} keeps changing",
        destination.display()
    ))))
}

#[cfg(not(unix))]
fn swap_unchanged(
    temporary: &std::path::Path,
    destination: &std::path::Path,
    _: Option<&[u8]>,
    _: &[u8],
) -> std::io::Result<bool> {
    std::fs::rename(temporary, destination).map(|()| true)
}

/// Repeats `change`, which reads the settings afresh, while another program is changing them.
pub(crate) fn retry_on_race<T>(
    mut change: impl FnMut() -> Result<T, KedvioError>,
) -> Result<T, KedvioError> {
    for _ in 0..2 {
        match change() {
            Err(KedvioError::ConfigRace { .. }) => {}
            other => return other,
        }
    }
    change()
}

/// Copies the user's file at `path` to Kedvio's `backup` before a change. An old backup goes first,
/// so one that is a link is replaced, never followed.
pub(crate) fn back_up(path: &std::path::Path, backup: &std::path::Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let content = std::fs::read(path)?;
    match std::fs::remove_file(backup) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => atomic_write(backup, &content),
    }
}

fn atomic_write_before_rename(
    path: &std::path::Path,
    content: &[u8],
    before_rename: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    write_through(path, content, |temporary, destination| {
        before_rename()?;
        std::fs::rename(temporary, destination)
    })
}

/// Writes `content` to a synced temporary file, which `place` moves to the destination.
fn write_through(
    path: &std::path::Path,
    content: &[u8],
    place: impl FnOnce(&std::path::Path, &std::path::Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    let destination = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => std::fs::canonicalize(path)?,
        Ok(_) => path.to_path_buf(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => path.to_path_buf(),
        Err(error) => return Err(error),
    };
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;
    let permissions = match std::fs::metadata(&destination) {
        // Replacing the file would get around the protection.
        Ok(metadata) if metadata.permissions().readonly() => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("{} is read-only", destination.display()),
            ));
        }
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    remove_abandoned(parent, |name| {
        let (pid, sequence) = name.strip_prefix(".kedvio-write-")?.split_once('-')?;
        is_number(sequence).then_some(pid)
    });
    let (temporary, mut file) = loop {
        let temporary = parent.join(format!(
            ".kedvio-write-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let result = (|| {
        file.write_all(content)?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
        // Only a debug build can skip this, for tests that write thousands of files.
        if !cfg!(debug_assertions) || std::env::var_os("KEDVIO_TEST_SKIP_SYNC").is_none() {
            file.sync_all()?;
        }
        drop(file);
        place(&temporary, &destination)
    })();
    // Still there only if it wasn't put in place.
    let _ = std::fs::remove_file(&temporary);
    result
}

/// Removes temporary files in `dir` that a killed Kedvio left behind. `writer` returns the process
/// id in the name of such a file, and `None` for any other. A file goes only when it is a day old
/// and that process is gone, so one still being written stays. Failures are ignored: the files
/// only take up room.
pub(crate) fn remove_abandoned(dir: &std::path::Path, writer: impl Fn(&str) -> Option<&str>) {
    const DAY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let gone = name.to_str().and_then(&writer).is_some_and(process_is_gone);
        // Doesn't follow a link, so a link is never a file here.
        let old = gone
            && entry.metadata().is_ok_and(|metadata| {
                metadata.is_file()
                    && metadata
                        .modified()
                        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > DAY))
            });
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether `pid` is a plain process id that no process has now.
fn process_is_gone(pid: &str) -> bool {
    #[cfg(unix)]
    {
        is_number(pid)
            && pid
                .parse()
                .ok()
                .filter(|pid| *pid > 0)
                .and_then(rustix::process::Pid::from_raw)
                .is_some_and(|pid| {
                    rustix::process::test_kill_process(pid) == Err(rustix::io::Errno::SRCH)
                })
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::metrics::{MetricEvent, MetricsLedger};
    use std::time::{Duration, Instant};

    #[test]
    fn interrupted_writer_child() {
        let Some(root) = std::env::var_os("KEDVIO_INTERRUPTION_TEST_ROOT") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let path = root.join("metrics.json");
        let _lock = crate::state::lock::StateLock::acquire(&path.with_extension("lock")).unwrap();
        atomic_write_before_rename(&path, b"{\"schema_version\":1,\"events\":[]}", || {
            std::fs::write(root.join("ready"), b"ready").unwrap();
            loop {
                std::thread::sleep(Duration::from_millis(10));
            }
        })
        .unwrap();
    }

    #[test]
    fn a_change_made_since_the_file_was_read_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let (path, backup) = (dir.path().join("settings.json"), dir.path().join("backup"));
        std::fs::write(&path, "theirs").unwrap();
        let race = replace("claude", &path, Some(b"read earlier"), b"ours", &backup);
        assert!(matches!(race, Err(KedvioError::ConfigRace { .. })));
        let race = replace("claude", &path, None, b"ours", &backup);
        assert!(matches!(race, Err(KedvioError::ConfigRace { .. })));
        assert_eq!(std::fs::read(&path).unwrap(), b"theirs");

        let mut read = vec![b"read earlier".to_vec(), b"theirs".to_vec()].into_iter();
        retry_on_race(|| replace("claude", &path, read.next().as_deref(), b"ours", &backup))
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"ours");
        assert_eq!(std::fs::read(&backup).unwrap(), b"theirs");
    }

    #[cfg(unix)]
    #[test]
    fn a_save_between_the_check_and_the_exchange_is_put_back() {
        let dir = tempfile::tempdir().unwrap();
        let (ours, path) = (dir.path().join("ours"), dir.path().join("settings.json"));
        let reset = |theirs: Option<&str>| {
            std::fs::write(&ours, "ours").unwrap();
            let _ = std::fs::remove_file(&path);
            if let Some(theirs) = theirs {
                std::fs::write(&path, theirs).unwrap();
            }
        };
        let swap = |before: Option<&[u8]>| swap_unchanged(&ours, &path, before, b"ours").unwrap();
        let now = || std::fs::read_to_string(&path).unwrap();

        reset(Some("saved just now"));
        assert!(!swap(Some(b"read earlier")));
        assert_eq!(now(), "saved just now");
        reset(Some("saved just now"));
        assert!(!swap(None));
        assert_eq!(now(), "saved just now");
        reset(None);
        assert!(!swap(Some(b"read earlier")));
        assert!(!path.exists());
        reset(None);
        assert!(swap(None));
        assert_eq!(now(), "ours");
        reset(Some("read earlier"));
        assert!(swap(Some(b"read earlier")));
        assert_eq!(now(), "ours");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn killed_writer_preserves_committed_ledger_and_releases_lock() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("metrics.json");
        let observation = MetricEvent {
            timestamp: "2026-09-22T00:00:00Z".into(),
            client: "codex".into(),
            source: "rtk".into(),
            tool: None,
            command_category: None,
            input_bytes: 100,
            output_bytes: 40,
            measured_input_tokens: None,
            measured_output_tokens: None,
            failed_open: false,
            duration_ms: None,
            tool_failed: None,
        };
        MetricsLedger::record(&path, &path.with_extension("lock"), observation.clone()).unwrap();
        let original = std::fs::read(&path).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "config::tests::interrupted_writer_child"])
            .env("KEDVIO_INTERRUPTION_TEST_ROOT", dir.path())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let ready = dir.path().join("ready");
        while !ready.exists() && Instant::now() < deadline {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // Always terminate and reap the helper, including handshake failures.
        let reached_rename = ready.exists();
        let killed = child.kill();
        let status = child.wait().unwrap();
        assert!(reached_rename, "writer did not reach pre-rename boundary");
        killed.unwrap();
        assert!(!status.success());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
        MetricsLedger::record(&path, &path.with_extension("lock"), observation).unwrap();
        assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 2);
    }
}
