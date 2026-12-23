//! Content-addressed local artifact store for reversible breadcrumb retrieval.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::core::error::KedvioError;
use crate::download::checksum::sha256_bytes;

/// Metadata associated with a stored output artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactMetadata {
    /// Full SHA-256 hash of the artifact content.
    pub id: String,
    /// Byte length of the raw content.
    pub byte_count: usize,
    /// Total line count of the raw content.
    pub line_count: usize,
    /// RFC 3339 UTC timestamp when the artifact was stored.
    pub created_at: String,
    /// Generating client identifier (e.g. `claude`, `opencode`), if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// Source tool or command (e.g. `cargo build`, `npm test`), if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

impl ArtifactMetadata {
    /// Returns the short (12-character) prefix of the artifact ID.
    pub fn short_id(&self) -> &str {
        if self.id.len() >= 12 {
            &self.id[..12]
        } else {
            &self.id
        }
    }
}

/// Default artifact retention duration (7 days).
pub const DEFAULT_MAX_RETENTION_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// Default artifact storage quota (50 MB).
pub const DEFAULT_MAX_STORAGE_BYTES: u64 = 50 * 1024 * 1024;

/// Result of an artifact cleanup and pruning operation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruneResult {
    /// Number of pruned artifact entries removed.
    pub removed_count: usize,
    /// Total bytes reclaimed by removing artifact files.
    pub bytes_reclaimed: u64,
}

/// Summary statistics for the artifact store.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactStats {
    /// Number of stored artifacts.
    pub count: usize,
    /// Total bytes occupied by log and metadata files.
    pub total_bytes: u64,
    /// Number of artifacts older than the specified retention age.
    pub old_count: usize,
}

/// Content-addressed local artifact store.
pub struct ArtifactStore {
    dir: PathBuf,
}

impl ArtifactStore {
    /// Creates a new artifact store backed by the specified directory.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Returns the base directory for artifacts.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Stores raw content in the artifact store with strict permissions (`0o600`).
    ///
    /// Content is written to `<id>.log` and its metadata envelope is written to `<id>.meta.json`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if file creation, serialization, or atomic swap fails.
    pub fn store(
        &self,
        content: &str,
        client: Option<&str>,
        command: Option<&str>,
    ) -> Result<ArtifactMetadata, KedvioError> {
        let content_bytes = content.as_bytes();
        let id = sha256_bytes(content_bytes);
        let byte_count = content_bytes.len();
        let line_count = content.lines().count();
        let created_at = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(|e| KedvioError::Other(format!("failed to format timestamp: {e}")))?;

        let meta = ArtifactMetadata {
            id: id.clone(),
            byte_count,
            line_count,
            created_at,
            client: client.map(ToString::to_string),
            command: command.map(ToString::to_string),
        };

        let log_path = self.log_path(&id);
        let meta_path = self.meta_path(&id);

        write_atomic_private(&log_path, content_bytes)?;

        let meta_json = serde_json::to_vec_pretty(&meta).map_err(|e| {
            KedvioError::Other(format!("failed to serialize artifact metadata: {e}"))
        })?;
        write_atomic_private(&meta_path, &meta_json)?;

        Ok(meta)
    }

    /// Resolves an exact or prefix ID to its canonical artifact ID.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if no artifact matches or if multiple artifacts match the prefix.
    pub fn resolve_id(&self, id_or_prefix: &str) -> Result<String, KedvioError> {
        let clean = id_or_prefix.trim().to_lowercase();
        if clean.is_empty() {
            return Err(KedvioError::Other("artifact ID cannot be empty".into()));
        }
        // IDs are content hashes. Anything else could be a path that leaves the store.
        if !clean.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(KedvioError::Other(format!(
                "artifact '{id_or_prefix}' not found (IDs contain only 0-9 and a-f)"
            )));
        }

        let direct_log = self.log_path(&clean);
        if direct_log.exists() {
            return Ok(clean);
        }

        if !self.dir.exists() {
            return Err(KedvioError::Other(format!(
                "artifact '{id_or_prefix}' not found (artifact directory does not exist)"
            )));
        }

