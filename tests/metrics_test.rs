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
        duration_ms: None,
        tool_failed: None,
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
fn command_categories_skip_directory_changes_assignments_and_wrappers() {
    for (command, category) in [
        ("cd /repo && git status", "git"),
        ("cd \"/a b\"; cd sub && cargo build", "cargo"),
        ("RUST_LOG=debug cargo test", "cargo"),
        ("sudo env FOO=1 /usr/bin/python3 -m pytest", "python"),
        ("time swift build", "swift"),
        ("rg --files | head", "search"),
        ("ls -la", "files"),
        ("./gradlew test", "build"),
        ("docker ps", "containers"),
        ("go test ./...", "go"),
        ("cd /repo | git status", "other"),
        ("cdx build", "other"),
        ("   ", "other"),
    ] {
        assert_eq!(command_category(command), category, "{command}");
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
fn hook_recording_requires_explicit_consent_and_disable_preserves_history() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let lock = path.with_extension("lock");

    assert!(
        !MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-22T00:00:00Z")).unwrap()
    );
    assert!(!path.exists());
    assert!(!MetricsLedger::recording_enabled(&path, &lock).unwrap());

    MetricsLedger::set_recording_enabled(&path, &lock, true).unwrap();
    assert!(MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-22T00:00:01Z")).unwrap());
    assert!(MetricsLedger::recording_enabled(&path, &lock).unwrap());
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);

    MetricsLedger::set_recording_enabled(&path, &lock, false).unwrap();
    assert!(
        !MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-22T00:00:02Z")).unwrap()
    );
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
}

#[test]
fn metrics_record_command_does_not_create_a_ledger_before_opt_in() {
    let temp = TempDir::new().unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(temp.path().to_path_buf());

    kedvio::commands::metrics::record(
        &paths,
        "markitdown",
        "markitdown",
        "codex",
        "document",
        12,
        8,
        false,
    )
    .unwrap();

    assert!(!paths.metrics.exists());
}

#[test]
fn metrics_record_command_surfaces_ledger_failures_to_its_supervisor() {
    let temp = TempDir::new().unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(temp.path().to_path_buf());
    MetricsLedger::set_recording_enabled(&paths.metrics, &paths.metrics_lock, true).unwrap();
    std::fs::create_dir(&paths.metrics).unwrap();

    let result = kedvio::commands::metrics::record(
        &paths,
        "markitdown",
        "markitdown",
        "codex",
        "document",
        12,
        8,
        false,
    );

    assert!(
        result.is_err(),
        "ledger failures must reach the hook supervisor"
    );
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
fn loading_legacy_unix_timestamps_normalizes_them_to_utc() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    std::fs::write(
        &path,
        r#"{"schema_version":1,"events":[{"timestamp":"1790035200","client":"codex","source":"rtk","input_bytes":10,"output_bytes":5,"failed_open":false}]}"#,
    )
    .unwrap();

    let ledger = MetricsLedger::load(&path).unwrap();
    assert_eq!(ledger.events[0].timestamp, "2026-09-22T00:00:00Z");
}

#[test]
fn recording_normalizes_offset_timestamps_to_utc() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();

    ledger
        .append(&path, event("2026-09-22T02:00:00+02:00"))
        .unwrap();

    assert_eq!(
        MetricsLedger::load(&path).unwrap().events[0].timestamp,
        "2026-09-22T00:00:00Z"
    );
}

#[test]
fn ledger_rejects_non_label_producer_metadata_without_writing() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();
    for invalid in ["", "../codex", "codex client", "Codex"] {
        let mut observation = event("2026-09-22T00:00:00Z");
        observation.client = invalid.into();
        assert_eq!(
            ledger.append(&path, observation).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        assert!(!path.exists());
    }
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
    assert!(MetricsLedger::load(&path).unwrap().events.is_empty());
}

#[test]
fn append_retains_only_the_newest_events() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger {
        events: (0..MAX_METRIC_EVENTS)
            .map(|index| event(&format!("2026-09-22T00:00:00.{index:09}Z")))
            .collect(),
        ..MetricsLedger::default()
    };
    std::fs::write(&path, serde_json::to_vec(&ledger).unwrap()).unwrap();
    ledger
        .append(&path, event("2026-09-22T00:00:00.000010000Z"))
        .unwrap();

    assert_eq!(ledger.events.len(), MAX_METRIC_EVENTS);
    assert_eq!(ledger.events[0].timestamp, "2026-09-22T00:00:00.000000001Z");
    assert_eq!(
        MetricsLedger::load(&path).unwrap().events.len(),
        MAX_METRIC_EVENTS
    );
}

