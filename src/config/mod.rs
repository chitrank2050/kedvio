//! Client config file helpers (format-preserving JSON/TOML read/write).

/// Verified, drift-preserving embedded configuration compaction.
pub(crate) mod compaction;
pub mod hooks;
pub mod json;
/// Scoped MCP document operations preserving JSONC/TOML syntax.
pub mod mcp;
pub mod toml;

/// Atomically replaces a file using a synced temporary file in the same directory.
///
/// Existing symlinks are followed and existing target permissions are retained.
/// New files are private on Unix. Failed writes leave the destination intact and
/// remove the temporary file. Ones that a killed process left behind are removed a day later.
///
/// # Errors
/// Returns an I/O error if resolving, creating, syncing, or replacing the file fails.
pub fn atomic_write(path: &std::path::Path, content: &[u8]) -> std::io::Result<()> {
    atomic_write_before_rename(path, content, || {})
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
    before_rename: impl FnOnce(),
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
        before_rename();
        std::fs::rename(&temporary, &destination)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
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