        let mut matches = Vec::new();
        let entries = fs::read_dir(&self.dir)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("log") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if stem.starts_with(&clean) {
                        matches.push(stem.to_string());
                    }
                }
            }
        }

        match matches.len() {
            0 => Err(KedvioError::Other(format!(
                "artifact '{id_or_prefix}' not found"
            ))),
            1 => {
                let first = matches
                    .into_iter()
                    .next()
                    .ok_or_else(|| KedvioError::Other("unexpected empty match set".into()))?;
                Ok(first)
            }
            count => Err(KedvioError::Other(format!(
                "ambiguous artifact prefix '{id_or_prefix}' matches {count} artifacts"
            ))),
        }
    }

    /// Loads artifact raw content by exact ID or unique prefix.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if resolution fails or the log file cannot be read.
    pub fn load_content(&self, id_or_prefix: &str) -> Result<String, KedvioError> {
        let canonical_id = self.resolve_id(id_or_prefix)?;
        let log_path = self.log_path(&canonical_id);
        fs::read_to_string(&log_path).map_err(|e| {
            KedvioError::Other(format!("failed to read artifact '{canonical_id}': {e}"))
        })
    }

    /// Loads artifact metadata by exact ID or unique prefix.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if resolution fails or the metadata cannot be read.
    pub fn load_metadata(&self, id_or_prefix: &str) -> Result<ArtifactMetadata, KedvioError> {
        let canonical_id = self.resolve_id(id_or_prefix)?;
        let meta_path = self.meta_path(&canonical_id);
        let raw = fs::read_to_string(&meta_path).map_err(|e| {
            KedvioError::Other(format!(
                "failed to read artifact metadata for '{canonical_id}': {e}"
            ))
        })?;
        serde_json::from_str(&raw).map_err(|e| {
            KedvioError::Other(format!(
                "corrupted artifact metadata for '{canonical_id}': {e}"
            ))
        })
    }

    /// Lists all stored artifacts sorted by creation timestamp descending.
    ///
    /// Corrupt metadata files are skipped gracefully.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if reading the directory fails.
    pub fn list(&self) -> Result<Vec<ArtifactMetadata>, KedvioError> {
        if !self.dir.exists() {
            return Ok(Vec::new());
        }

        let mut results = Vec::new();
        let entries = fs::read_dir(&self.dir)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.to_string_lossy().ends_with(".meta.json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(meta) = serde_json::from_str::<ArtifactMetadata>(&raw) {
                        results.push(meta);
                    }
                }
            }
        }

        results.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(results)
    }

    /// Prunes artifacts that are older than `max_age` or when total size exceeds `max_total_bytes`.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if directory inspection or file removal fails.
    pub fn prune(
        &self,
        max_age: Option<Duration>,
        max_total_bytes: Option<u64>,
    ) -> Result<PruneResult, KedvioError> {
        if !self.dir.exists() {
            return Ok(PruneResult::default());
        }

        let mut entries_with_times: Vec<(String, SystemTime, u64)> = Vec::new();
        let mut total_size: u64 = 0;

        let entries = fs::read_dir(&self.dir)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("log") {
                if let Some(id) = path.file_stem().and_then(|s| s.to_str()) {
                    let meta = entry.metadata()?;
                    let modified = meta.modified().unwrap_or_else(|_| SystemTime::now());
                    let log_size = meta.len();
                    let meta_size = fs::metadata(self.meta_path(id))
                        .map(|m| m.len())
                        .unwrap_or(0);
                    let item_size = log_size + meta_size;
                    total_size += item_size;
                    entries_with_times.push((id.to_string(), modified, item_size));
                }
            }
        }

        let now = SystemTime::now();
        let mut to_remove: Vec<(String, u64)> = Vec::new();

        if let Some(max_age_dur) = max_age {
            entries_with_times.retain(|(id, modified, size)| {
                if let Ok(age) = now.duration_since(*modified) {
                    if age > max_age_dur {
                        to_remove.push((id.clone(), *size));
                        return false;
                    }
                }
                true
            });
        }

        entries_with_times.sort_by_key(|a| a.1);

        if let Some(max_bytes) = max_total_bytes {
            let mut current_total = total_size
                - to_remove
                    .iter()
                    .map(|(_, s)| *s)
                    .fold(0u64, |acc, x| acc.saturating_add(x));

            for (id, _, size) in entries_with_times {
                if current_total <= max_bytes {
                    break;
                }
                current_total = current_total.saturating_sub(size);
                to_remove.push((id, size));
            }
        }

        let mut result = PruneResult::default();
        for (id, size) in to_remove {
            let log_path = self.log_path(&id);
            let meta_path = self.meta_path(&id);
            let _ = fs::remove_file(log_path);
            let _ = fs::remove_file(meta_path);
            result.removed_count += 1;
            result.bytes_reclaimed += size;
        }

        Ok(result)
    }

    /// Computes summary statistics for stored artifacts.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if reading the directory fails.
    pub fn stats(&self, stale_age: Duration) -> Result<ArtifactStats, KedvioError> {
        if !self.dir.exists() {
            return Ok(ArtifactStats::default());
        }

        let now = SystemTime::now();
        let mut count = 0;
        let mut total_bytes = 0;
        let mut old_count = 0;

        let entries = fs::read_dir(&self.dir)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("log") {
                count += 1;
                if let Ok(meta) = entry.metadata() {
                    let log_size = meta.len();
                    total_bytes += log_size;
                    if let Ok(modified) = meta.modified() {
                        if let Ok(age) = now.duration_since(modified) {
                            if age > stale_age {
                                old_count += 1;
                            }
                        }
                    }
                }
                if let Some(id) = path.file_stem().and_then(|s| s.to_str()) {
                    if let Ok(meta) = fs::metadata(self.meta_path(id)) {
                        total_bytes += meta.len();
                    }
                }
            }
        }

        Ok(ArtifactStats {
            count,
            total_bytes,
            old_count,
        })
    }

    /// Prunes artifacts using default retention limits (7 days and 50 MB).
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if pruning operations fail.
    pub fn prune_default(&self) -> Result<PruneResult, KedvioError> {
        self.prune(
            Some(DEFAULT_MAX_RETENTION_AGE),
            Some(DEFAULT_MAX_STORAGE_BYTES),
        )
    }

    /// Returns the filesystem path to an artifact's `.log` file.
    pub fn log_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.log"))
    }

    /// Returns the filesystem path to an artifact's `.meta.json` file.
    pub fn meta_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.meta.json"))
    }
}

