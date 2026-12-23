//! Process-exclusive lock over the kedvio root directory.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(any(unix, test))]
use fs2::FileExt;

/// Exclusive file lock ensuring only one kedvio process mutates state at a time.
pub struct StateLock {
    file: File,
    path: PathBuf,
}

impl StateLock {
    /// Attempts to acquire the exclusive lock at `path` without blocking.
    ///
    /// Creates the parent directory and lock file if needed. Fails with a
    /// [`std::io::ErrorKind::WouldBlock`] error if another process holds it.
    pub fn acquire(path: &Path) -> Result<Self, io::Error> {
        Self::acquire_open_file(Self::open(path)?, path.to_path_buf())
    }

    /// Opens the lock file at `path`, creating it and its parent directory if needed.
    pub(crate) fn open(path: &Path) -> io::Result<File> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(path)
    }

    /// Waits up to `limit` for the exclusive lock on `file`.
    ///
    /// The system queues a blocked request, so it is served as soon as the holder lets go.
    /// Retrying on a timer would miss a holder that takes the lock again straight away.
    /// Fails with [`std::io::ErrorKind::TimedOut`] when the limit passes.
    pub(crate) fn wait_open_file(
        file: File,
        path: PathBuf,
        limit: std::time::Duration,
    ) -> io::Result<Self> {
        #[cfg(unix)]
        {
            if file.try_lock_exclusive().is_ok() {
                return Ok(Self { file, path });
            }
            let (sender, receiver) = std::sync::mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("kedvio-lock".into())
                .spawn(move || {
                    let result = file.lock_exclusive().map(|()| Self { file, path });
                    // After the limit nobody receives this, which drops and so releases the lock.
                    let _ = sender.send(result);
                })?;
            receiver.recv_timeout(limit).unwrap_or_else(|_| {
                Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "lock acquisition timed out",
                ))
            })
        }
        #[cfg(not(unix))]
        {
            let _ = limit;
            Ok(Self { file, path })
        }
    }

    /// Locks an already verified descriptor supplied by owned state storage.
    pub(crate) fn acquire_open_file(file: File, path: PathBuf) -> io::Result<Self> {
        #[cfg(unix)]
        file.try_lock_exclusive()
            .map_err(|_| io::Error::new(io::ErrorKind::WouldBlock, "kedvio is already running"))?;
        Ok(Self { file, path })
    }

    /// Returns the lock file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Releases the lock explicitly. Also released on drop.
    pub fn release(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        return FileExt::unlock(&self.file);
        #[cfg(not(unix))]
        Ok(())
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = FileExt::unlock(&self.file);
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_wait_that_gave_up_does_not_keep_the_lock() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("state.lock");
        let wait = |limit| {
            StateLock::wait_open_file(
                StateLock::open(&path).unwrap(),
                path.clone(),
                Duration::from_millis(limit),
            )
        };
        let held = StateLock::acquire(&path).unwrap();
        let error = wait(20).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        drop(held);
        // The abandoned request may be served first, and must then let go.
        for _ in 0..3 {
            drop(wait(10_000).unwrap());
        }
    }
}
