//! Tests for the optional local metrics ledger.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::metrics::{METRICS_SCHEMA_VERSION, MetricEvent, MetricsLedger};
use tempfile::TempDir;

fn event(timestamp: &str) -> MetricEvent {
    MetricEvent {
        timestamp: timestamp.to_string(),
        client: "codex".to_string(),
        source: "rtk".to_string(),
        input_bytes: 100,
        output_bytes: 40,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
    }
}

#[test]
fn ledger_round_trips_and_preserves_unknown_fields() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();
    ledger
        .extra
        .insert("future".into(), serde_json::json!({"enabled": true}));
    ledger.append(&path, event("2026-09-22T00:00:00Z")).unwrap();

    let loaded = MetricsLedger::load(&path).unwrap();
    assert_eq!(loaded.schema_version, METRICS_SCHEMA_VERSION);
    assert_eq!(loaded.events.len(), 1);
    assert_eq!(loaded.extra["future"]["enabled"], true);
}

#[test]
fn ledger_rejects_future_schema_without_overwriting() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    std::fs::write(&path, r#"{"schema_version":99,"events":[]}"#).unwrap();

    let error = MetricsLedger::load(&path).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unsupported metrics schema version")
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        r#"{"schema_version":99,"events":[]}"#
    );
}

#[test]
fn prune_and_reset_are_idempotent() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();
    ledger.append(&path, event("2026-01-01T00:00:00Z")).unwrap();
    ledger.append(&path, event("2026-09-22T00:00:00Z")).unwrap();

    assert_eq!(
        ledger.prune_before(&path, "2026-09-01T00:00:00Z").unwrap(),
        1
    );
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
    MetricsLedger::reset(&path).unwrap();
    MetricsLedger::reset(&path).unwrap();
    assert!(!path.exists());
}
