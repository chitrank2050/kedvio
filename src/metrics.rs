//! Optional local savings metrics ledger.

/// Aggregate MCP tool-call recording from client hooks.
pub mod tool_calls;
/// Separately opted-in provider transcript accounting.
#[cfg(unix)]
pub mod transcripts;

use std::io::{self, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

/// Current metrics ledger schema.
pub const METRICS_SCHEMA_VERSION: u32 = 2;

/// Maximum number of aggregate events retained in the local ledger.
pub const MAX_METRIC_EVENTS: usize = 10_000;
/// Most MCP tool-call events kept, so frequent tool calls cannot push other sources out.
pub const MAX_TOOL_CALL_EVENTS: usize = 3_000;

/// Events the file may hold past each cap before it is rewritten. Rewriting it for every event
/// at the cap made a burst of hooks wait for the lock until some gave up. Reads never show them.
const TRIM_SLACK: usize = 1_000;

/// Drops the oldest MCP tool-call events beyond their own cap, then the oldest events beyond
/// the ledger cap. Events must be in timestamp order. Returns whether anything was dropped.
fn trim_events(events: &mut Vec<MetricEvent>) -> bool {
    let before = events.len();
    let calls = events
        .iter()
        .filter(|event| event.source == tool_calls::SOURCE)
        .count();
    let mut surplus = calls.saturating_sub(MAX_TOOL_CALL_EVENTS);
    if surplus > 0 {
        events.retain(|event| {
            if surplus > 0 && event.source == tool_calls::SOURCE {
                surplus -= 1;
                false
            } else {
                true
            }
        });
    }
    let excess = events.len().saturating_sub(MAX_METRIC_EVENTS);
    events.drain(..excess);
    events.len() != before
}

/// Maximum serialized ledger size accepted for reads and writes (16 MiB).
pub const MAX_METRICS_BYTES: usize = 16 * 1024 * 1024;

/// Largest damaged ledger repair reads to recover its events (256 MiB).
const MAX_REPAIR_BYTES: usize = 16 * MAX_METRICS_BYTES;

/// Merged staging batches remembered, so that one a crash left behind isn't counted again.
const MERGED_BATCHES_KEPT: usize = 20;

/// Maximum serialized aggregate event size (4 KiB).
pub const MAX_METRIC_EVENT_BYTES: usize = 4096;

/// One aggregate savings observation without user content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricEvent {
    /// UTC timestamp supplied by the caller.
    pub timestamp: String,
    /// Client that produced the observation.
    pub client: String,
    /// Tool or hook source.
    pub source: String,
    /// Optional tool identifier producing the observation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Optional coarse command category without command arguments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_category: Option<String>,
    /// Bytes received before processing.
    pub input_bytes: u64,
    /// Bytes emitted after processing.
    pub output_bytes: u64,
    /// Provider-reported token count, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured_input_tokens: Option<u64>,
    /// Provider-reported output token count, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured_output_tokens: Option<u64>,
    /// Whether processing failed open.
    pub failed_open: bool,
    /// How long the observed tool call ran, when the client reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Whether the observed tool call itself reported a failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_failed: Option<bool>,
}

/// Classifies a command by its first word, without retaining its arguments or content.
///
/// Leading `cd … &&` steps, `NAME=value` assignments and `sudo`/`env`/`time` wrappers are
/// skipped. The RTK hook script applies the same rules in shell; keep the two in step.
pub fn command_category(command: &str) -> &'static str {
    let mut rest = command;
    while let Some(next) = strip_cd(rest)
        .or_else(|| strip_assignment(rest))
        .or_else(|| strip_wrapper(rest))
    {
        rest = next;
    }
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let end = rest
        .find(|c: char| c.is_ascii_whitespace() || matches!(c, ';' | '&' | '|'))
        .unwrap_or(rest.len());
    let word = rest[..end].rsplit('/').next().unwrap_or_default();
    match word {
        "git" | "gh" => "git",
        "cargo" | "rustc" | "rustup" => "cargo",
        "npm" | "npx" | "pnpm" | "pnpx" | "yarn" | "bun" | "bunx" => "package-manager",
        "python" | "python3" | "pip" | "pip3" | "uv" | "uvx" | "pytest" | "poetry" => "python",
        "swift" | "swiftc" | "xcodebuild" | "xcrun" => "swift",
        "go" => "go",
        "grep" | "rg" | "find" | "fd" | "ag" => "search",
        "ls" | "cat" | "head" | "tail" | "tree" | "wc" | "sed" | "awk" | "du" | "stat" => "files",
        "docker" | "docker-compose" | "podman" | "kubectl" => "containers",
        "make" | "cmake" | "just" | "gradle" | "gradlew" | "mvn" => "build",
        _ => "other",
    }
}

fn trim_space(text: &str) -> &str {
    text.trim_start_matches(|c: char| c.is_ascii_whitespace())
}

/// Text after a leading `cd <dir> &&` or `cd <dir>;`.
fn strip_cd(text: &str) -> Option<&str> {
    let after = trim_space(text).strip_prefix("cd")?;
    if !after.starts_with(|c: char| c.is_ascii_whitespace()) {
        return None;
    }
    let tail = &after[after.find([';', '&', '|'])?..];
    let rest = tail.strip_prefix("&&").or_else(|| tail.strip_prefix(';'))?;
    Some(trim_space(rest))
}

/// Text after a leading `NAME=value ` assignment.
fn strip_assignment(text: &str) -> Option<&str> {
    let text = trim_space(text);
    let (name, value) = text.split_once('=')?;
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let end = value.find(|c: char| c.is_ascii_whitespace())?;
    Some(trim_space(&value[end..]))
}

