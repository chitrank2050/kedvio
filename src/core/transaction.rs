//! Transaction engine: plan, backup, execute, verify, commit or roll back.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::state::backup::BackupManager;
use crate::state::lock::StateLock;

/// Error raised when a transaction step fails.
#[derive(Debug, thiserror::Error)]
pub enum TransactionError {
    /// An I/O error occurred during backup/execute/verify.
    #[error("transaction I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// A verification step failed.
    #[error("verification failed: {0}")]
    Verify(String),
}

/// Outcome of a completed transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum TransactionResult {
    /// All steps succeeded and state was committed.
    Committed,
    /// A step failed; backups were restored and staging cleaned.
    RolledBack,
}

/// One file modification a transaction will perform.
#[derive(Debug, Clone)]
pub struct FileOp {
    /// Destination path to write (or delete).
    pub dest: PathBuf,
    /// Source file to copy into `dest` for a write op; `None` for delete.
    pub source: Option<PathBuf>,
}

impl FileOp {
    /// Copy `source` over `dest`.
    #[must_use]
    pub fn write(dest: PathBuf, source: PathBuf) -> Self {
        Self {
            dest,
            source: Some(source),
        }
    }

    /// Remove `dest` (no-op if absent).
    #[must_use]
    pub fn delete(dest: PathBuf) -> Self {
        Self { dest, source: None }
    }
}

/// A prepared transaction over the kedvio state directories.
pub struct Transaction<'lock> {
    paths: crate::core::paths::KedvioPaths,
    _lock: &'lock StateLock,
    backups: BackupManager,
    ops: Vec<FileOp>,
    backup_map: Vec<(PathBuf, PathBuf)>,
}

impl<'lock> Transaction<'lock> {
    /// Begins a transaction under an already-held exclusive lock.
    pub fn begin(
        paths: crate::core::paths::KedvioPaths,
        lock: &'lock StateLock,
    ) -> Result<Self, TransactionError> {
        paths.ensure_dirs()?;
        let backups_dir = paths.backups.clone();
        Ok(Self {
            paths,
            _lock: lock,
            backups: BackupManager::new(backups_dir),
            ops: Vec::new(),
            backup_map: Vec::new(),
        })
    }

    /// Stages a file modification in the plan.
    #[must_use]
    pub fn plan(mut self, op: FileOp) -> Self {
        self.ops.push(op);
        self
    }

    /// Runs the full transaction lifecycle.
    ///
    /// 1. Backup: copy every existing file we plan to overwrite.
    /// 2. Execute: apply each op.
    /// 3. Verify: confirm every destination matches its source (or is gone).
    /// 4. Commit or rollback + staging cleanup.
    pub fn run(mut self) -> TransactionResult {
        let backup_step = self.backup_phase();
        let exec_step = backup_step.and_then(|_| self.execute_phase());
        match exec_step {
            Ok(()) => {
                if let Err(e) = self.verify_phase() {
                    tracing::warn!("verification failed, rolling back: {e}");
                    self.rollback();
                    TransactionResult::RolledBack
                } else {
                    self.commit();
                    TransactionResult::Committed
                }
            }
            Err(_) => {
                self.rollback();
                TransactionResult::RolledBack
            }
        }
    }

    fn backup_phase(&mut self) -> Result<(), TransactionError> {
        for op in &self.ops {
            if op.dest.exists() {
                let backup_path = self.backups.backup(&op.dest)?.unwrap_or_default();
                self.backup_map.push((backup_path, op.dest.clone()));
            } else if op.source.is_some() {
                // No prior file: sentinel (empty path) means "delete on rollback".
                self.backup_map.push((PathBuf::new(), op.dest.clone()));
            }
        }
        Ok(())
    }

    fn execute_phase(&mut self) -> Result<(), TransactionError> {
        for op in &self.ops {
            match &op.source {
                Some(source) => {
                    if let Some(parent) = op.dest.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::copy(source, &op.dest)?;
                }
                None => {
                    if op.dest.exists() {
                        std::fs::remove_file(&op.dest)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn verify_phase(&self) -> Result<(), TransactionError> {
        for op in &self.ops {
            match &op.source {
                Some(source) => {
                    if !op.dest.exists() {
                        return Err(TransactionError::Verify(format!(
                            "missing after write: {}",
                            op.dest.display()
                        )));
                    }
                    let src = std::fs::read(source)
                        .map_err(|e| TransactionError::Verify(e.to_string()))?;
                    let dst = std::fs::read(&op.dest)
                        .map_err(|e| TransactionError::Verify(e.to_string()))?;
                    if src != dst {
                        return Err(TransactionError::Verify(format!(
                            "content mismatch: {}",
                            op.dest.display()
                        )));
                    }
                }
                None => {
                    if op.dest.exists() {
                        return Err(TransactionError::Verify(format!(
                            "still exists after delete: {}",
                            op.dest.display()
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    fn commit(&mut self) {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = self.paths.backups.join(format!("committed-{stamp}"));
        let created = std::fs::create_dir_all(&dir).is_ok();
        if !created {
            tracing::warn!("could not create commit dir, leaving backups in place");
        } else {
            self.backup_map.retain(|(backup, _)| {
                if backup.as_os_str().is_empty() {
                    return false;
                }
                let moved = std::fs::rename(
                    backup,
                    dir.join(
                        backup
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "file".into()),
                    ),
                )
                .is_ok();
                !moved
            });
        }
        self.clean_staging();
    }

    fn rollback(&mut self) {
        for (backup, dest) in self.backup_map.iter().rev() {
            if backup.as_os_str().is_empty() {
                // Sentinel: original state was "no file".
                let _ = std::fs::remove_file(dest);
            } else {
                let _ = self.backups.restore(backup, dest);
            }
        }
        self.clean_staging();
    }

    fn clean_staging(&self) {
        let _ = std::fs::remove_dir_all(&self.paths.staging);
        let _ = std::fs::create_dir_all(&self.paths.staging);
    }
}

/// Releases the lock and reports a human-readable outcome.
pub fn finish(result: TransactionResult) -> &'static str {
    match result {
        TransactionResult::Committed => "committed",
        TransactionResult::RolledBack => "rolled back",
    }
}
