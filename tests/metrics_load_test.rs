//! Recording under load: bursts, trimming and an empty ledger.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use kedvio::metrics::{MAX_METRIC_EVENTS, MAX_TOOL_CALL_EVENTS, MetricEvent, MetricsLedger};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

fn event(source: &str, index: usize) -> MetricEvent {
    MetricEvent {
        timestamp: format!("2026-09-22T00:00:00.{index:09}Z"),
        client: "claude".into(),
        source: source.into(),
        tool: Some("bash".into()),
        command_category: Some("git".into()),
        input_bytes: 1000,
        output_bytes: 500,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: None,
        tool_failed: None,
    }
}

fn ledger(root: &Path, source: &str, events: usize) -> PathBuf {
    let path = root.join("metrics.jsonl");
    MetricsLedger {
        events: (0..events).map(|index| event(source, index)).collect(),
        ..MetricsLedger::default()
    }
    .save(&path)
    .unwrap();
    MetricsLedger::set_recording_enabled(&path, &path.with_extension("lock"), true).unwrap();
    path
}

fn record(root: &Path, source: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
    command
        .env("KEDVIO_ROOT", root)
        .env("HOME", root)
        .args(["metrics-record", "--source", source, "--tool", "burst"])
        .args(["--input-bytes", "2", "--output-bytes", "1"])
        .stderr(Stdio::null());
    command
}

fn burst(ledger: &MetricsLedger) -> usize {
    let new = |event: &&MetricEvent| event.tool.as_deref() == Some("burst");
    ledger.events.iter().filter(new).count()
}

#[test]
fn a_burst_of_hooks_at_the_caps_loses_nothing() {
    for (source, cap) in [("rtk", MAX_METRIC_EVENTS), ("mcp", MAX_TOOL_CALL_EVENTS)] {
        let root = TempDir::new().unwrap();
        let path = ledger(root.path(), source, cap);
        // Each waits at most half a second for its turn, and a test build is slow.
        let children: Vec<_> = (0..20)
            .map(|_| record(root.path(), source).spawn().unwrap())
            .collect();
        for mut child in children {
            assert!(child.wait().unwrap().success());
        }
        let read = MetricsLedger::load_snapshot(&path).unwrap();
        assert_eq!((burst(&read), read.events.len()), (20, cap));
    }
}

#[test]
fn the_file_is_trimmed_to_the_cap_once_it_is_well_past_it() {
    let root = TempDir::new().unwrap();
    let path = ledger(root.path(), "rtk", MAX_METRIC_EVENTS + 1_000);
    assert!(record(root.path(), "rtk").status().unwrap().success());
    let stored = MetricsLedger::load(&path).unwrap();
    assert_eq!(
        (stored.events.len(), burst(&stored)),
        (MAX_METRIC_EVENTS, 1)
    );
}

#[test]
fn an_empty_ledger_counts_as_new_and_half_a_line_is_dropped() {
    let root = TempDir::new().unwrap();
    let path = ledger(root.path(), "rtk", 0);
    std::fs::write(&path, "").unwrap();
    assert!(record(root.path(), "rtk").status().unwrap().success());
    let stored = std::fs::read_to_string(&path).unwrap();
    assert!(stored.starts_with("{\"header\":"), "{stored}");
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);

    for unfinished in ["\0\0\0\0", "{\"timestamp\":\""] {
        let content = stored.clone() + unfinished;
        std::fs::write(&path, &content).unwrap();
        let recorded = record(root.path(), "rtk").status().unwrap().success();
        assert!(recorded, "half a line stopped the recording");
        let ledger = MetricsLedger::load(&path).unwrap();
        assert_eq!((ledger.events.len(), ledger.skipped_lines), (2, 0));
        let copies = std::fs::read_dir(path.parent().unwrap()).unwrap().flatten();
        let copy = copies
            .map(|entry| entry.path())
            .find(|path| path.to_string_lossy().contains("metrics.corrupt."))
            .unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), content);
        std::fs::remove_file(copy).unwrap();
    }
}