/// Text after a leading `sudo`, `env`, `time`, `command`, `exec` or `nice`.
fn strip_wrapper(text: &str) -> Option<&str> {
    let text = trim_space(text);
    ["sudo", "env", "time", "command", "exec", "nice"]
        .iter()
        .find_map(|wrapper| {
            let after = text.strip_prefix(wrapper)?;
            after
                .starts_with(|c: char| c.is_ascii_whitespace())
                .then(|| trim_space(after))
        })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LedgerHeader {
    schema_version: u32,
    #[serde(default, flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HeaderLine {
    header: LedgerHeader,
}

/// Versioned metrics ledger stored under the Kedvio state directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsLedger {
    /// Ledger schema version.
    pub schema_version: u32,
    /// Aggregate observations.
    #[serde(default)]
    pub events: Vec<MetricEvent>,
    /// Unknown future fields preserved across a read/write cycle.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
    /// Damaged lines left out of `events` when this ledger was read; never stored.
    #[serde(skip)]
    pub skipped_lines: usize,
}

impl Default for MetricsLedger {
    fn default() -> Self {
        Self {
            schema_version: METRICS_SCHEMA_VERSION,
            events: Vec::new(),
            extra: serde_json::Map::new(),
            skipped_lines: 0,
        }
    }
}

impl MetricsLedger {
    /// Loads the local ledger, returning an empty one when it does not exist.
    /// Shared temporary files are never imported automatically.
    pub fn load(path: &Path) -> Result<Self, io::Error> {
        Self::load_single_file(path)
    }

