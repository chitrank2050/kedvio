//! Explicit combined snapshots serialize writers without consuming either ledger.

#![allow(clippy::unwrap_used)]

use kedvio::metrics::{MetricEvent, MetricsLedger};
use kedvio::state::lock::StateLock;
use tempfile::TempDir;

fn event(timestamp: u64) -> MetricEvent {
    MetricEvent {
        timestamp: timestamp.to_string(),
        client: "codex".into(),
        source: "rtk".into(),
        tool: None,
        command_category: None,
        input_bytes: 100,
        output_bytes: 40,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: None,
        tool_failed: None,
    }
}

#[test]
fn fallback_merge_respects_both_locks_and_preserves_files_when_blocked() {
    let temp = TempDir::new().unwrap();
    let primary = temp.path().join("primary.jsonl");
    let fallback = temp.path().join("fallback.jsonl");
    MetricsLedger::record(&primary, &primary.with_extension("lock"), event(1)).unwrap();
    MetricsLedger::record(&fallback, &fallback.with_extension("lock"), event(2)).unwrap();
    let original = std::fs::read(&primary).unwrap();
    let pending = std::fs::read(&fallback).unwrap();
    let mut lock = StateLock::acquire(&fallback.with_extension("lock")).unwrap();
    assert!(MetricsLedger::load_with_fallback(&primary, &fallback).is_err());
    assert_eq!(std::fs::read(&primary).unwrap(), original);
    assert_eq!(std::fs::read(&fallback).unwrap(), pending);
    lock.release().unwrap();
    assert_eq!(
        MetricsLedger::load_with_fallback(&primary, &fallback)
            .unwrap()
            .events
            .len(),
        2
    );
    assert!(fallback.with_extension("lock").exists());
    assert_eq!(std::fs::read(&primary).unwrap(), original);
    assert_eq!(std::fs::read(&fallback).unwrap(), pending);
}

#[test]
fn identical_legitimate_observations_are_not_deduplicated() {
    let temp = TempDir::new().unwrap();
    let primary = temp.path().join("primary.jsonl");
    let fallback = temp.path().join("fallback.jsonl");
    MetricsLedger::record(&primary, &primary.with_extension("lock"), event(1)).unwrap();
    MetricsLedger::record(&fallback, &fallback.with_extension("lock"), event(1)).unwrap();
    assert_eq!(
        MetricsLedger::load_with_fallback(&primary, &fallback)
            .unwrap()
            .events
            .len(),
        2
    );
}

#[test]
fn concurrent_primary_and_fallback_writers_survive_merging() {
    let temp = TempDir::new().unwrap();
    let primary = temp.path().join("primary.jsonl");
    let fallback = temp.path().join("fallback.jsonl");
    let handles: Vec<_> = [primary.clone(), fallback.clone()]
        .into_iter()
        .enumerate()
        .map(|(batch, path)| {
            std::thread::spawn(move || {
                for i in 0..30 {
                    MetricsLedger::record(
                        &path,
                        &path.with_extension("lock"),
                        event((batch * 30 + i) as u64),
                    )
                    .unwrap();
                }
            })
        })
        .collect();
    for _ in 0..30 {
        MetricsLedger::load_with_fallback(&primary, &fallback).unwrap();
    }
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(
        MetricsLedger::load_with_fallback(&primary, &fallback)
            .unwrap()
            .events
            .len(),
        60
    );
}

#[test]
fn legacy_snapshot_does_not_migrate_or_delete_inputs() {
    let temp = TempDir::new().unwrap();
    let primary = temp.path().join("primary.jsonl");
    let legacy = primary.with_extension("json");
    let mut ledger = MetricsLedger::default();
    ledger.events.push(event(1));
    let original = serde_json::to_vec(&ledger).unwrap();
    std::fs::write(&legacy, &original).unwrap();
    let fallback = temp.path().join("fallback.jsonl");
    assert_eq!(
        MetricsLedger::load_with_fallback(&primary, &fallback)
            .unwrap()
            .events
            .len(),
        1
    );
    assert_eq!(std::fs::read(&legacy).unwrap(), original);
    assert!(!primary.exists());
}
