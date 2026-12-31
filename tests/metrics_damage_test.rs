//! A damaged ledger line costs that line only: reports, recording, compaction and repair.
#![allow(clippy::unwrap_used)]

use kedvio::metrics::{MAX_METRIC_EVENTS, MetricEvent, MetricsLedger};
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const HEADER: &str = "{\"header\":{\"schema_version\":2,\"future\":\"kept\"}}\n";
const DAMAGE: &str = "{\"timestamp\":\"2026-09-22T00:00:01Z\",\"cli{\"events\"\n";

fn event(timestamp: &str) -> MetricEvent {
    serde_json::from_value(serde_json::json!({
        "timestamp": timestamp, "client": "codex", "source": "markitdown",
        "input_bytes": 100, "output_bytes": 40, "failed_open": false,
    }))
    .unwrap()
}

fn line(timestamp: &str) -> String {
    serde_json::to_string(&event(timestamp)).unwrap() + "\n"
}

/// Header, one event, one damaged line, one event.
fn damaged() -> String {
    format!(
        "{HEADER}{}{DAMAGE}{}",
        line("2026-09-22T00:00:00Z"),
        line("2026-09-22T00:00:02Z")
    )
}

fn ledger(root: &TempDir, content: impl AsRef<[u8]>) -> PathBuf {
    let path = root.path().join("metrics.jsonl");
    std::fs::write(&path, content).unwrap();
    path
}

fn backups(root: &Path) -> Vec<Vec<u8>> {
    std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().contains("metrics.corrupt."))
        .map(|path| std::fs::read(path).unwrap())
        .collect()
}

fn savings(root: &TempDir, json: bool) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
    command.env("KEDVIO_ROOT", root.path()).arg("savings");
    if json {
        command.arg("--json");
    }
    let output = command.output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn report(root: &TempDir) -> serde_json::Value {
    serde_json::from_str(&savings(root, true)).unwrap()
}

#[test]
fn savings_reads_around_a_damaged_interior_line_and_counts_it() {
    let root = TempDir::new().unwrap();
    let path = ledger(&root, damaged());
    let value = report(&root);
    assert_eq!(value["ledger_status"], "available");
    assert_eq!(value["event_count"], 2);
    assert_eq!(value["ledger_skipped_lines"], 1);
    assert!(savings(&root, false).contains("Damaged metrics lines skipped: 1"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), damaged());

    ledger(&root, format!("{HEADER}{}", line("2026-09-22T00:00:00Z")));
    assert!(report(&root).get("ledger_skipped_lines").is_none());
}

#[test]
fn savings_skips_lines_with_invalid_utf8_or_an_impossible_timestamp() {
    let root = TempDir::new().unwrap();
    let mut content = format!("{HEADER}{}", line("not a time")).into_bytes();
    content.extend_from_slice(b"\xff\xfe\0\0\n");
    content.extend_from_slice(line("2026-09-22T00:00:02Z").as_bytes());
    ledger(&root, content);
    let value = report(&root);
    assert_eq!(value["event_count"], 1);
    assert_eq!(value["ledger_skipped_lines"], 2);
}

#[test]
fn damaged_headers_unsupported_schemas_and_fully_damaged_ledgers_keep_their_status() {
    let good = line("2026-09-22T00:00:00Z");
    for (content, status) in [
        (format!("{{\"header\":{{\"schema\n{good}"), "corrupt"),
        (format!("{HEADER}{DAMAGE}"), "corrupt"),
        (
            format!("{{\"header\":{{\"schema_version\":99}}}}\n{good}"),
            "incompatible",
        ),
        (
            format!("{HEADER}{good}{DAMAGE}{{\"header\":{{\"schema_version\":99}}}}\n"),
            "incompatible",
        ),
    ] {
        let root = TempDir::new().unwrap();
        let path = ledger(&root, &content);
        let value = report(&root);
        assert_eq!(value["ledger_status"], status, "{content}");
        assert_eq!(value["event_count"], 0);
        assert_eq!(std::fs::read_to_string(path).unwrap(), content);
    }
}

#[test]
fn recording_appends_after_interior_damage_without_rewriting() {
    let root = TempDir::new().unwrap();
    let mut content = damaged().into_bytes();
    content.splice(HEADER.len()..HEADER.len(), *b"\xff\n");
    let path = ledger(&root, &content);
    let lock = path.with_extension("lock");
    MetricsLedger::record(&path, &lock, event("2026-09-23T00:00:00Z")).unwrap();
    content.extend_from_slice(line("2026-09-23T00:00:00Z").as_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), content);
    assert!(backups(root.path()).is_empty());
}

#[test]
fn compaction_and_prune_back_up_a_damaged_ledger_before_rewriting_it() {
    let root = TempDir::new().unwrap();
    let mut content = format!("{HEADER}{DAMAGE}");
    for index in 0..MAX_METRIC_EVENTS {
        content.push_str(&line(&format!("2026-09-22T00:00:00.{index:09}Z")));
    }
    let path = ledger(&root, &content);
    let lock = path.with_extension("lock");
    for second in 0..2 {
        MetricsLedger::record(&path, &lock, event(&format!("2026-09-23T00:00:0{second}Z")))
            .unwrap();
    }
    assert_eq!(
        MetricsLedger::load_snapshot(&path).unwrap().events.len(),
        MAX_METRIC_EVENTS
    );
    assert_eq!(backups(root.path()), [content.into_bytes()]);

    let root = TempDir::new().unwrap();
    let path = ledger(&root, damaged());
    let pruned = MetricsLedger::default()
        .prune_before(&path, "2026-09-22T00:00:01Z")
        .unwrap();
    assert_eq!(pruned, 1);
    assert_eq!(backups(root.path()), [damaged().into_bytes()]);
}

#[cfg(target_os = "macos")]
#[test]
fn merging_staged_events_backs_up_damage_and_never_hides_history() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    for tail in ["", "{\"timestamp\":"] {
        let root = TempDir::new().unwrap();
        let original = damaged() + tail;
        let path = ledger(&root, &original);
        let lock = path.with_extension("lock");
        MetricsLedger::set_recording_enabled(&path, &lock, true).unwrap();
        mode(&lock, 0o400);
        MetricsLedger::record_if_enabled(&path, &lock, event("2026-09-23T00:00:00Z")).unwrap();
        mode(&lock, 0o600);

        // Without a backup nothing is rewritten, and the report still shows every event.
        mode(root.path(), 0o500);
        let blocked = MetricsLedger::checkpoint_snapshot(&path);
        mode(root.path(), 0o700);
        assert_eq!(blocked.unwrap().events.len(), 3);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

        let merged = MetricsLedger::checkpoint_snapshot(&path).unwrap();
        assert_eq!(merged.events.len(), 3);
        assert_eq!(merged.skipped_lines, 1 + usize::from(!tail.is_empty()));
        assert_eq!(backups(root.path()), [original.into_bytes()]);
        let reread = MetricsLedger::load(&path).unwrap();
        assert_eq!((reread.events.len(), reread.skipped_lines), (3, 0));
    }
}