    /// Reads a writer-serialized snapshot without migrating or deleting legacy data.
    /// May create the ledger's lock file, but leaves all ledger contents unchanged.
    pub fn load_snapshot(path: &Path) -> Result<Self, io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        Self::snapshot_locked(path, false)
    }

    /// Promotes private staging into the durable ledger when the caller has write access.
    pub fn checkpoint_snapshot(path: &Path) -> io::Result<Self> {
        let _lock = acquire_metrics_lock(path)?;
        let writable = std::fs::OpenOptions::new()
            .write(true)
            .open(path.with_extension("lock"))
            .is_ok();
        match Self::snapshot_locked(path, writable) {
            // Failing to save (or back up) must not hide events that can still be read. Every
            // step of a promotion is resumable, so a read-only snapshot is complete after any
            // of them.
            Err(error)
                if writable
                    && !matches!(
                        error.kind(),
                        io::ErrorKind::InvalidData | io::ErrorKind::Unsupported
                    ) =>
            {
                tracing::warn!(kind = ?error.kind(), "Could not save staged metrics; showing them without saving");
                Self::snapshot_locked(path, false)
            }
            result => result,
        }
    }

    /// Reads staged events, the bytes they came from, and what identifies the file. Sandboxed agents can write this file
    /// directly, so an event that recording would have refused counts as a damaged line, and so
    /// does a file that isn't a ledger.
    fn read_staged(path: &Path) -> io::Result<(Self, Vec<u8>, String)> {
        use sha2::{Digest, Sha256};
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        // A link put in place of the file is never followed, nor a pipe waited for.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::custom_flags(
            &mut options,
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32,
        );
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other("staged metrics are not a file"));
        }
        let mut content = Vec::new();
        file.take(MAX_METRICS_BYTES as u64)
            .read_to_end(&mut content)?;
        let mut staged = Self::parse(&content).unwrap_or_else(|_| Self {
            skipped_lines: 1,
            ..Self::default()
        });
        let read = staged.events.len();
        staged.events.retain(|event| validate_event(event).is_ok());
        staged.skipped_lines += read - staged.events.len();
        // Two files can hold the same events, so what identifies one also says which file it was.
        let mut id = Sha256::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            for part in [
                metadata.ino() as i64,
                metadata.mtime(),
                metadata.mtime_nsec(),
            ] {
                id.update(part.to_le_bytes());
            }
        }
        id.update(&content);
        Ok((staged, content, hex::encode(id.finalize())))
    }

    /// Kedvio only reads, renames and deletes staged files: written to, a planted link could send
    /// the write anywhere.
    fn snapshot_locked(path: &Path, persist: bool) -> io::Result<Self> {
        let mut ledger = Self::read_single_file(path, false)?;
        let Some(pending) = pending_path(path, false)? else {
            trim_events(&mut ledger.events);
            return Ok(ledger);
        };
        let mut skipped = ledger.skipped_lines;
        let batch = pending.with_extension("batch");
        // A batch set aside survives a restart between the durable save and unlink. What
        // identifies it is saved together with its events.
        for _ in 0..2 {
            if !is_plain_file(&batch) && persist && is_plain_file(&pending) {
                std::fs::rename(&pending, &batch)?;
            }
            if !is_plain_file(&batch) {
                break;
            }
            let (staged, content, id) = Self::read_staged(&batch)?;
            skipped += staged.skipped_lines;
            // Earlier versions wrote an identifier into the batch.
            let id = match staged.extra.get("staging_batch").and_then(|v| v.as_str()) {
                Some(id) => id.to_string(),
                None => id,
            };
            if persist && staged.skipped_lines > 0 {
                back_up(&content, path)?;
            }
            // Another temporary folder can hold an older batch, so more than the last one is kept.
            let merged = ledger
                .extra
                .get("merged_batches")
                .and_then(|v| v.as_array());
            let mut merged = merged.cloned().unwrap_or_default();
            merged.extend(ledger.extra.get("last_staging_batch").cloned());
            if !merged
                .iter()
                .any(|known| known.as_str() == Some(id.as_str()))
            {
                merged.drain(..merged.len().saturating_sub(MERGED_BATCHES_KEPT));
                ledger.extra.insert("merged_batches".into(), merged.into());
                ledger.extra.insert("last_staging_batch".into(), id.into());
                ledger.merge_staged(staged.events);
                if persist {
                    ledger.rewrite(path, path)?;
                }
            }
            if !persist {
                break;
            }
            std::fs::remove_file(&batch)?;
        }
        if is_plain_file(&pending) {
            let (staged, ..) = Self::read_staged(&pending)?;
            skipped += staged.skipped_lines;
            ledger.merge_staged(staged.events);
        }
        trim_events(&mut ledger.events);
        ledger.skipped_lines = skipped;
        Ok(ledger)
    }

    /// Merges events a sandboxed command staged, without those from before the last removal: one
    /// that used another temporary folder can turn up after it.
    fn merge_staged(&mut self, mut events: Vec<MetricEvent>) {
        if let Some(cutoff) = self.extra.get(REMOVED_BEFORE).and_then(|v| v.as_str()) {
            events.retain(|event| instant(&event.timestamp) >= instant(cutoff));
        }
        self.merge_events(events);
    }

    /// Remembers that everything before `cutoff` was removed on purpose.
    fn mark_removed(&mut self, cutoff: &str) {
        let later = self
            .extra
            .get(REMOVED_BEFORE)
            .and_then(|v| v.as_str())
            .is_some_and(|old| instant(old) >= instant(cutoff));
        if !later {
            self.extra.insert(REMOVED_BEFORE.into(), cutoff.into());
        }
    }

    fn merge_events(&mut self, events: Vec<MetricEvent>) {
        self.events.extend(events);
        self.events
            .sort_by(|a, b| instant(&a.timestamp).cmp(instant(&b.timestamp)));
        trim_events(&mut self.events);
    }

    /// Loads a single ledger file without merging fallback data.
    pub fn load_single_file(path: &Path) -> Result<Self, io::Error> {
        Self::read_single_file(path, true)
    }

    fn read_single_file(path: &Path, migrate: bool) -> Result<Self, io::Error> {
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                    let legacy_path = path.with_extension("json");
                    if legacy_path.is_file() {
                        let mut legacy = Self::load_single_file(&legacy_path)?;
                        if migrate {
                            if legacy.skipped_lines > 0 {
                                back_up(&std::fs::read(&legacy_path)?, path)?;
                                legacy.skipped_lines = 0;
                            }
                            legacy.save(path)?;
                            let _ = std::fs::remove_file(&legacy_path);
                        }
                        return Ok(legacy);
                    }
                }
                return Ok(Self::default());
            }
            Err(error) => return Err(error),
        };

        let mut content = Vec::new();
        file.take(MAX_METRICS_BYTES as u64 + 1)
            .read_to_end(&mut content)?;
        if content.len() > MAX_METRICS_BYTES {
            return Err(invalid_data("metrics ledger exceeds size limit"));
        }
        Self::parse(&content)
    }

    fn parse(content: &[u8]) -> Result<Self, io::Error> {
        if content.is_empty() {
            return Ok(Self::default());
        }
        if is_legacy_envelope(content) {
            #[derive(Deserialize)]
            struct LegacyLedger {
                schema_version: u32,
                #[serde(default)]
                events: Vec<MetricEvent>,
                #[serde(flatten)]
                extra: serde_json::Map<String, serde_json::Value>,
            }
            let legacy: LegacyLedger = serde_json::from_slice(content).map_err(invalid_data)?;
            if legacy.schema_version > METRICS_SCHEMA_VERSION {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!(
                        "unsupported metrics schema version {}",
                        legacy.schema_version
                    ),
                ));
            }
            let mut events = legacy.events;
            for event in &mut events {
                event.timestamp = normalize_timestamp(&event.timestamp)?;
            }
            return Ok(Self {
                schema_version: METRICS_SCHEMA_VERSION,
                events,
                extra: legacy.extra,
                skipped_lines: 0,
            });
        }

        Self::parse_lines(content, false)
    }

    /// Reads JSON lines, skipping and counting damaged ones so that one costs only itself.
    /// The first line identifies the file: unless `salvage` is set it must be readable, because
    /// a ledger whose header is damaged may follow a schema this version doesn't know.
    fn parse_lines(content: &[u8], salvage: bool) -> Result<Self, io::Error> {
        let mut ledger = Self::default();
        let lines = content
            .split(|&byte| byte == b'\n')
            .map(<[u8]>::trim_ascii)
            .filter(|line| !line.is_empty());
        for (index, line) in lines.enumerate() {
            let header = serde_json::from_slice::<HeaderLine>(line).ok();
            let version = match &header {
                Some(line) => Some(u64::from(line.header.schema_version)),
                None => serde_json::from_slice::<serde_json::Value>(line)
                    .ok()
                    .and_then(|value| value.get("schema_version")?.as_u64()),
            };
            if let Some(version) = version.filter(|&v| v > u64::from(METRICS_SCHEMA_VERSION)) {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("unsupported metrics schema version {version}"),
                ));
            }
            if let Some(HeaderLine { header }) = header {
                ledger.schema_version = header.schema_version;
                ledger.extra = header.extra;
                continue;
            }
            match parse_event(line) {
                Ok(event) => ledger.events.push(event),
                Err(error) if index == 0 && !salvage => return Err(error),
                Err(error) => {
                    tracing::debug!(%error, "skipping damaged metrics ledger line");
                    ledger.skipped_lines += 1;
                }
            }
        }
        Ok(ledger)
    }

    /// Replaces a damaged ledger with every event that can still be read, after copying the
    /// original to `metrics.corrupt.<time>` beside it. Nothing changes if the copy fails or the
    /// ledger comes from a newer version.
    pub(crate) fn repair(path: &Path) -> io::Result<()> {
        let _lock = acquire_metrics_lock(path)?;
        let mut content = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_REPAIR_BYTES as u64 + 1)
            .read_to_end(&mut content)?;
        if content.len() > MAX_REPAIR_BYTES {
            return Err(invalid_data("metrics ledger is too large to repair"));
        }
        let mut ledger = match Self::parse(&content) {
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                Self::parse_lines(&content, true)?
            }
            result => result?,
        };
        ledger.merge_events(Vec::new());
        back_up(&content, path)?;
        ledger.save(path)
    }

    /// Saves over the file this ledger was read from. Damaged lines aren't part of the ledger,
    /// so the original is first copied next to `canonical`; nothing is replaced if that fails.
    fn rewrite(&mut self, path: &Path, canonical: &Path) -> io::Result<()> {
        if self.skipped_lines > 0 {
            back_up(&std::fs::read(path)?, canonical)?;
        }
        self.save(path)?;
        self.skipped_lines = 0;
        Ok(())
    }

    /// Appends an event and atomically records it into the ledger.
    pub fn append(&mut self, path: &Path, event: MetricEvent) -> Result<(), io::Error> {
        let mut event = event;
        event.timestamp = normalize_timestamp(&event.timestamp)?;
        validate_event(&event)?;
        let _lock = acquire_metrics_lock(path)?;
        Self::append_locked(path, &event, &self.extra)?;
        *self = Self::load(path)?;
        trim_events(&mut self.events);
        Ok(())
    }

    /// Adds a checked event while the caller holds the metrics lock. `extra` goes into the
    /// header of a new ledger.
    fn append_locked(
        path: &Path,
        event: &MetricEvent,
        extra: &serde_json::Map<String, serde_json::Value>,
    ) -> io::Result<()> {
        if append_to_healthy(path, event)? {
            return Ok(());
        }
        // An empty file holds nothing to protect, so it starts over like a missing one.
        // One in the older format holds the history so far, which loading moves over.
        let new = match std::fs::metadata(path) {
            Ok(meta) => meta.len() == 0,
            Err(_) => !path.with_extension("json").is_file(),
        };
        let mut current = if new {
            Self {
                extra: extra.clone(),
                ..Self::default()
            }
        } else {
            Self::load(path)?
        };
        let damaged = !ends_cleanly(path)?;
        current.events.push(event.clone());
        // A power cut can leave half a line. Appending would hide it in the middle, so the file is
        // written again without it, after a copy.
        if trim_events(&mut current.events) || damaged {
            current.rewrite(path, path)
        } else if new || is_legacy_envelope(&std::fs::read(path)?) {
            current.save(path)
        } else {
            append_line(path, event)
        }
    }

    /// Loads, appends, and saves an event while holding the metrics lock.
    /// `lock_path` must equal `path.with_extension("lock")` so all mutations serialize.
    pub fn record(path: &Path, lock_path: &Path, event: MetricEvent) -> Result<(), io::Error> {
        validate_lock_path(path, lock_path)?;
        let mut event = event;
        event.timestamp = normalize_timestamp(&event.timestamp)?;
        validate_event(&event)?;
        let _lock = acquire_metrics_lock(path)?;
        Self::append_locked(path, &event, &serde_json::Map::new())
    }

    /// Returns whether the user explicitly enabled local metrics recording.
    pub fn recording_enabled(path: &Path, lock_path: &Path) -> Result<bool, io::Error> {
        validate_lock_path(path, lock_path)?;
        let _lock = acquire_metrics_lock(path)?;
        Ok(recording_setting_path(path).is_file())
    }

    /// Enables or disables recording while serializing with ledger writes.
    pub fn set_recording_enabled(
        path: &Path,
        lock_path: &Path,
        enabled: bool,
    ) -> Result<(), io::Error> {
        Self::set_recording_enabled_checked(path, lock_path, enabled, || Ok(()))
    }

    pub(crate) fn set_recording_enabled_checked(
        path: &Path,
        lock_path: &Path,
        enabled: bool,
        check: impl FnOnce() -> Result<(), io::Error>,
    ) -> Result<(), io::Error> {
        validate_lock_path(path, lock_path)?;
        let _lock = acquire_metrics_lock(path)?;
        check()?;
        let setting = recording_setting_path(path);
        if enabled {
            crate::config::atomic_write(&setting, b"enabled\n")
        } else {
            match std::fs::remove_file(setting) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            }
        }
    }

    /// Records an event only when the user has explicitly enabled recording.
    ///
    /// Returns `Ok(false)` without creating or changing the ledger while disabled.
    pub fn record_if_enabled(
        path: &Path,
        lock_path: &Path,
        event: MetricEvent,
    ) -> Result<bool, io::Error> {
        validate_lock_path(path, lock_path)?;
        let mut event = event;
        event.timestamp = normalize_timestamp(&event.timestamp)?;
        validate_event(&event)?;
        let _lock = acquire_metrics_lock(path)?;
        if !recording_setting_path(path).is_file() {
            return Ok(false);
        }
        if let Err(error) = std::fs::OpenOptions::new().write(true).open(lock_path) {
            if error.kind() != io::ErrorKind::PermissionDenied {
                return Err(error);
            }
            let pending = pending_path(path, true)?.ok_or(error)?;
            Self::record(&pending, &pending.with_extension("lock"), event)?;
            return Ok(true);
        }
        Self::append_locked(path, &event, &serde_json::Map::new())?;
        Ok(true)
    }

    /// Records an event best-effort when metrics recording is enabled.
    /// macOS can stage aggregate events in private temporary storage when the state is read-only.
    /// No shared temporary fallback is written.
    pub fn record_best_effort_if_enabled(path: &Path, lock_path: &Path, event: MetricEvent) {
        if let Err(error) = Self::record_if_enabled(path, lock_path, event) {
            tracing::warn!(
                kind = ?error.kind(),
                "Command completed, but Kedvio could not check or write local metrics; run `kedvio metrics status` in this environment"
            );
        }
    }

    /// Records an event without allowing metrics failures to affect the caller.
    pub fn record_best_effort(path: &Path, lock_path: &Path, event: MetricEvent) {
        if let Err(error) = Self::record(path, lock_path, event) {
            tracing::debug!(error = %error, path = %path.display(), "metrics recording failed open");
        }
    }

    /// Removes events older than the caller-supplied timestamp.
    pub fn prune_before(&mut self, path: &Path, cutoff: &str) -> Result<usize, io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        let cutoff = normalize_timestamp(cutoff)?;
        Self::snapshot_locked(path, true)?;
        // Loading first moves a ledger in the older format over.
        let mut current = Self::load(path)?;
        let before = current.events.len();
        current
            .events
            .retain(|event| instant(&event.timestamp) >= instant(&cutoff));
        current.mark_removed(&cutoff);
        current.rewrite(path, path)?;
        *self = current;
        Ok(before - self.events.len())
    }

    /// Resets or prunes the active ledger after a caller's under-lock precondition check.
    pub(crate) fn edit_reviewed(
        path: &Path,
        cutoff: Option<&str>,
        check: impl FnOnce() -> Result<(), io::Error>,
    ) -> Result<usize, io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        check()?;
        Self::snapshot_locked(path, true)?;
        let mut current = Self::read_single_file(path, false)?;
        let before = current.events.len();
        if let Some(cutoff) = cutoff {
            let cutoff = normalize_timestamp(cutoff)?;
            current
                .events
                .retain(|event| instant(&event.timestamp) >= instant(&cutoff));
            current.mark_removed(&cutoff);
        } else {
            // A reset deletes everything on purpose, damaged lines included.
            current.events.clear();
            current.skipped_lines = 0;
            current.mark_removed(&now()?);
        }
        // An explicit active snapshot prevents legacy fallback from resurrecting reset events.
        current.rewrite(path, path)?;
        if cutoff.is_none() {
            Self::remove_copies(path)?;
        }
        Ok(before - current.events.len())
    }

    /// Deletes every event. An empty ledger stays, to remember when.
    pub fn reset(path: &Path) -> Result<(), io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        Self::remove_staged(path)?;
        // The time comes first, so nothing removed can return if this is cut short.
        let mut empty = Self::default();
        empty.mark_removed(&now()?);
        empty.rewrite(path, path)?;
        Self::remove_copies(path)
    }

    /// Deletes the older format and the copies `back_up` made, which hold the same events.
    fn remove_copies(path: &Path) -> Result<(), io::Error> {
        let folder = path.parent().unwrap_or(Path::new("."));
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let ours = name
                .to_str()
                .and_then(|name| name.strip_prefix("metrics.corrupt."))
                .is_some_and(|rest| {
                    rest.split('.')
                        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                });
            if ours {
                remove_if_present(&entry.path())?;
            }
        }
        remove_if_present(&path.with_extension("json"))
    }

    /// Deletes events a sandboxed command left in temporary storage for this ledger.
    pub(crate) fn remove_staged(path: &Path) -> Result<(), io::Error> {
        if let Some(pending) = pending_path(path, false)? {
            remove_if_present(&pending.with_extension("batch"))?;
            remove_if_present(&pending)?;
        }
        Ok(())
    }

    /// Serializes and atomically replaces the ledger at `path`.
    pub fn save(&self, path: &Path) -> Result<(), io::Error> {
        let mut rendered = Vec::new();
        let header = HeaderLine {
            header: LedgerHeader {
                schema_version: self.schema_version,
                extra: self.extra.clone(),
            },
        };
        serde_json::to_writer(&mut rendered, &header).map_err(invalid_data)?;
        rendered.push(b'\n');
        for event in &self.events {
            serde_json::to_writer(&mut rendered, event).map_err(invalid_data)?;
            rendered.push(b'\n');
        }
        if rendered.len() > MAX_METRICS_BYTES {
            return Err(invalid_data("metrics ledger exceeds size limit"));
        }
        crate::config::atomic_write(path, &rendered)
    }
}

