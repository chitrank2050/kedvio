//! Offline aggregate savings reporting.

use serde::Serialize;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};

/// Runs the local savings report with optional filters.
pub fn run(
    paths: &KedvioPaths,
    json: bool,
    source: Option<&str>,
    client: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
) -> Result<(), KedvioError> {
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
        .filter(|event| source.is_none_or(|value| event.source == value))
        .filter(|event| client.is_none_or(|value| event.client == value))
        .filter(|event| since.is_none_or(|value| event.timestamp.as_str() >= value))
        .filter(|event| until.is_none_or(|value| event.timestamp.as_str() <= value))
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
        println!("  Input bytes: {}", report.input_bytes);
        println!("  Output bytes: {}", report.output_bytes);
        println!("  Estimated bytes saved: {}", report.bytes_saved);
        println!("  Measured input tokens: {}", report.measured_input_tokens);
        println!(
            "  Measured output tokens: {}",
            report.measured_output_tokens
        );
        println!("  Failed open: {}", report.failed_open_events);
    }
    Ok(())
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
    /// Difference between input and output bytes.
    pub bytes_saved: u64,
    /// Measured input tokens, when available.
    pub measured_input_tokens: u64,
    /// Measured output tokens, when available.
    pub measured_output_tokens: u64,
    /// Number of events that used fail-open behavior.
    pub failed_open_events: usize,
}

impl SavingsReport {
    fn from_events(events: &[&MetricEvent]) -> Self {
        let input_bytes = events.iter().map(|event| event.input_bytes).sum();
        let output_bytes = events.iter().map(|event| event.output_bytes).sum();
        Self {
            event_count: events.len(),
            input_bytes,
            output_bytes,
            bytes_saved: input_bytes.saturating_sub(output_bytes),
            measured_input_tokens: events
                .iter()
                .filter_map(|event| event.measured_input_tokens)
                .sum(),
            measured_output_tokens: events
                .iter()
                .filter_map(|event| event.measured_output_tokens)
                .sum(),
            failed_open_events: events.iter().filter(|event| event.failed_open).count(),
        }
    }
}
