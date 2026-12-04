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
}

impl Default for MetricsLedger {
    fn default() -> Self {
        Self {
            schema_version: METRICS_SCHEMA_VERSION,
            events: Vec::new(),
            extra: serde_json::Map::new(),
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
        Self::snapshot_locked(path, writable)
    }

    fn snapshot_locked(path: &Path, persist: bool) -> io::Result<Self> {
        let mut ledger = Self::read_single_file(path, false)?;
        let Some(pending) = pending_path(path, false)? else {
            return Ok(ledger);
        };
        let batch = pending.with_extension("batch");
        // A sealed batch survives a restart between the durable save and unlink.
        // Its random ID is committed atomically with its events.
        for _ in 0..2 {
            if !batch.exists() && persist && pending.is_file() {
                let mut staged = Self::read_single_file(&pending, false)?;
                let mut nonce = [0u8; 16];
                getrandom::fill(&mut nonce).map_err(|e| io::Error::other(e.to_string()))?;
                staged
                    .extra
                    .insert("staging_batch".into(), hex::encode(nonce).into());
                staged.save(&pending)?;
                std::fs::rename(&pending, &batch)?;
            }
            if !batch.is_file() {
                break;
            }
            let staged = Self::read_single_file(&batch, false)?;
            let id = staged
                .extra
                .get("staging_batch")
                .and_then(|v| v.as_str())
                .ok_or_else(|| invalid_data("missing staging batch ID"))?;
            if ledger
                .extra
                .get("last_staging_batch")
                .and_then(|v| v.as_str())
                != Some(id)
            {
                ledger.extra.insert("last_staging_batch".into(), id.into());
                ledger.merge_events(staged.events);
                if persist {
                    ledger.save(path)?;
                }
            }
            if !persist {
                break;
            }
            std::fs::remove_file(&batch)?;
        }
        if pending.is_file() {
            ledger.merge_events(Self::read_single_file(&pending, false)?.events);
        }
        Ok(ledger)
    }

    fn merge_events(&mut self, events: Vec<MetricEvent>) {
        self.events.extend(events);
        self.events.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        trim_events(&mut self.events);
    }

    /// Reads a combined snapshot of two explicitly selected ledgers.
    /// Both files remain unchanged; callers must not persist the snapshot as an import.
    /// Locks are acquired in path order to serialize with writers without lock inversion.
    pub fn load_with_fallback(path: &Path, fallback: &Path) -> Result<Self, io::Error> {
        if path == fallback {
            let _lock = acquire_metrics_lock(path)?;
            return Self::read_single_file(path, false);
        }
        if path.with_extension("lock") == fallback.with_extension("lock") {
            return Err(invalid_data("metrics ledgers must use distinct lock paths"));
        }
        let (first, second) = if path < fallback {
            (path, fallback)
        } else {
            (fallback, path)
        };
        let _first_lock = acquire_metrics_lock(first)?;
        let _second_lock = acquire_metrics_lock(second)?;
        let mut ledger = Self::read_single_file(path, false)?;
        ledger
            .events
            .extend(Self::read_single_file(fallback, false)?.events);
        ledger.events.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        Ok(ledger)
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
                        let legacy = Self::load_single_file(&legacy_path)?;
                        if migrate {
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
        if content.is_empty() {
            return Ok(Self::default());
        }

        let content_str = std::str::from_utf8(&content)
            .map_err(|_| invalid_data("invalid utf-8 in metrics ledger"))?;
        let trimmed = content_str.trim();

        if trimmed.starts_with('{') && trimmed.contains("\"events\"") {
            #[derive(Deserialize)]
            struct LegacyLedger {
                schema_version: u32,
                #[serde(default)]
                events: Vec<MetricEvent>,
                #[serde(flatten)]
                extra: serde_json::Map<String, serde_json::Value>,
            }
            let legacy: LegacyLedger = serde_json::from_str(trimmed).map_err(invalid_data)?;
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
            });
        }

        let mut schema_version = METRICS_SCHEMA_VERSION;
        let mut extra = serde_json::Map::new();
        let mut events = Vec::new();

        let lines: Vec<&str> = content_str.lines().collect();
        for (idx, line) in lines.iter().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Ok(hdr) = serde_json::from_str::<HeaderLine>(line) {
                if hdr.header.schema_version > METRICS_SCHEMA_VERSION {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!(
                            "unsupported metrics schema version {}",
                            hdr.header.schema_version
                        ),
                    ));
                }
                schema_version = hdr.header.schema_version;
                extra = hdr.header.extra;
                continue;
            }
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(line) {
                if let Some(ver) = val.get("schema_version").and_then(|v| v.as_u64()) {
                    if ver as u32 > METRICS_SCHEMA_VERSION {
                        return Err(io::Error::new(
                            io::ErrorKind::Unsupported,
                            format!("unsupported metrics schema version {ver}"),
                        ));
                    }
                }
            }
            match serde_json::from_str::<MetricEvent>(line) {
                Ok(mut event) => {
                    event.timestamp = normalize_timestamp(&event.timestamp)?;
                    events.push(event);
                }
                Err(err) => {
                    // Only ignore an invalid line if it is the very last line of the file
                    // and at least one valid event or header was already parsed (interrupted write).
                    if idx == lines.len() - 1 && !events.is_empty() {
                        tracing::debug!(error = %err, "ignoring truncated trailing line in metrics ledger");
                    } else {
                        return Err(invalid_data(err));
                    }
                }
            }
        }

        Ok(Self {
            schema_version,
            events,
            extra,
        })
    }

    /// Appends an event and atomically records it into the ledger.
    pub fn append(&mut self, path: &Path, event: MetricEvent) -> Result<(), io::Error> {
        let mut event = event;
        event.timestamp = normalize_timestamp(&event.timestamp)?;
        validate_event(&event)?;
        let _lock = acquire_metrics_lock(path)?;
        let mut current = if path.exists() {
            Self::load(path)?
        } else {
            Self {
                extra: self.extra.clone(),
                ..Self::default()
            }
        };
        validate_append_boundary(path)?;
        current.events.push(event.clone());
        if trim_events(&mut current.events) || !path.exists() {
            current.save(path)?;
        } else {
            let is_legacy = std::fs::read_to_string(path)
                .map(|content| {
                    content.trim_start().starts_with('{') && content.contains("\"events\"")
                })
                .unwrap_or(false);
            if is_legacy {
                current.save(path)?;
            } else {
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)?;
                let mut line = serde_json::to_vec(&event).map_err(invalid_data)?;
                line.push(b'\n');
                file.write_all(&line)?;
                file.flush()?;
            }
        }
        *self = current;
        Ok(())
    }

    /// Loads, appends, and saves an event while holding the metrics lock.
    /// `lock_path` must equal `path.with_extension("lock")` so all mutations serialize.
    pub fn record(path: &Path, lock_path: &Path, event: MetricEvent) -> Result<(), io::Error> {
        validate_lock_path(path, lock_path)?;
        let mut ledger = Self::default();
        ledger.append(path, event)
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
            Self::default().append(&pending, event)?;
            return Ok(true);
        }
        let mut current = if path.exists() {
            Self::load(path)?
        } else {
            Self::default()
        };
        validate_append_boundary(path)?;
        current.events.push(event.clone());
        if trim_events(&mut current.events) || !path.exists() {
            current.save(path)?;
        } else {
            let is_legacy = std::fs::read_to_string(path)
                .map(|content| {
                    content.trim_start().starts_with('{') && content.contains("\"events\"")
                })
                .unwrap_or(false);
            if is_legacy {
                current.save(path)?;
            } else {
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)?;
                let mut line = serde_json::to_vec(&event).map_err(invalid_data)?;
                line.push(b'\n');
                file.write_all(&line)?;
                file.flush()?;
            }
        }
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
        let staged_removed = edit_pending(path, Some(&cutoff))?;
        if !path.exists() {
            return Ok(staged_removed);
        }
        let mut current = Self::load(path)?;
        validate_append_boundary(path)?;
        let before = current.events.len();
        current
            .events
            .retain(|event| event.timestamp.as_str() >= cutoff.as_str());
        current.save(path)?;
        *self = current;
        Ok(staged_removed + before - self.events.len())
    }

    /// Resets or prunes the active ledger after a caller's under-lock precondition check.
    pub(crate) fn edit_reviewed(
        path: &Path,
        cutoff: Option<&str>,
        check: impl FnOnce() -> Result<(), io::Error>,
    ) -> Result<usize, io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        check()?;
        let mut current = Self::snapshot_locked(path, true)?;
        let before = current.events.len();
        if let Some(cutoff) = cutoff {
            let cutoff = normalize_timestamp(cutoff)?;
            current
                .events
                .retain(|event| event.timestamp.as_str() >= cutoff.as_str());
        } else {
            current.events.clear();
        }
        // An explicit active snapshot prevents legacy fallback from resurrecting reset events.
        current.save(path)?;
        Ok(before - current.events.len() + edit_pending(path, cutoff)?)
    }

    /// Deletes the ledger if present.
    pub fn reset(path: &Path) -> Result<(), io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        if let Some(pending) = pending_path(path, false)? {
            for file in [pending.with_extension("batch"), pending] {
                if file.exists() {
                    std::fs::remove_file(file)?;
                }
            }
        }
        let _ = std::fs::remove_file(path.with_extension("json"));
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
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

