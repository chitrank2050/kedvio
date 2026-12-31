//! Content-addressed local artifact store for reversible breadcrumb retrieval.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::ops::RangeInclusive;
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

/// How long originals are kept and how much space they may use before the oldest are deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Days an original is kept after it was last saved.
    pub days: u64,
    /// Megabytes all originals may use together.
    pub max_mb: u64,
}

impl Limits {
    /// The days a person can choose. Originals can hold private output, so there is always a limit.
    pub const DAYS: RangeInclusive<u64> = 1..=90;
    /// The megabytes a person can choose.
    pub const MAX_MB: RangeInclusive<u64> = 10..=500;

    /// The kept time as a duration.
    pub fn age(self) -> Duration {
        Duration::from_secs(self.days.saturating_mul(86_400))
    }

    /// The kept time in words, such as "7 days".
    pub fn days_label(self) -> String {
        format!(
            "{} {}",
            self.days,
            if self.days == 1 { "day" } else { "days" }
        )
    }

    /// The kept space in bytes.
    pub fn bytes(self) -> u64 {
        self.max_mb.saturating_mul(1024 * 1024)
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            days: 7,
            max_mb: 50,
        }
    }
}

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
    /// Then, at most once an hour, anything past the limits is removed, oldest first. Failing to
    /// is not an error.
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

        let meta_json = serde_json::to_vec_pretty(&meta).map_err(|e| {
            KedvioError::Other(format!("failed to serialize artifact metadata: {e}"))
        })?;
        let saved_before = log_path.exists();
        write_atomic_private(&log_path, content_bytes)?;
        if let Err(error) = write_atomic_private(&meta_path, &meta_json) {
            // The list shows only outputs with metadata, so this one would be kept unseen.
            if !saved_before {
                let _ = fs::remove_file(&log_path);
            }
            return Err(error);
        }
        let _ = self.prune_if_due();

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
        self.prune_at_most(max_age, max_total_bytes, usize::MAX)
    }

    /// Prunes, removing no more than `most` artifacts in this run.
    fn prune_at_most(
        &self,
        max_age: Option<Duration>,
        max_total_bytes: Option<u64>,
        most: usize,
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
            if is_original(&path) {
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
        let mut to_remove: Vec<(String, SystemTime, u64)> = Vec::new();

        if let Some(max_age_dur) = max_age {
            entries_with_times.retain(|(id, modified, size)| {
                // Zero means everything, whatever date a wrong clock gave it.
                let old = max_age_dur.is_zero()
                    || now
                        .duration_since(*modified)
                        .is_ok_and(|age| age > max_age_dur);
                if old {
                    to_remove.push((id.clone(), *modified, *size));
                }
                !old
            });
        }

        // A date in the future comes from a clock that was wrong. It counts as the oldest, or the
        // output just saved would be deleted before it.
        entries_with_times.sort_by_key(|a| (a.1 <= now, a.1));

        if let Some(max_bytes) = max_total_bytes {
            let mut current_total = total_size
                - to_remove
                    .iter()
                    .map(|(_, _, s)| *s)
                    .fold(0u64, |acc, x| acc.saturating_add(x));

            for (id, modified, size) in entries_with_times {
                if current_total <= max_bytes {
                    break;
                }
                current_total = current_total.saturating_sub(size);
                to_remove.push((id, modified, size));
            }
        }

        // What a killed save left: `<id>.tmp.<process>` or `<id>.meta.tmp.<process>`.
        crate::config::remove_abandoned(&self.dir, |name| {
            let (id, rest) = name.split_once('.')?;
            let writer = rest.strip_prefix("meta.").unwrap_or(rest);
            is_id(id).then(|| writer.strip_prefix("tmp."))?
        });

        let mut result = PruneResult::default();
        for (id, scanned, size) in to_remove.into_iter().take(most) {
            let log_path = self.log_path(&id);
            // Saved again since the scan: an agent was just told it can expand this one.
            let unchanged = fs::symlink_metadata(&log_path)
                .and_then(|meta| meta.modified())
                .is_ok_and(|modified| modified == scanned);
            if unchanged && fs::remove_file(&log_path).is_ok() {
                let _ = fs::remove_file(self.meta_path(&id));
                result.removed_count += 1;
                result.bytes_reclaimed += size;
            }
        }

        Ok(result)
    }

    /// Computes summary statistics for stored artifacts.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if reading the directory fails.
    pub fn stats(&self, stale_age: Duration) -> Result<ArtifactStats, KedvioError> {
        if !self.dir.try_exists()? {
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
            if is_original(&path) {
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

    /// Prunes artifacts past the person's own limits, or the defaults when they chose none.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the limits can't be read or pruning fails.
    pub fn prune_default(&self) -> Result<PruneResult, KedvioError> {
        let limits = self.limits()?;
        self.prune(Some(limits.age()), Some(limits.bytes()))
    }

    /// Prunes past the person's limits unless that was done in the last hour: reading a store of
    /// thousands of outputs on every save would slow the hook down.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the limits can't be read or pruning fails.
    pub fn prune_if_due(&self) -> Result<PruneResult, KedvioError> {
        /// Deleting this many takes well under the hook's two-second timeout.
        const MOST: usize = 2_000;
        let stamp = self.stamp_path();
        let recent = fs::metadata(&stamp)
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| {
                at.elapsed()
                    .is_ok_and(|age| age < Duration::from_secs(3600))
            });
        if recent {
            return Ok(PruneResult::default());
        }
        write_atomic_private(&stamp, b"")?;
        crate::config::remove_abandoned(&self.dir, |name| {
            let (id, pid) = name.split_once(".tmp.")?;
            is_id(id.strip_suffix(".meta").unwrap_or(id)).then_some(pid)
        });
        let limits = self.limits()?;
        let result = self.prune_at_most(Some(limits.age()), Some(limits.bytes()), MOST)?;
        if result.removed_count == MOST {
            // More may be left, so the next save carries on.
            let _ = fs::remove_file(&stamp);
        }
        Ok(result)
    }

    /// Returns the chosen limits, or the defaults when none were chosen.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the saved limits are damaged or out of range. Falling back to
    /// the defaults then could delete originals the person chose to keep.
    pub fn limits(&self) -> Result<Limits, KedvioError> {
        let bytes = match fs::read(self.limits_path()) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Limits::default());
            }
            Err(error) => return Err(KedvioError::Io(error)),
        };
        serde_json::from_slice(&bytes)
            .ok()
            .filter(|limits: &Limits| {
                Limits::DAYS.contains(&limits.days) && Limits::MAX_MB.contains(&limits.max_mb)
            })
            .ok_or_else(|| {
                KedvioError::Other(format!(
                    "The saved limits in {} can't be read, so nothing is deleted automatically. Set them again with `kedvio artifacts limits --days <DAYS> --max-mb <MB>`",
                    self.limits_path().display()
                ))
            })
    }

    /// Saves new limits. They apply the next time an original is saved.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if a value is out of range or the file can't be written.
    pub fn set_limits(&self, limits: Limits) -> Result<(), KedvioError> {
        if !Limits::DAYS.contains(&limits.days) || !Limits::MAX_MB.contains(&limits.max_mb) {
            return Err(KedvioError::Other(format!(
                "choose {}-{} days and {}-{} MB",
                Limits::DAYS.start(),
                Limits::DAYS.end(),
                Limits::MAX_MB.start(),
                Limits::MAX_MB.end()
            )));
        }
        let json = serde_json::to_vec(&limits).map_err(|e| KedvioError::Other(e.to_string()))?;
        write_atomic_private(&self.limits_path(), &json)?;
        // The next save applies them, however recent the last clean-up was.
        match fs::remove_file(self.stamp_path()) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(KedvioError::Io(error))
            }
            _ => Ok(()),
        }
    }

    /// `artifacts.pruned`, whose modification time is the last automatic clean-up.
    fn stamp_path(&self) -> PathBuf {
        self.dir.with_extension("pruned")
    }

    /// `artifacts.limits.json`, beside the artifact folder.
    fn limits_path(&self) -> PathBuf {
        self.dir.with_extension("limits.json")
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

/// Whether `path` is named like an original saved here, `<sha256>.log`. Any other file isn't ours.
fn is_original(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "log")
        && path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(is_id)
}

