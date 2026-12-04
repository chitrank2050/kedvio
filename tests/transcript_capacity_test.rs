//! The oldest timed responses are folded into totals instead of failing at the identity cap,
//! and only once nothing older can still be unread.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, History, Report},
};
use std::fs;

const META: &str = "{\"type\":\"session_meta\",\"payload\":{\"cli_version\":\"0.160.0\"}}\n";
const CAP: u64 = 25_000;
const KEEP: usize = 20_000;

fn setup() -> (tempfile::TempDir, KedvioPaths, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let source = temp.path().join("invented");
    fs::create_dir(&source).unwrap();
    (temp, paths, source)
}
/// Response `i` is observed `i` minutes after a fixed start, with input `i + 1`.
fn usage(i: u64) -> String {
    let start = time::OffsetDateTime::from_unix_timestamp(1_767_225_600).unwrap();
    let at = (start + time::Duration::minutes(i as i64))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    format!(
        "{{\"timestamp\":\"{at}\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"r{i}\",\"usage\":{{\"input_tokens\":{},\"cached_input_tokens\":0,\"output_tokens\":1}}}}}}\n",
        i + 1
    )
}
fn file(range: std::ops::Range<u64>) -> String {
    let mut body = String::from(META);
    for i in range {
        body.push_str(&usage(i));
    }
    body
}
fn sum(range: std::ops::Range<u64>) -> u64 {
    range.map(|i| i + 1).sum()
}
fn drain(paths: &KedvioPaths, root: &std::path::Path) -> Report {
    let mut report = transcripts::refresh(paths, root).unwrap();
    for _ in 0..40 {
        if report.coverage.backlog == 0 {
            break;
        }
        report = transcripts::refresh(paths, root).unwrap();
    }
    assert_eq!(report.coverage.backlog, 0, "backlog never drained");
    report
}

#[test]
fn passing_the_retention_point_folds_the_oldest_and_keeps_totals() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..21_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 21_000);
    assert_eq!(report.counts.input, Some(sum(0..21_000)));
    assert_eq!(report.covered_input, sum(0..21_000));
    let before = report.retired_before.clone().expect("a retirement point");

    let timeline = transcripts::timeline_for(&paths, transcripts::Client::Codex).unwrap();
    assert_eq!(timeline.points.len(), KEEP);
    assert!(timeline.points.iter().all(|p| p.point.at >= before));
    let status = transcripts::status(&paths).unwrap();
    assert_eq!(status.accepted, 21_000);
    assert_eq!(status.retired_before.as_deref(), Some(before.as_str()));
}

#[test]
fn older_history_not_yet_read_is_counted_not_skipped() {
    let (_temp, paths, root) = setup();
    // Recent sessions sort first; older ones wait behind four files that refresh visits first.
    fs::write(root.join("a.jsonl"), file(5_000..26_000)).unwrap();
    for name in ["b.jsonl", "c.jsonl", "d.jsonl", "e.jsonl"] {
        fs::write(root.join(name), META).unwrap();
    }
    fs::write(root.join("f-old.jsonl"), file(0..3_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();

    let first = transcripts::refresh(&paths, &root).unwrap();
    assert!(first.coverage.backlog > 0);
    assert!(
        first.retired_before.is_none(),
        "nothing folds while a source is unread"
    );
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 24_000);
    assert_eq!(report.coverage.retired, 0);
    assert_eq!(
        report.counts.input,
        Some(sum(0..3_000) + sum(5_000..26_000))
    );
    assert!(report.retired_before.is_some());
}

#[test]
fn copies_of_folded_responses_are_not_counted_again() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..21_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    drain(&paths, &root);

    // A fork copies early and late history into a new file, plus one new response.
    fs::write(
        root.join("b.jsonl"),
        format!("{}{}{}", file(0..100), usage(20_999), usage(30_000)),
    )
    .unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.coverage.retired, 100);
    assert_eq!(report.accepted, 21_001);
    assert_eq!(report.conflicts, 0);
    assert_eq!(report.counts.input, Some(sum(0..21_000) + 30_001));
}

#[test]
fn untimed_responses_still_stop_at_the_cap() {
    let (_temp, paths, root) = setup();
    let mut body = String::from(META);
    for i in 0..=CAP {
        body.push_str(&format!("{{\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"u{i}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}}}\n"));
    }
    fs::write(root.join("a.jsonl"), body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let mut failed = false;
    for _ in 0..4 {
        if transcripts::refresh(&paths, &root).is_err() {
            failed = true;
            break;
        }
    }
    assert!(failed);
}
