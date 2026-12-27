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
        let children: Vec<_> = (0..40)
            .map(|_| record(root.path(), source).spawn().unwrap())
            .collect();
        for mut child in children {
            assert!(child.wait().unwrap().success());
        }
        let read = MetricsLedger::load_snapshot(&path).unwrap();
        assert_eq!((burst(&read), read.events.len()), (40, cap));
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
fn an_empty_ledger_counts_as_new_but_an_unfinished_one_does_not() {
    let root = TempDir::new().unwrap();
    let path = ledger(root.path(), "rtk", 0);
    std::fs::write(&path, "").unwrap();
    assert!(record(root.path(), "rtk").status().unwrap().success());
    let stored = std::fs::read_to_string(&path).unwrap();
    assert!(stored.starts_with("{\"header\":"), "{stored}");
    assert_eq!(MetricsLedger::load(&path).unwrap().events.len(), 1);

    for unfinished in ["\n", "\0\0\0\0", "{\"timestamp\":\""] {
        let content = stored.clone() + unfinished;
        let content = if unfinished == "\n" { "\n" } else { &content };
        std::fs::write(&path, content).unwrap();
        assert!(!record(root.path(), "rtk").status().unwrap().success());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
    }
}
