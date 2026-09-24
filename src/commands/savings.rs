//! Offline aggregate savings reporting.

use serde::Serialize;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

/// Runs the local savings report with optional filters.
#[allow(clippy::too_many_arguments)]
pub fn run(
    paths: &KedvioPaths,
    json: bool,
    source: Option<&str>,
    client: Option<&str>,
    tool: Option<&str>,
    category: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
) -> Result<(), KedvioError> {
    let since = normalize_filter_timestamp(since, "--since")?;
    let until = normalize_filter_timestamp(until, "--until")?;
    if matches!((&since, &until), (Some(start), Some(end)) if start > end) {
        return Err(KedvioError::Other(
            "--since must be earlier than or equal to --until".into(),
        ));
    }
    let (ledger_status, ledger) = load_report_ledger(&paths.metrics);
    let events: Vec<&MetricEvent> = ledger
        .events
        .iter()
        .filter(|event| {
            matches_filters(
                event,
                source,
                client,
                tool,
                category,
                since.as_deref(),
                until.as_deref(),
            )
        })
        .collect();
    let report = SavingsReport::from_events(&events).with_ledger_status(ledger_status);
    if json {
        println!("{}", report.render_json()?);
    } else {
        print!("{}", report.render_text());
    }
    Ok(())
}

fn load_report_ledger(path: &std::path::Path) -> (SavingsLedgerStatus, MetricsLedger) {
    match std::fs::metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (SavingsLedgerStatus::Missing, MetricsLedger::default())
        }
        Err(error) => {
            eprintln!("warning: savings ledger unavailable: {error}");
            (SavingsLedgerStatus::Unavailable, MetricsLedger::default())
        }
        Ok(_) => match MetricsLedger::load(path) {
            Ok(ledger) if ledger.events.is_empty() => (SavingsLedgerStatus::Empty, ledger),
            Ok(ledger) => (SavingsLedgerStatus::Available, ledger),
            Err(error) => {
                eprintln!("warning: savings ledger unavailable: {error}");
                let status = match error.kind() {
                    std::io::ErrorKind::Unsupported => SavingsLedgerStatus::Incompatible,
                    std::io::ErrorKind::InvalidData => SavingsLedgerStatus::Corrupt,
                    _ => SavingsLedgerStatus::Unavailable,
                };
                (status, MetricsLedger::default())
            }
        },
    }
}

fn format_optional_count(value: Option<u64>) -> String {
    value.map_or_else(|| "unavailable".into(), |count| count.to_string())
}

fn normalize_filter_timestamp(
    value: Option<&str>,
    flag: &str,
) -> Result<Option<String>, KedvioError> {
    value
        .map(|value| {
            let timestamp = OffsetDateTime::parse(value, &Rfc3339)
                .map_err(|_| KedvioError::Other(format!("{flag} must be an RFC 3339 timestamp")))?;
            timestamp
                .to_offset(UtcOffset::UTC)
                .format(&Rfc3339)
                .map_err(|error| KedvioError::Other(format!("invalid {flag} timestamp: {error}")))
        })
        .transpose()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::{SavingsLedgerStatus, load_report_ledger, normalize_filter_timestamp};

    #[test]
    fn date_filter_requires_rfc3339_and_normalizes_offset_to_utc() {
        assert_eq!(
            normalize_filter_timestamp(Some("2026-09-22T02:00:00+02:00"), "--since").unwrap(),
            Some("2026-09-22T00:00:00Z".into())
        );
        assert!(normalize_filter_timestamp(Some("not-a-date"), "--until").is_err());
    }

    #[test]
    fn ledger_loading_reports_missing_empty_corrupt_and_incompatible_states() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("metrics.json");
        assert_eq!(load_report_ledger(&path).0, SavingsLedgerStatus::Missing);

        std::fs::write(&path, r#"{"schema_version":2,"events":[]}"#).unwrap();
        assert_eq!(load_report_ledger(&path).0, SavingsLedgerStatus::Empty);

        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load_report_ledger(&path).0, SavingsLedgerStatus::Corrupt);

        std::fs::write(&path, r#"{"schema_version":99,"events":[]}"#).unwrap();
        assert_eq!(
            load_report_ledger(&path).0,
            SavingsLedgerStatus::Incompatible
        );
    }
}

