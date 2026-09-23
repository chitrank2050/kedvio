//! Tests for the optional local metrics ledger.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::metrics::{
    MAX_METRIC_EVENTS, METRICS_SCHEMA_VERSION, MetricEvent, MetricsLedger, command_category,
};
use std::sync::Arc;
use tempfile::TempDir;

fn event(timestamp: &str) -> MetricEvent {
    MetricEvent {
        timestamp: timestamp.to_string(),
        client: "codex".to_string(),
        source: "rtk".to_string(),
        tool: Some("rtk".to_string()),
        command_category: Some("cargo".to_string()),
        input_bytes: 100,
        output_bytes: 40,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
    }
}

#[test]
fn command_categories_never_include_arguments() {
    assert_eq!(command_category("cargo test --package secret"), "cargo");
    assert_eq!(command_category("git status"), "git");
    assert_eq!(command_category("pnpm test"), "package-manager");
    assert_eq!(command_category("unknown --secret"), "other");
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

#[test]
fn append_retains_only_the_newest_events() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger {
        events: (0..MAX_METRIC_EVENTS)
            .map(|index| event(&format!("2026-09-22T00:00:{index:05}Z")))
            .collect(),
        ..MetricsLedger::default()
    };
    std::fs::write(&path, serde_json::to_vec(&ledger).unwrap()).unwrap();
    ledger
        .append(&path, event("2026-09-22T00:00:10000Z"))
        .unwrap();

    assert_eq!(ledger.events.len(), MAX_METRIC_EVENTS);
    assert_eq!(ledger.events[0].timestamp, "2026-09-22T00:00:00001Z");
    assert_eq!(
        MetricsLedger::load(&path).unwrap().events.len(),
        MAX_METRIC_EVENTS
    );
}

#[test]
fn concurrent_records_are_serialized_without_losing_events() {
    let temp = TempDir::new().unwrap();
    let path = Arc::new(temp.path().join("metrics.json"));
    let lock = Arc::new(temp.path().join("metrics.lock"));
    let mut workers = Vec::new();
    for index in 0..8 {
        let path = Arc::clone(&path);
        let lock = Arc::clone(&lock);
        workers.push(std::thread::spawn(move || {
            for event_index in 0..10 {
                MetricsLedger::record(
                    &path,
                    &lock,
                    event(&format!("2026-09-22T00:00:{index:02}{event_index:02}Z")),
                )
                .unwrap();
            }
        }));
    }
    for worker in workers {
        worker.join().unwrap();
    }
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 80);
}

#[test]
fn best_effort_record_ignores_unwritable_ledger() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    std::fs::create_dir(&path).unwrap();
    let lock = temp.path().join("metrics.lock");
    MetricsLedger::record_best_effort(&path, &lock, event("2026-09-22T00:00:00Z"));
    assert!(path.is_dir());
}

#[test]
fn record_times_out_when_metrics_lock_is_held() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let lock_path = temp.path().join("metrics.lock");
    let _lock = kedvio::state::lock::StateLock::acquire(&lock_path).unwrap();
    let error =
        MetricsLedger::record(&path, &lock_path, event("2026-09-22T00:00:00Z")).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
}

#[test]
fn stale_handles_preserve_new_records_and_do_not_resurrect_reset_events() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut first = MetricsLedger::default();
    let mut stale = MetricsLedger::default();
    first.append(&path, event("2026-01-01T00:00:00Z")).unwrap();
    stale.append(&path, event("2026-09-22T00:00:00Z")).unwrap();
    assert_eq!(
        first.prune_before(&path, "2026-09-01T00:00:00Z").unwrap(),
        1
    );
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
    MetricsLedger::reset(&path).unwrap();
    stale.append(&path, event("2026-09-23T00:00:00Z")).unwrap();
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
}

#[test]
fn lifecycle_mutations_time_out_without_changing_disk() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();
    ledger.append(&path, event("2026-09-22T00:00:00Z")).unwrap();
    let original = std::fs::read(&path).unwrap();
    let _lock = kedvio::state::lock::StateLock::acquire(&path.with_extension("lock")).unwrap();
    assert_eq!(
        ledger.append(&path, event("later")).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    assert_eq!(
        ledger.prune_before(&path, "later").unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    assert_eq!(
        MetricsLedger::reset(&path).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
fn oversized_event_preserves_disk_and_in_memory_state() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();
    ledger.append(&path, event("2026-09-22T00:00:00Z")).unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut oversized = event("2026-09-23T00:00:00Z");
    oversized.source = "x".repeat(kedvio::metrics::MAX_METRIC_EVENT_BYTES + 1);
    assert_eq!(
        ledger.append(&path, oversized).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    assert_eq!(ledger.events.len(), 1);
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

#[test]
fn oversized_ledger_fails_open_without_replacement() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let file = std::fs::File::create(&path).unwrap();
    let size = kedvio::metrics::MAX_METRICS_BYTES as u64 + 1;
    file.set_len(size).unwrap();
    assert!(
        MetricsLedger::load(&path)
            .unwrap_err()
            .to_string()
            .contains("size limit")
    );
    MetricsLedger::record_best_effort(
        &path,
        &path.with_extension("lock"),
        event("2026-09-22T00:00:00Z"),
    );
    assert_eq!(std::fs::metadata(&path).unwrap().len(), size);
}
