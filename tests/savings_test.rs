//! Report aggregation and output-shape tests for local savings reporting.

#![allow(clippy::unwrap_used)]

use kedvio::commands::savings::{SavingsReport, matches_filters};
use kedvio::metrics::MetricEvent;

fn event(source: &str, client: &str, input: u64, output: u64, failed_open: bool) -> MetricEvent {
    MetricEvent {
        timestamp: "2026-09-22T00:00:00Z".into(),
        client: client.into(),
        source: source.into(),
        tool: Some(source.into()),
        command_category: Some("test".into()),
        input_bytes: input,
        output_bytes: output,
        measured_input_tokens: Some(input / 2),
        measured_output_tokens: Some(output / 2),
        failed_open,
    }
}

#[test]
fn table_report_aggregates_bytes_tokens_and_fail_open_events() {
    let first = event("rtk", "codex", 100, 40, false);
    let second = event("markitdown", "claude", 80, 20, true);
    let report = SavingsReport::from_events(&[&first, &second]);
    assert_eq!(report.event_count, 2);
    assert_eq!(report.input_bytes, 180);
    assert_eq!(report.output_bytes, 60);
    assert_eq!(report.bytes_saved, 120);
    assert_eq!(report.measured_input_tokens, 90);
    assert_eq!(report.measured_output_tokens, 30);
    assert_eq!(report.failed_open_events, 1);
}

#[test]
fn json_report_has_stable_machine_readable_shape() {
    let report = SavingsReport::from_events(&[]);
    let value = serde_json::to_value(report).unwrap();
    assert_eq!(value["event_count"], 0);
    assert_eq!(value["bytes_saved"], 0);
    assert_eq!(value["failed_open_events"], 0);
}

#[test]
fn empty_report_is_useful_and_never_negative() {
    let report = SavingsReport::from_events(&[]);
    assert_eq!(report.input_bytes, 0);
    assert_eq!(report.output_bytes, 0);
    assert_eq!(report.bytes_saved, 0);
}

#[test]
fn filters_match_source_client_and_date_range() {
    let event = event("rtk", "codex", 10, 5, false);
    assert!(matches_filters(
        &event,
        Some("rtk"),
        Some("codex"),
        Some("rtk"),
        Some("test"),
        Some("2026-01-01T00:00:00Z"),
        Some("2026-12-31T23:59:59Z")
    ));
    assert!(!matches_filters(
        &event,
        Some("markitdown"),
        None,
        None,
        None,
        None,
        None
    ));
}