fn is_id(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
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
    let result = file
        .write_all(content)
        .and_then(|()| file.sync_data())
        .and_then(|()| fs::rename(&tmp_path, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(result?)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn pruning_everything_takes_future_dates_and_abandoned_files() {
        let temp = TempDir::new().expect("tempdir");
        let store = ArtifactStore::new(temp.path().join("artifacts"));
        let id = store.store("output", None, None).expect("store").id;
        let set = |path: &Path, at: SystemTime| {
            let file = OpenOptions::new().write(true).open(path);
            file.and_then(|file| file.set_modified(at)).expect("date");
        };
        let day = Duration::from_secs(24 * 60 * 60);
        set(&store.log_path(&id), SystemTime::now() + day);

        // No process has these ids: they are above the highest one macOS gives out.
        let left = [format!("{id}.tmp.999999"), format!("{id}.meta.tmp.999999")];
        let kept = ["notes.tmp.999999".to_string(), format!("{id}.tmp.mine")];
        for name in left.iter().chain(&kept) {
            let path = store.dir.join(name);
            fs::write(&path, "x").expect("write");
            set(&path, SystemTime::now() - 2 * day);
        }

        let removed = store.prune(Some(Duration::ZERO), None).expect("prune");
        assert_eq!(removed.removed_count, 1);
        for name in left {
            assert!(!store.dir.join(&name).exists(), "{name}");
        }
        for name in kept {
            assert!(store.dir.join(&name).exists(), "{name}");
        }
    }

    #[test]
    fn an_original_without_its_details_is_not_kept() {
        let temp = TempDir::new().expect("tempdir");
        let store = ArtifactStore::new(temp.path().join("artifacts"));
        let id = sha256_bytes(b"output");
        fs::create_dir_all(store.meta_path(&id)).expect("a folder in the way");
        assert!(store.store("output", None, None).is_err());
        assert!(!store.log_path(&id).exists());
    }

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

    #[test]
    fn saving_an_output_clears_expired_ones_but_no_other_files()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));
        let age = |path: &Path, days: u64| -> std::io::Result<()> {
            let modified = SystemTime::now() - Duration::from_secs(days * 86_400);
            let file = fs::File::options().write(true).open(path)?;
            file.set_times(fs::FileTimes::new().set_modified(modified))
        };
        let expired = store.store("eight days old", None, None)?;
        let recent = store.store("six days old", None, None)?;
        age(&store.log_path(&expired.id), 8)?;
        age(&store.log_path(&recent.id), 6)?;
        let other = store.dir().join("build.log");
        fs::write(&other, "not saved by Kedvio")?;
        age(&other, 30)?;

        // The earlier saves already checked within the hour, so this one leaves it alone.
        store.store("same hour", None, None)?;
        assert!(store.log_path(&expired.id).exists());
        age(&store.stamp_path(), 1)?;
        let new = store.store("new", None, None)?;
        assert!(!store.log_path(&expired.id).exists());
        assert!(!store.meta_path(&expired.id).exists());
        assert!(store.log_path(&recent.id).exists());
        assert!(store.log_path(&new.id).exists());
        assert!(other.exists());

        // Past the size limit, the oldest goes first and the new one stays.
        let large = fs::File::options()
            .write(true)
            .open(store.log_path(&recent.id))?;
        large.set_len(Limits::default().bytes() + 1)?;
        age(&store.log_path(&recent.id), 6)?;
        age(&store.stamp_path(), 1)?;
        let newest = store.store("newest", None, None)?;
        assert!(!store.log_path(&recent.id).exists());
        assert!(store.log_path(&new.id).exists());
        assert!(store.log_path(&newest.id).exists());

        // Saving the same output again keeps it for another seven days.
        age(&store.log_path(&new.id), 8)?;
        age(&store.stamp_path(), 1)?;
        store.store("new", None, None)?;
        assert!(store.log_path(&new.id).exists());
        Ok(())
    }

    #[test]
    fn chosen_limits_replace_the_defaults_and_damaged_ones_delete_nothing()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));
        assert_eq!(store.limits()?, Limits::default());
        for (days, max_mb) in [(0, 50), (91, 50), (7, 9), (7, 501)] {
            assert!(store.set_limits(Limits { days, max_mb }).is_err());
        }
        let old = store.store("twenty days old", None, None)?;
        let age = || -> std::io::Result<()> {
            let modified = SystemTime::now() - Duration::from_secs(20 * 86_400);
            fs::File::options()
                .write(true)
                .open(store.log_path(&old.id))?
                .set_times(fs::FileTimes::new().set_modified(modified))
        };
        age()?;

        let chosen = Limits {
            days: 30,
            max_mb: 100,
        };
        store.set_limits(chosen)?;
        assert_eq!(store.limits()?, chosen);
        store.store("kept by thirty days", None, None)?;
        assert!(store.log_path(&old.id).exists());

        for damaged in [&b"{"[..], br#"{"days":0,"max_mb":50}"#, b"\xff"] {
            fs::write(store.limits_path(), damaged)?;
            let error = store.limits().err().ok_or("damaged limits were accepted")?;
            assert!(error.to_string().contains("kedvio artifacts limits"));
            fs::remove_file(store.stamp_path())?;
            store.store("saved with damaged limits", None, None)?;
            assert!(store.log_path(&old.id).exists());
        }

        store.set_limits(Limits::default())?;
        store.store("deleted by seven days", None, None)?;
        assert!(!store.log_path(&old.id).exists());
        Ok(())
    }

    #[test]
    fn future_dated_outputs_go_before_the_one_just_saved() -> Result<(), Box<dyn std::error::Error>>
    {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));
        let ahead = store.store("saved while the clock was ahead", None, None)?;
        let file = fs::File::options()
            .write(true)
            .open(store.log_path(&ahead.id))?;
        file.set_len(Limits::default().bytes() + 1)?;
        let modified = SystemTime::now() + Duration::from_secs(10 * 86_400);
        file.set_times(fs::FileTimes::new().set_modified(modified))?;
        fs::remove_file(store.stamp_path())?;
        let new = store.store("new", None, None)?;
        assert!(store.log_path(&new.id).exists());
        assert!(!store.log_path(&ahead.id).exists());
        Ok(())
    }

    #[test]
    fn pruning_counts_only_what_it_removed_and_stops_at_its_cap()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let store = ArtifactStore::new(temp.path().join("artifacts"));
        for content in ["a", "b", "c"] {
            store.store(content, None, None)?;
        }
        // Named like an original, but a folder can't be removed as one.
        fs::create_dir(store.log_path(&"0".repeat(64)))?;
        assert_eq!(store.prune_at_most(None, Some(0), 0)?.removed_count, 0);
        assert_eq!(store.prune(None, Some(0))?.removed_count, 3);
        Ok(())
    }
}
