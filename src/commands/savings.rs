//! Offline aggregate savings reporting.

use serde::Serialize;

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};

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
        .filter(|event| matches_filters(event, source, client, tool, category, since, until))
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
        println!("  RTK bytes saved: {}", report.rtk_bytes_saved);
        println!("  Measured input tokens: {}", report.measured_input_tokens);
        println!(
            "  Measured output tokens: {}",
            report.measured_output_tokens
        );
        println!("  Failed open: {}", report.failed_open_events);
    }
    Ok(())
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
    /// Difference between input and output bytes.
    pub bytes_saved: u64,
    /// Measured input tokens, when available.
    pub measured_input_tokens: u64,
    /// Measured output tokens, when available.
    pub measured_output_tokens: u64,
    /// Number of events that used fail-open behavior.
    pub failed_open_events: usize,
    /// Bytes saved by RTK events.
    pub rtk_bytes_saved: u64,
}

impl SavingsReport {
    /// Builds a report from matching ledger events.
    pub fn from_events(events: &[&MetricEvent]) -> Self {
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
            rtk_bytes_saved: events
                .iter()
                .filter(|event| event.source == "rtk")
                .map(|event| event.input_bytes.saturating_sub(event.output_bytes))
                .sum(),
        }
    }
}
