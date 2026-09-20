//! Staging area management and atomic file moves.

use std::path::{Path, PathBuf};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// Creates a per-operation staging subdirectory under the staging root.
///
/// # Errors
///
/// Returns [`KedvioError::Io`] if directory creation fails.
pub fn create_staging_dir(paths: &KedvioPaths, op: &str) -> Result<PathBuf, KedvioError> {
    let dir = paths.staging_root().join(op);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Atomically renames `src` to `dest`. Both must be on the same filesystem.
///
/// # Errors
///
/// Returns [`KedvioError::Io`] if the rename fails.
pub fn atomic_rename(src: &Path, dest: &Path) -> Result<(), KedvioError> {
    std::fs::rename(src, dest)?;
    Ok(())
}

/// Removes a staging directory and all its contents (best effort).
pub fn remove_staging_dir(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Cleans the entire staging root, removing any leftover in-flight work.
pub fn clean_staging(paths: &KedvioPaths) {
    let root = paths.staging_root();
    if !root.exists() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
}
