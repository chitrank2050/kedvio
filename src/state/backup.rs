//! Pre-install backups of client config files for rollback.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Manages timestamped backups of files kedvio is about to modify.
pub struct BackupManager {
    dir: PathBuf,
}

impl BackupManager {
    /// Creates a backup manager rooted at `dir` (the kedvio backups directory).
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Copies `file` into a timestamped backup and returns the backup path.
    /// Returns `Ok(None)` if the file does not exist (nothing to back up).
    pub fn backup(&self, file: &Path) -> Result<Option<PathBuf>, std::io::Error> {
        if !file.exists() {
            return Ok(None);
        }
        crate::core::paths::create_private_dir(&self.dir)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "config".to_string());
        let dest = self.dir.join(format!("{name}.backup.{now}"));
        std::fs::copy(file, &dest)?;
        Ok(Some(dest))
    }

    /// Restores `backup` over `dest`. If the backup is just `dest` (no file
    /// existed before), the original state was "no file".
    pub fn restore(&self, backup: &Path, dest: &Path) -> Result<(), std::io::Error> {
        if backup == dest || !backup.exists() {
            return Ok(());
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(backup, dest).map(|_| ())
    }
}