#[test]
fn concurrent_records_preserve_every_successful_write() {
    let temp = TempDir::new().unwrap();
    let path = Arc::new(temp.path().join("metrics.json"));
    let lock = Arc::new(temp.path().join("metrics.lock"));
    let mut workers = Vec::new();
    for index in 0..8 {
        let path = Arc::clone(&path);
        let lock = Arc::clone(&lock);
        workers.push(std::thread::spawn(move || {
            let mut accepted = Vec::new();
            for event_index in 0..10 {
                let timestamp = format!(
                    "2026-09-22T00:00:00.{:09}Z",
                    index * 100 + event_index * 2 + 1
                );
                match MetricsLedger::record(&path, &lock, event(&timestamp)) {
                    Ok(()) => accepted.push(timestamp),
                    Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::TimedOut),
                }
            }
            accepted
        }));
    }
    let mut accepted = Vec::new();
    for worker in workers {
        accepted.extend(worker.join().unwrap());
    }
    assert!(!accepted.is_empty());
    let mut persisted: Vec<_> = MetricsLedger::load(&path)
        .unwrap()
        .events
        .into_iter()
        .map(|item| item.timestamp)
        .collect();
    accepted.sort();
    persisted.sort();
    assert_eq!(persisted, accepted);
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
        ledger
            .append(&path, event("2026-09-23T00:00:00Z"))
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::TimedOut
    );
    assert_eq!(
        ledger
            .prune_before(&path, "2026-09-23T00:00:00Z")
            .unwrap_err()
            .kind(),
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

#[test]
fn concurrent_pruning_preserves_all_new_records() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut initial = MetricsLedger::default();
    initial
        .append(&path, event("2026-01-01T00:00:00Z"))
        .unwrap();
    let barrier = std::sync::Barrier::new(3);
    std::thread::scope(|scope| {
        for client in ["codex", "claude"] {
            let path = &path;
            let barrier = &barrier;
            scope.spawn(move || {
                barrier.wait();
                for _ in 0..20 {
                    let mut observation = event("2026-09-22T00:00:00Z");
                    observation.client = client.into();
                    MetricsLedger::record(path, &path.with_extension("lock"), observation).unwrap();
                }
            });
        }
        barrier.wait();
        for _ in 0..20 {
            initial.prune_before(&path, "2026-09-01T00:00:00Z").unwrap();
        }
    });
    let ledger = MetricsLedger::load(&path).unwrap();
    assert_eq!(ledger.events.len(), 40);
    for client in ["codex", "claude"] {
        assert_eq!(
            ledger
                .events
                .iter()
                .filter(|item| item.client == client)
                .count(),
            20
        );
    }
}

#[test]
fn corrupt_and_truncated_ledgers_are_preserved_until_explicit_reset() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    for content in ["not json", "{\"schema_version\":1,\"events\":["] {
        std::fs::write(&path, content).unwrap();
        let mut stale = MetricsLedger::default();
        assert!(MetricsLedger::load(&path).is_err());
        assert!(stale.append(&path, event("2026-09-22T00:00:00Z")).is_err());
        assert!(stale.prune_before(&path, "2026-09-01T00:00:00Z").is_err());
        MetricsLedger::record_best_effort(
            &path,
            &path.with_extension("lock"),
            event("2026-09-22T00:00:00Z"),
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
        MetricsLedger::reset(&path).unwrap();
        stale.append(&path, event("2026-09-23T00:00:00Z")).unwrap();
        assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
    }
}

#[test]
fn abandoned_partial_temporary_file_does_not_replace_committed_ledger() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let mut ledger = MetricsLedger::default();
    ledger.append(&path, event("2026-09-22T00:00:00Z")).unwrap();
    // Simulate a writer stopping before atomic rename; this is not a process-kill test.
    let abandoned = temp.path().join(".kedvio-write-abandoned");
    std::fs::write(&abandoned, b"{\"schema_version\":1,").unwrap();
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
    ledger.append(&path, event("2026-09-23T00:00:00Z")).unwrap();
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 2);
    assert_eq!(
        std::fs::read(&abandoned).unwrap(),
        b"{\"schema_version\":1,"
    );
}

#[test]
fn concurrent_reset_and_append_have_a_serializable_result() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    for _ in 0..10 {
        let mut stale = MetricsLedger::default();
        MetricsLedger::reset(&path).unwrap();
        stale.append(&path, event("2026-01-01T00:00:00Z")).unwrap();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                barrier.wait();
                MetricsLedger::reset(&path).unwrap();
            });
            barrier.wait();
            stale.append(&path, event("2026-09-22T00:00:00Z")).unwrap();
        });
        let ledger = MetricsLedger::load(&path).unwrap();
        // Reset may run before or after append, but old events can never survive.
        assert!(ledger.events.len() <= 1);
        assert!(
            ledger
                .events
                .iter()
                .all(|item| item.timestamp == "2026-09-22T00:00:00Z")
        );
    }
}

#[test]
fn jsonl_stream_loading_and_trailing_partial_line_tolerance() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.jsonl");

    // Line 1: valid header, Line 2: valid event, Line 3: truncated broken JSON line
    let content = format!(
        "{{\"header\":{{\"schema_version\":2}}}}\n{}\n{{\"timestamp\":\"2026-09-22T00:00:02Z\",\"cli",
        serde_json::to_string(&event("2026-09-22T00:00:01Z")).unwrap()
    );
    std::fs::write(&path, content).unwrap();

    let ledger = MetricsLedger::load(&path).unwrap();
    assert_eq!(ledger.events.len(), 1);
    assert_eq!(ledger.events[0].timestamp, "2026-09-22T00:00:01Z");
}