fn invalid_data(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

// The canonical lock serializes every staging writer and reader.
fn edit_pending(path: &Path, cutoff: Option<&str>) -> io::Result<usize> {
    let Some(staged) = pending_path(path, false)?.filter(|p| p.is_file()) else {
        return Ok(0);
    };
    let mut ledger = MetricsLedger::read_single_file(&staged, false)?;
    let before = ledger.events.len();
    if let Some(cutoff) = cutoff {
        let cutoff = normalize_timestamp(cutoff)?;
        ledger.events.retain(|e| e.timestamp >= cutoff);
        ledger.save(&staged)?;
    } else {
        std::fs::remove_file(staged)?;
        return Ok(before);
    }
    Ok(before - ledger.events.len())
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

fn acquire_metrics_lock(path: &Path) -> io::Result<crate::state::lock::StateLock> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
    let lock = loop {
        match crate::state::lock::StateLock::acquire(&path.with_extension("lock")) {
            Ok(lock) => break lock,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "metrics lock acquisition timed out",
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            #[cfg(target_os = "macos")]
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                let lock_path = path.with_extension("lock");
                let file = std::fs::File::open(&lock_path)?;
                match crate::state::lock::StateLock::acquire_open_file(file, lock_path) {
                    Ok(lock) => break lock,
                    Err(e)
                        if e.kind() == io::ErrorKind::WouldBlock
                            && std::time::Instant::now() < deadline =>
                    {
                        std::thread::sleep(std::time::Duration::from_millis(5))
                    }
                    Err(e) => return Err(e),
                }
            }
            Err(error) => return Err(error),
        }
    };
    Ok(lock)
}

// Reads tolerate a final interrupted record for reporting; writes must not turn
// that tail into interior corruption or silently discard it on replacement.
fn validate_append_boundary(path: &Path) -> io::Result<()> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if content.trim_start().starts_with('{')
        && content.contains("\"events\"")
        && serde_json::from_str::<serde_json::Value>(&content).is_ok()
    {
        return Ok(());
    }
    let last = content.lines().rev().find(|line| !line.trim().is_empty());
    if !content.ends_with('\n')
        || last.is_none_or(|line| {
            serde_json::from_str::<HeaderLine>(line).is_err()
                && serde_json::from_str::<MetricEvent>(line).is_err()
        })
    {
        return Err(invalid_data(
            "metrics ledger has an unfinished trailing record; preserve or reset it before recording",
        ));
    }
    Ok(())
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