/// Whether `path` itself is a file, not a link to one.
fn is_plain_file(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn validate_lock_path(path: &Path, lock_path: &Path) -> Result<(), io::Error> {
    if lock_path != path.with_extension("lock") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "metrics lock must be adjacent to the ledger with a .lock extension",
        ));
    }
    Ok(())
}

fn recording_setting_path(path: &Path) -> std::path::PathBuf {
    path.with_extension("enabled")
}

/// The ledger field holding the time before which every event was removed on purpose.
const REMOVED_BEFORE: &str = "removed_before";

fn now() -> io::Result<String> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(invalid_data)
}

/// Converts a Unix-second or RFC 3339 timestamp to canonical UTC RFC 3339.
pub fn normalize_timestamp(timestamp: &str) -> Result<String, io::Error> {
    let datetime = match timestamp.parse::<i64>() {
        Ok(seconds) => OffsetDateTime::from_unix_timestamp(seconds).map_err(invalid_data)?,
        Err(_) => OffsetDateTime::parse(timestamp, &Rfc3339).map_err(invalid_data)?,
    };
    datetime
        .to_offset(UtcOffset::UTC)
        .format(&Rfc3339)
        .map_err(invalid_data)
}

/// The part of a normalized timestamp that sorts by time. With the `Z`, a time with a fraction
/// would sort before the same second without one.
pub(crate) fn instant(timestamp: &str) -> &str {
    timestamp.trim_end_matches('Z')
}

