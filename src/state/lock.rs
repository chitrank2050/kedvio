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
        let file = options.open(path)?;
        Self::acquire_open_file(file, path.to_path_buf())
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