#[test]
fn legacy_metrics_json_migrates_to_jsonl_on_load() {
    let temp = TempDir::new().unwrap();
    let legacy = temp.path().join("metrics.json");
    let jsonl = temp.path().join("metrics.jsonl");

    std::fs::write(
        &legacy,
        r#"{"schema_version":2,"events":[{"timestamp":"2026-09-22T00:00:00Z","client":"codex","source":"rtk","input_bytes":100,"output_bytes":40,"failed_open":false}]}"#,
    )
    .unwrap();

    // Loading the .jsonl path when it doesn't exist yet will load and migrate .json
    let ledger = MetricsLedger::load(&jsonl).unwrap();
    assert_eq!(ledger.events.len(), 1);
    assert_eq!(ledger.events[0].client, "codex");
    assert!(jsonl.exists());
    assert!(!legacy.exists());
}

#[test]
fn best_effort_record_preserves_state_when_primary_is_unwritable() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.jsonl");
    let lock = path.with_extension("lock");
    MetricsLedger::set_recording_enabled(&path, &lock, true).unwrap();
    std::fs::create_dir(&path).unwrap();
    MetricsLedger::record_best_effort_if_enabled(&path, &lock, event("2026-09-22T12:34:56Z"));
    assert!(path.is_dir());
    assert!(path.with_extension("enabled").is_file());
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 3);
}

#[test]
fn recording_after_a_damaged_end_keeps_the_history_and_a_copy() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.jsonl");
    let lock = path.with_extension("lock");
    MetricsLedger::record(&path, &lock, event("2026-09-22T00:00:00Z")).unwrap();
    let committed = std::fs::read(&path).unwrap();
    // Complete in every way but its time.
    let bad_time = String::from_utf8(committed.clone()).unwrap();
    let bad_time = bad_time
        .lines()
        .last()
        .unwrap()
        .replace("2026-09-22", "yesterday")
        + "\n";
    let bad_time = bad_time.into_bytes();
    for tail in [
        b"{\"timestamp\":".as_slice(),
        b"{}\n",
        b"{\"timestamp\":\"1\"}\n",
        &bad_time,
    ] {
        let mut original = committed.clone();
        original.extend_from_slice(tail);
        std::fs::write(&path, &original).unwrap();
        MetricsLedger::record(&path, &lock, event("2026-09-23T00:00:00Z")).unwrap();
        let ledger = MetricsLedger::load(&path).unwrap();
        assert_eq!((ledger.events.len(), ledger.skipped_lines), (2, 0));
        let copy = std::fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.to_string_lossy().contains(".corrupt."))
            .unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), original);
        std::fs::remove_file(copy).unwrap();
    }
}

#[cfg(target_os = "macos")]
#[test]
fn read_only_recording_lock_preserves_consent_and_visible_history() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("metrics.jsonl");
    let lock = path.with_extension("lock");
    MetricsLedger::set_recording_enabled(&path, &lock, true).unwrap();
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o400)).unwrap();
    assert!(MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-01T00:00:00Z")).unwrap());
    assert_eq!(MetricsLedger::load_snapshot(&path).unwrap().events.len(), 1);
    std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o600)).unwrap();
    for _ in 0..2 {
        assert_eq!(
            MetricsLedger::checkpoint_snapshot(&path)
                .unwrap()
                .events
                .len(),
            1
        );
        assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);
    }
    MetricsLedger::set_recording_enabled(&path, &lock, false).unwrap();
    assert!(
        !MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-02T00:00:00Z")).unwrap()
    );
    MetricsLedger::set_recording_enabled(&path, &lock, true).unwrap();
    MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-03T00:00:00Z")).unwrap();
    assert_eq!(MetricsLedger::load_snapshot(&path).unwrap().events.len(), 2);
    assert_eq!(
        MetricsLedger::default()
            .prune_before(&path, "2026-09-02T00:00:00Z")
            .unwrap(),
        1
    );
    MetricsLedger::reset(&path).unwrap();
    assert!(
        MetricsLedger::load_snapshot(&path)
            .unwrap()
            .events
            .is_empty()
    );
}

#[test]
fn recording_gets_its_turn_between_back_to_back_prunes() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.json");
    let recent = "2026-09-22T00:00:00Z";
    MetricsLedger::record(&path, &path.with_extension("lock"), event(recent)).unwrap();
    let done = std::sync::atomic::AtomicBool::new(false);
    let results: Vec<_> = std::thread::scope(|scope| {
        scope.spawn(|| {
            // The lock is free only for an instant between two prunes.
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = MetricsLedger::default().prune_before(&path, "2026-09-01T00:00:00Z");
            }
        });
        let results = (0..40)
            .map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                MetricsLedger::record(&path, &path.with_extension("lock"), event(recent))
            })
            .collect();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        results
    });
    let failed: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 41);
}