fn invalid_data(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

fn is_header(line: &[u8]) -> bool {
    serde_json::from_slice::<HeaderLine>(line).is_ok()
}

fn parse_event(line: &[u8]) -> io::Result<MetricEvent> {
    let mut event: MetricEvent = serde_json::from_slice(line).map_err(invalid_data)?;
    event.timestamp = normalize_timestamp(&event.timestamp)?;
    Ok(event)
}

/// Appends to a ledger whose lines all look as written here, without parsing every event.
/// Returns `false`, changing nothing, when the file is missing, damaged, from another version
/// or due for trimming, which all need the whole ledger.
fn append_to_healthy(path: &Path, event: &MetricEvent) -> io::Result<bool> {
    let mut content = Vec::new();
    match std::fs::File::open(path) {
        Ok(file) => file
            .take(MAX_METRICS_BYTES as u64 + 1)
            .read_to_end(&mut content)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if content.len() > MAX_METRICS_BYTES {
        return Ok(false);
    }
    let Some(content) = content.strip_suffix(b"\n") else {
        return Ok(false);
    };
    let mut lines = content.split(|&byte| byte == b'\n');
    if !lines.next().is_some_and(|first| {
        serde_json::from_slice::<HeaderLine>(first)
            .is_ok_and(|line| line.header.schema_version <= METRICS_SCHEMA_VERSION)
    }) {
        return Ok(false);
    }
    let is_call = event.source == tool_calls::SOURCE;
    let (mut events, mut calls) = (0, 0);
    let mut last = None;
    for line in lines {
        if !line.starts_with(b"{\"timestamp\":\"") || !line.ends_with(b"}") {
            return Ok(false);
        }
        events += 1;
        let source = b"\"source\":\"mcp\"";
        calls += usize::from(is_call && line.windows(source.len()).any(|part| part == source));
        last = Some(line);
    }
    if last.is_some_and(|line| parse_event(line).is_err())
        || events >= MAX_METRIC_EVENTS + TRIM_SLACK
        || calls >= MAX_TOOL_CALL_EVENTS + TRIM_SLACK
    {
        return Ok(false);
    }
    append_line(path, event)?;
    Ok(true)
}

/// Appends one event. A write cut short, as by a full disk, is taken back: the unfinished line
/// would block every later event.
fn append_line(path: &Path, event: &MetricEvent) -> io::Result<()> {
    let mut line = serde_json::to_vec(event).map_err(invalid_data)?;
    line.push(b'\n');
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .open(path)?;
    let before = file.metadata()?.len();
    let result = file.write_all(&line);
    if result.is_err() {
        take_back(&mut file, before, &line)?;
    }
    result
}

/// Removes an unfinished `line` that starts at `before`, unless anything else follows there.
fn take_back(file: &mut std::fs::File, before: u64, line: &[u8]) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut added = Vec::new();
    file.seek(SeekFrom::Start(before))?;
    file.read_to_end(&mut added)?;
    if !added.is_empty() && line.starts_with(&added) {
        file.set_len(before)?;
    }
    Ok(())
}

/// Whether `content` is the single JSON object written before the ledger became JSON lines.
fn is_legacy_envelope(content: &[u8]) -> bool {
    let content = content.trim_ascii_start();
    let first = content.split(|&byte| byte == b'\n').next().unwrap_or(&[]);
    // The first line settles it for current ledgers, before the whole file has to be searched.
    content.starts_with(b"{")
        && !is_header(first)
        && parse_event(first).is_err()
        && content.windows(8).any(|bytes| bytes == b"\"events\"")
}

/// Copies damaged ledger bytes to a new private `metrics.corrupt.<time>` next to `canonical`.
fn back_up(content: &[u8], canonical: &Path) -> io::Result<()> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut backup = canonical.with_extension(format!("corrupt.{seconds}"));
    let mut attempt = 0;
    let result = loop {
        match options.open(&backup) {
            Ok(mut file) => break file.write_all(content).and_then(|()| file.sync_all()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                attempt += 1;
                backup = canonical.with_extension(format!("corrupt.{seconds}.{attempt}"));
            }
            Err(error) => return Err(backup_error(&error)),
        }
    };
    if let Err(error) = result {
        let _ = std::fs::remove_file(&backup);
        return Err(backup_error(&error));
    }
    tracing::warn!(path = %backup.display(), "Kept a copy of the damaged metrics ledger");
    Ok(())
}

