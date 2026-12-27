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
/// remove the temporary file.
///
/// # Errors
/// Returns an I/O error if resolving, creating, syncing, or replacing the file fails.
pub fn atomic_write(path: &std::path::Path, content: &[u8]) -> std::io::Result<()> {
    atomic_write_before_rename(path, content, || {})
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
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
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
