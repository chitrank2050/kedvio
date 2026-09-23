//! Optional local savings metrics ledger.

use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Current metrics ledger schema.
pub const METRICS_SCHEMA_VERSION: u32 = 1;

/// Maximum number of aggregate events retained in the local ledger.
pub const MAX_METRIC_EVENTS: usize = 10_000;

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
}

/// Classifies a command without retaining its arguments or content.
pub fn command_category(command: &str) -> &'static str {
    let command = command.trim_start();
    if command.starts_with("cargo ") {
        "cargo"
    } else if command.starts_with("git ") {
        "git"
    } else if command.starts_with("npm ") || command.starts_with("pnpm ") {
        "package-manager"
    } else if command.starts_with("python ") || command.starts_with("python3 ") {
        "python"
    } else {
        "other"
    }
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
    /// Loads a ledger, returning an empty one when the file does not exist.
    pub fn load(path: &Path) -> Result<Self, io::Error> {
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let mut content = Vec::new();
        file.take(MAX_METRICS_BYTES as u64 + 1)
            .read_to_end(&mut content)?;
        if content.len() > MAX_METRICS_BYTES {
            return Err(invalid_data("metrics ledger exceeds size limit"));
        }
        let ledger: Self = serde_json::from_slice(&content).map_err(invalid_data)?;
        migrate(ledger)
    }

    /// Appends an event and atomically replaces the ledger.
    /// Reloads persisted events under the adjacent `.lock` file before mutation.
    pub fn append(&mut self, path: &Path, event: MetricEvent) -> Result<(), io::Error> {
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
        current.events.push(event);
        if current.events.len() > MAX_METRIC_EVENTS {
            let excess = current.events.len() - MAX_METRIC_EVENTS;
            current.events.drain(..excess);
        }
        current.save(path)?;
        *self = current;
        Ok(())
    }

    /// Loads, appends, and saves an event while holding the metrics lock.
    /// `lock_path` must equal `path.with_extension("lock")` so all mutations serialize.
    pub fn record(path: &Path, lock_path: &Path, event: MetricEvent) -> Result<(), io::Error> {
        if lock_path != path.with_extension("lock") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "metrics lock must be adjacent to the ledger with a .lock extension",
            ));
        }
        let mut ledger = Self::default();
        ledger.append(path, event)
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
        let mut current = Self::load(path)?;
        let before = current.events.len();
        current
            .events
            .retain(|event| event.timestamp.as_str() >= cutoff);
        current.save(path)?;
        *self = current;
        Ok(before - self.events.len())
    }

    /// Deletes the ledger if present.
    pub fn reset(path: &Path) -> Result<(), io::Error> {
        let _lock = acquire_metrics_lock(path)?;
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    fn save(&self, path: &Path) -> Result<(), io::Error> {
        let rendered = serde_json::to_vec_pretty(self).map_err(invalid_data)?;
        if rendered.len() > MAX_METRICS_BYTES {
            return Err(invalid_data("metrics ledger exceeds size limit"));
        }
        crate::config::atomic_write(path, &rendered)
    }
}

fn migrate(mut ledger: MetricsLedger) -> Result<MetricsLedger, io::Error> {
    if ledger.schema_version > METRICS_SCHEMA_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "unsupported metrics schema version {}",
                ledger.schema_version
            ),
        ));
    }
    ledger.schema_version = METRICS_SCHEMA_VERSION;
    Ok(ledger)
}

fn invalid_data(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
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
            Err(error) => return Err(error),
        }
    };
    Ok(lock)
}

fn validate_event(event: &MetricEvent) -> io::Result<()> {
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