fn backup_error(error: &io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("could not back up the damaged metrics ledger, so it was left unchanged: {error}"),
    )
}

// Darwin provides a private temporary directory per login user. Reject shared
// or redirected directories that do not provide the same ownership guarantee.
#[cfg(target_os = "macos")]
fn pending_path(path: &Path, create: bool) -> io::Result<Option<std::path::PathBuf>> {
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let base = std::env::temp_dir().canonicalize()?;
    let private = |p: &Path| -> io::Result<bool> {
        let m = p.symlink_metadata()?;
        Ok(m.is_dir() && m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o077 == 0)
    };
    if !private(&base)? {
        return Ok(None);
    }
    let dir = base.join("kedvio-metrics");
    if create {
        match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
    }
    if !dir.exists() || !private(&dir)? {
        return Ok(None);
    }
    let hash = hex::encode(Sha256::digest(path.as_os_str().as_encoded_bytes()));
    Ok(Some(dir.join(format!("{hash}.jsonl"))))
}

#[cfg(not(target_os = "macos"))]
fn pending_path(_: &Path, _: bool) -> io::Result<Option<std::path::PathBuf>> {
    Ok(None)
}

/// How long an operation waits for the metrics lock before giving up.
const LOCK_LIMIT: std::time::Duration = std::time::Duration::from_millis(500);

fn acquire_metrics_lock(path: &Path) -> io::Result<crate::state::lock::StateLock> {
    use crate::state::lock::StateLock;
    let lock_path = path.with_extension("lock");
    let file = match StateLock::open(&lock_path) {
        // A sandbox can make the state read-only, where reading the file is enough to lock it.
        #[cfg(target_os = "macos")]
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
            std::fs::File::open(&lock_path)?
        }
        file => file?,
    };
    StateLock::wait_open_file(file, LOCK_LIMIT).map_err(|error| match error.kind() {
        io::ErrorKind::TimedOut => io::Error::new(
            io::ErrorKind::TimedOut,
            "metrics lock acquisition timed out",
        ),
        _ => error,
    })
}

