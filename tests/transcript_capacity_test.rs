//! The oldest timed responses are folded into totals instead of failing at the identity cap.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, History},
};
use std::fs;

const META: &str = "{\"type\":\"session_meta\",\"payload\":{\"cli_version\":\"0.160.0\"}}\n";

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
    let at = start + time::Duration::minutes(i as i64);
    let at = at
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

#[test]
fn passing_the_cap_folds_the_oldest_responses_and_keeps_totals() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..10_500)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 10_500);
    assert_eq!(report.counts.input, Some(sum(0..10_500)));
    assert_eq!(report.counts.output, Some(10_500));
    assert_eq!(report.covered_input, sum(0..10_500));

    let before = report.retired_before.clone().expect("a retirement point");
    let timeline = transcripts::timeline_for(&paths, transcripts::Client::Codex).unwrap();
    assert_eq!(timeline.retired_before.as_deref(), Some(before.as_str()));
    assert!(timeline.points.len() <= 8_000 + 500);
    assert!(timeline.points.iter().all(|p| p.point.at >= before));
    // The state reloads and reports the same totals.
    let status = transcripts::status(&paths).unwrap();
    assert_eq!(status.accepted, 10_500);
    assert_eq!(status.counts.input, Some(sum(0..10_500)));
}

#[test]
fn copies_of_folded_responses_are_not_counted_again() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..10_500)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    transcripts::refresh(&paths, &root).unwrap();

    // A fork copies early and late history into a new file, plus one new response.
    fs::write(
        root.join("b.jsonl"),
        format!("{}{}", file(0..100), usage(10_499) + &usage(20_000)),
    )
    .unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.coverage.retired, 100);
    assert_eq!(report.accepted, 10_501);
    assert_eq!(report.conflicts, 0);
    assert_eq!(report.counts.input, Some(sum(0..10_500) + 20_001));
}

#[test]
fn untimed_responses_still_stop_at_the_cap() {
    let (_temp, paths, root) = setup();
    let mut body = String::from(META);
    for i in 0..10_001 {
        body.push_str(&format!("{{\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"u{i}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}}}\n"));
    }
    fs::write(root.join("a.jsonl"), body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    assert!(transcripts::refresh(&paths, &root).is_err());
}
