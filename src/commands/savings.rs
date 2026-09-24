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
    let ledger = match MetricsLedger::load(&paths.metrics) {
        Ok(ledger) => ledger,
        Err(error) => {
            eprintln!("warning: savings ledger unavailable: {error}");
            MetricsLedger::default()
        }
    };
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
    let report = SavingsReport::from_events(&events);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|error| {
                KedvioError::Other(format!("failed to serialize savings report: {error}"))
            })?
        );
    } else {
        println!("Kedvio Savings Report");
        println!("  Events: {}", report.event_count);
        println!(
            "  Recorded input bytes (excluding RTK): {}",
            report.input_bytes
        );
        println!(
            "  Recorded output bytes (excluding RTK): {}",
            report.output_bytes
        );
        println!("  Bytes saved: unavailable (no validated output comparison)");
        println!("  RTK bytes saved: unavailable (rewrite hook has no output)");
        println!(
            "  Measured input tokens: {}",
            format_optional_count(report.measured_input_tokens)
        );
        println!(
            "  Measured output tokens: {}",
            format_optional_count(report.measured_output_tokens)
        );
        println!("  Failed open: {}", report.failed_open_events);
    }
    Ok(())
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
    use super::normalize_filter_timestamp;

    #[test]
    fn date_filter_requires_rfc3339_and_normalizes_offset_to_utc() {
        assert_eq!(
            normalize_filter_timestamp(Some("2026-09-22T02:00:00+02:00"), "--since").unwrap(),
            Some("2026-09-22T00:00:00Z".into())
        );
        assert!(normalize_filter_timestamp(Some("not-a-date"), "--until").is_err());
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
}

fn aggregate_optional_counts(values: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    let mut measured = false;
    let total = values
        .flatten()
        .inspect(|_| measured = true)
        .fold(0_u64, u64::saturating_add);
    measured.then_some(total)
}