/// Whether another event can simply be added at the end of the ledger.
fn ends_cleanly(path: &Path) -> io::Result<bool> {
    let content = match std::fs::read(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(error),
    };
    if content.is_empty() {
        return Ok(true);
    }
    if is_legacy_envelope(&content) && serde_json::from_slice::<serde_json::Value>(&content).is_ok()
    {
        return Ok(true);
    }
    let last = content
        .split(|&byte| byte == b'\n')
        .rfind(|line| !line.trim_ascii().is_empty());
    Ok(content.ends_with(b"\n")
        && last.is_some_and(|line| is_header(line) || parse_event(line).is_ok()))
}

fn validate_event(event: &MetricEvent) -> io::Result<()> {
    for (name, value) in [
        ("client", event.client.as_str()),
        ("source", event.source.as_str()),
    ] {
        validate_metadata_label(name, value)?;
    }
    for (name, value) in [
        ("tool", event.tool.as_deref()),
        ("command_category", event.command_category.as_deref()),
    ] {
        if let Some(value) = value {
            validate_metadata_label(name, value)?;
        }
    }
    // Bound caller-controlled strings before allocating their JSON representation.
    let text_bytes = event
        .timestamp
        .len()
        .saturating_add(event.client.len())
        .saturating_add(event.source.len())
        .saturating_add(event.tool.as_ref().map_or(0, String::len))
        .saturating_add(event.command_category.as_ref().map_or(0, String::len));
    if text_bytes > MAX_METRIC_EVENT_BYTES
        || serde_json::to_vec(event).map_err(invalid_data)?.len() > MAX_METRIC_EVENT_BYTES
    {
        return Err(invalid_data("metrics event exceeds size limit"));
    }
    Ok(())
}