fn write_atomic_private(path: &Path, content: &[u8]) -> Result<(), KedvioError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = path.with_extension(format!("tmp.{}", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp_path)?;
    file.write_all(content)?;
    file.sync_data()?;
    drop(file);
    fs::rename(&tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_store_and_load_by_full_id_and_prefix() -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));

        let content =
            "error[E0308]: mismatched types\n  --> src/main.rs:10:5\nexpected `()`, found `i32`";
        let meta = store.store(content, Some("claude"), Some("cargo check"))?;

        assert_eq!(meta.byte_count, content.len());
        assert_eq!(meta.line_count, 3);
        assert_eq!(meta.client.as_deref(), Some("claude"));
        assert_eq!(meta.command.as_deref(), Some("cargo check"));

        let loaded_full = store.load_content(&meta.id)?;
        assert_eq!(loaded_full, content);

        let short_id = meta.short_id();
        assert_eq!(short_id.len(), 12);
        let loaded_short = store.load_content(short_id)?;
        assert_eq!(loaded_short, content);

        let loaded_meta = store.load_metadata(short_id)?;
        assert_eq!(loaded_meta.id, meta.id);
        Ok(())
    }

    #[test]
    fn test_prune_by_age_and_size() -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));

        store.store("first artifact content", None, None)?;
        store.store("second artifact content", None, None)?;

        let list_before = store.list()?;
        assert_eq!(list_before.len(), 2);

        // Pruning with max_total_bytes smaller than both items
        let prune_result = store.prune(None, Some(10))?;
        assert!(prune_result.removed_count >= 1);
        assert!(prune_result.bytes_reclaimed > 0);

        let list_after = store.list()?;
        assert!(list_after.len() < 2);
        Ok(())
    }

    #[test]
    fn test_nonexistent_artifact_returns_error() -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));

        let err = match store.load_content("nonexistent") {
            Ok(_) => return Err("expected error for nonexistent artifact".into()),
            Err(e) => e,
        };
        assert!(err.to_string().contains("not found"));
        Ok(())
    }

    #[test]
    fn test_artifact_stats_and_default_pruning() -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));

        let stats_empty = store.stats(Duration::from_secs(3600))?;
        assert_eq!(stats_empty.count, 0);
        assert_eq!(stats_empty.total_bytes, 0);
        assert_eq!(stats_empty.old_count, 0);

        store.store("sample log content", Some("test-client"), None)?;
        let stats_one = store.stats(Duration::from_secs(3600))?;
        assert_eq!(stats_one.count, 1);
        assert!(stats_one.total_bytes > 0);
        assert_eq!(stats_one.old_count, 0);

        let prune_res = store.prune_default()?;
        assert_eq!(prune_res.removed_count, 0);
        Ok(())
    }
}