/// Returns whether an event matches all supplied report filters.
pub fn matches_filters(
    event: &MetricEvent,
    source: Option<&str>,
    client: Option<&str>,
    tool: Option<&str>,
    category: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
) -> bool {
    source.is_none_or(|value| event.source == value)
        && client.is_none_or(|value| event.client == value)
        && tool.is_none_or(|value| event.tool.as_deref() == Some(value))
        && category.is_none_or(|value| event.command_category.as_deref() == Some(value))
        && since.is_none_or(|value| event.timestamp.as_str() >= value)
        && until.is_none_or(|value| event.timestamp.as_str() <= value)
}

/// Aggregate values displayed by the savings report.
#[derive(Debug, Serialize)]
pub struct SavingsReport {
    /// Availability of the local ledger used to build this report.
    pub ledger_status: SavingsLedgerStatus,
    /// Number of matching events.
    pub event_count: usize,
    /// Total input bytes.
    pub input_bytes: u64,
    /// Total output bytes.
    pub output_bytes: u64,
    /// Validated output savings; unavailable until a comparable output producer exists.
    pub bytes_saved: Option<u64>,
    /// Measured input tokens, when available.
    pub measured_input_tokens: Option<u64>,
    /// Measured output tokens, when available.
    pub measured_output_tokens: Option<u64>,
    /// Number of events that used fail-open behavior.
    pub failed_open_events: usize,
    /// Validated RTK output savings; command rewrite lengths are not output.
    pub rtk_bytes_saved: Option<u64>,
}

/// State of the local savings ledger when a report was generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavingsLedgerStatus {
    /// No ledger file exists.
    Missing,
    /// A valid ledger exists but has no events matching the filters.
    Empty,
    /// A valid ledger has matching events.
    Available,
    /// The ledger is malformed or violates its constraints.
    Corrupt,
    /// The ledger schema is newer than this Kedvio version supports.
    Incompatible,
    /// The ledger could not be read for another reason.
    Unavailable,
}

impl SavingsLedgerStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Empty => "empty",
            Self::Available => "available",
            Self::Corrupt => "corrupt",
            Self::Incompatible => "incompatible",
            Self::Unavailable => "unavailable",
        }
    }
}

impl SavingsReport {
    /// Builds a report from matching ledger events.
    pub fn from_events(events: &[&MetricEvent]) -> Self {
        let input_bytes = events
            .iter()
            .filter(|event| event.source != "rtk")
            .map(|event| event.input_bytes)
            .sum();
        let output_bytes = events
            .iter()
            .filter(|event| event.source != "rtk")
            .map(|event| event.output_bytes)
            .sum();
        Self {
            ledger_status: if events.is_empty() {
                SavingsLedgerStatus::Empty
            } else {
                SavingsLedgerStatus::Available
            },
            event_count: events.len(),
            input_bytes,
            output_bytes,
            bytes_saved: None,
            measured_input_tokens: aggregate_optional_counts(
                events.iter().map(|event| event.measured_input_tokens),
            ),
            measured_output_tokens: aggregate_optional_counts(
                events.iter().map(|event| event.measured_output_tokens),
            ),
            failed_open_events: events.iter().filter(|event| event.failed_open).count(),
            rtk_bytes_saved: None,
        }
    }

    /// Sets the ledger availability classification attached to this report.
    pub fn with_ledger_status(mut self, status: SavingsLedgerStatus) -> Self {
        self.ledger_status = status;
        self
    }

    /// Renders the human-readable offline report.
    pub fn render_text(&self) -> String {
        format!(
            "Kedvio Savings Report\n  Ledger: {}\n  Events: {}\n  Recorded input bytes (excluding RTK): {}\n  Recorded output bytes (excluding RTK): {}\n  Bytes saved: unavailable (no validated output comparison)\n  RTK bytes saved: unavailable (rewrite hook has no output)\n  Measured input tokens: {}\n  Measured output tokens: {}\n  Failed open: {}\n",
            self.ledger_status.as_str(),
            self.event_count,
            self.input_bytes,
            self.output_bytes,
            format_optional_count(self.measured_input_tokens),
            format_optional_count(self.measured_output_tokens),
            self.failed_open_events,
        )
    }

    /// Renders the machine-readable offline report as pretty JSON.
    pub fn render_json(&self) -> Result<String, KedvioError> {
        serde_json::to_string_pretty(self).map_err(|error| {
            KedvioError::Other(format!("failed to serialize savings report: {error}"))
        })
    }
}

fn aggregate_optional_counts(values: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    let mut measured = false;
    let total = values
        .flatten()
        .inspect(|_| measured = true)
        .fold(0_u64, u64::saturating_add);
    measured.then_some(total)
}