fn validate_metadata_label(name: &str, value: &str) -> io::Result<()> {
    let mut bytes = value.bytes();
    let valid_first = bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    if value.len() > 64
        || !valid_first
        || !bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
    {
        return Err(invalid_data(format!(
            "metrics {name} must be a 1-64 character lowercase identifier"
        )));
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_reviewed_reset_deletes_every_copy() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("metrics.jsonl");
        let copies = ["metrics.json", "metrics.corrupt.12", "metrics.corrupt.12.1"];
        MetricsLedger::default().save(&path).unwrap();
        for name in copies {
            std::fs::write(temp.path().join(name), "x").unwrap();
        }
        // Pruning by date keeps them.
        MetricsLedger::edit_reviewed(&path, Some("0"), || Ok(())).unwrap();
        assert!(copies.iter().all(|name| temp.path().join(name).exists()));
        MetricsLedger::edit_reviewed(&path, None, || Ok(())).unwrap();
        assert!(!copies.iter().any(|name| temp.path().join(name).exists()));
        assert!(path.exists());
    }

    #[test]
    fn removed_events_do_not_return_from_another_temporary_folder() {
        let event = |time: &str| {
            format!(
                "{{\"timestamp\":\"{time}\",\"client\":\"codex\",\"source\":\"rtk\",\"input_bytes\":2,\"output_bytes\":1,\"failed_open\":false}}\n"
            )
        };
        let (old, new) = (event("2026-09-22T00:00:00Z"), event("2999-01-01T00:00:00Z"));
        let header = "{\"header\":{\"schema_version\":2}}\n";
        type Remove = fn(&Path);
        let removals: [Remove; 3] = [
            |path| MetricsLedger::reset(path).unwrap(),
            |path| {
                MetricsLedger::edit_reviewed(path, None, || Ok(())).unwrap();
            },
            |path| {
                MetricsLedger::default()
                    .prune_before(path, "2026-10-01T00:00:00Z")
                    .unwrap();
            },
        ];
        for (remove, ledger) in removals.into_iter().flat_map(|r| [(r, true), (r, false)]) {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("metrics.jsonl");
            if ledger {
                std::fs::write(&path, format!("{header}{old}")).unwrap();
            }
            remove(&path);
            // Staged before the removal, but found only now.
            let pending = pending_path(&path, true).unwrap().unwrap();
            std::fs::write(&pending, format!("{header}{old}{new}")).unwrap();
            assert_eq!(MetricsLedger::load_snapshot(&path).unwrap().events.len(), 1);
            let kept = MetricsLedger::checkpoint_snapshot(&path).unwrap().events;
            assert_eq!(kept.len(), 1);
            assert!(kept[0].timestamp.starts_with("2999"));
        }
    }

    #[test]
    fn only_our_own_unfinished_line_is_taken_back() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("metrics.jsonl");
        let ours = b"{\"timestamp\":\"now\"}\n";
        for (added, kept) in [
            (&ours[..9], ""),
            (&ours[..0], ""),
            (
                b"{\"timestamp\":\"other\"}\n",
                "{\"timestamp\":\"other\"}\n",
            ),
            (b"{\"timestamp\"{\"other", "{\"timestamp\"{\"other"),
        ] {
            std::fs::write(&path, [b"kept\n", added].concat()).unwrap();
            let mut file = std::fs::OpenOptions::new()
                .read(true)
                .append(true)
                .open(&path)
                .unwrap();
            take_back(&mut file, 5, ours).unwrap();
            let left = std::fs::read_to_string(&path).unwrap();
            assert_eq!(left, format!("kept\n{kept}"));
        }
    }

    #[test]
    fn staged_events_that_recording_would_refuse_never_reach_the_ledger() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("metrics.jsonl");
        let event = r#"{"timestamp":"2026-09-22T00:00:00Z","client":"codex","source":"rtk","input_bytes":2,"output_bytes":1,"failed_open":false}"#;
        let forged = event.replace("codex", "\\u001b[31mforged");
        let pending = pending_path(&path, true).unwrap().unwrap();
        std::fs::write(
            &pending,
            format!("{{\"header\":{{\"schema_version\":2}}}}\n{event}\n{forged}\n"),
        )
        .unwrap();

        for snapshot in [
            MetricsLedger::load_snapshot(&path).unwrap(),
            MetricsLedger::checkpoint_snapshot(&path).unwrap(),
            MetricsLedger::load(&path).unwrap(),
        ] {
            assert_eq!(snapshot.events.len(), 1);
            assert_eq!(snapshot.events[0].client, "codex");
        }
        let copies = std::fs::read_dir(root.path()).unwrap().filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_string_lossy().contains("corrupt")
        });
        assert_eq!(copies.count(), 1, "the refused line is kept beside it");
    }

    #[test]
    fn promoting_damaged_staged_events_keeps_a_copy_beside_the_ledger() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("metrics.jsonl");
        let event = r#"{"timestamp":"2026-09-22T00:00:00Z","client":"codex","source":"rtk","input_bytes":2,"output_bytes":1,"failed_open":false}"#;
        let staged =
            format!("{{\"header\":{{\"schema_version\":2}}}}\n{event}\n{{\"cut\n{event}\n");
        let pending = pending_path(&path, true).unwrap().unwrap();
        std::fs::write(&pending, &staged).unwrap();

        let ledger = MetricsLedger::checkpoint_snapshot(&path).unwrap();
        assert_eq!((ledger.events.len(), ledger.skipped_lines), (2, 1));
        assert!(!pending.exists());
        assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 2);
        let copies: Vec<_> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().contains("corrupt"))
            .collect();
        assert_eq!(copies.len(), 1);
        assert_eq!(std::fs::read_to_string(&copies[0]).unwrap(), staged);
    }

    /// Sandboxed agents can write to the staging folder, so nothing in it is trusted.
    #[test]
    fn a_planted_staging_file_changes_nothing_outside_and_hides_nothing() {
        let header = "{\"header\":{\"schema_version\":2}}\n";
        let event = "{\"timestamp\":\"2026-09-22T00:00:00Z\",\"client\":\"codex\",\"source\":\"rtk\",\"input_bytes\":2,\"output_bytes\":1,\"failed_open\":false}\n";
        for extension in ["jsonl", "batch"] {
            let root = tempfile::tempdir().unwrap();
            let path = root.path().join("metrics.jsonl");
            std::fs::write(&path, format!("{header}{event}")).unwrap();
            let staged = pending_path(&path, true)
                .unwrap()
                .unwrap()
                .with_extension(extension);

            let other = root.path().join("empty.txt");
            std::fs::write(&other, "").unwrap();
            for target in [&other, &path] {
                std::os::unix::fs::symlink(target, &staged).unwrap();
                let ledger = MetricsLedger::checkpoint_snapshot(&path).unwrap();
                assert_eq!(ledger.events.len(), 1);
                assert_eq!(std::fs::read(&other).unwrap(), b"");
                let _ = std::fs::remove_file(&staged);
            }

            for junk in ["not a ledger\n", "{\"header\":{\"schema_version\":99}}\n"] {
                std::fs::write(&staged, junk).unwrap();
                let seen = MetricsLedger::load_snapshot(&path).unwrap();
                assert_eq!((seen.events.len(), seen.skipped_lines), (1, 1));
                let saved = MetricsLedger::checkpoint_snapshot(&path).unwrap();
                assert_eq!((saved.events.len(), saved.skipped_lines), (1, 1));
                assert!(!staged.exists(), "it is set aside, with a copy");
            }
            let copies = std::fs::read_dir(root.path()).unwrap().filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().contains("corrupt")
            });
            assert_eq!(copies.count(), 2);
        }
    }

    #[test]
    fn two_staged_files_with_the_same_event_both_count() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("metrics.jsonl");
        let staged = pending_path(&path, true).unwrap().unwrap();
        let text = "{\"header\":{\"schema_version\":2}}\n{\"timestamp\":\"2026-09-22T00:00:00Z\",\"client\":\"codex\",\"source\":\"rtk\",\"input_bytes\":2,\"output_bytes\":1,\"failed_open\":false}\n";
        for count in [1, 2] {
            std::fs::write(&staged, text).unwrap();
            let ledger = MetricsLedger::checkpoint_snapshot(&path).unwrap();
            assert_eq!(ledger.events.len(), count);
        }
    }

    #[test]
    fn a_batch_left_by_a_crash_counts_once_after_other_batches() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("metrics.jsonl");
        let staged = pending_path(&path, true).unwrap().unwrap();
        let batch = staged.with_extension("batch");
        let text = "{\"header\":{\"schema_version\":2}}\n{\"timestamp\":\"2026-09-22T00:00:00Z\",\"client\":\"codex\",\"source\":\"rtk\",\"input_bytes\":2,\"output_bytes\":1,\"failed_open\":false}\n";
        // Saved, but not deleted: another link to the same file stands in for the crash.
        let left = root.path().join("left");
        std::fs::write(&batch, text).unwrap();
        std::fs::hard_link(&batch, &left).unwrap();
        let count = || {
            MetricsLedger::checkpoint_snapshot(&path)
                .unwrap()
                .events
                .len()
        };
        assert_eq!(count(), 1);
        std::fs::write(&staged, text).unwrap();
        assert_eq!(count(), 2);
        std::fs::rename(&left, &batch).unwrap();
        assert_eq!(count(), 2);
    }
}
