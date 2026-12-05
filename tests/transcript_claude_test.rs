//! Pinned Claude accounting and independent client consent using invented logs.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, Client, History},
};
use std::fs;
fn message(id: &str) -> String {
    format!(
        "{{\"type\":\"assistant\",\"version\":\"2.1.285\",\"timestamp\":\"2026-10-22T00:00:00Z\",\"message\":{{\"id\":\"{id}\",\"stop_reason\":\"end_turn\",\"usage\":{{\"input_tokens\":100,\"cache_read_input_tokens\":60,\"cache_creation_input_tokens\":20,\"output_tokens\":10}}}}}}\n"
    )
}
#[test]
fn claude_counts_disjoint_input_once_and_consent_is_independent() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("logs");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("one.jsonl"), message("message-one")).unwrap();
    assert!(transcripts::refresh_for(&paths, &root, Client::Claude).is_err());
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(r.counts.input, Some(180));
    assert_eq!(r.counts.read, Some(60));
    assert_eq!(r.counts.write, Some(20));
    assert_eq!(r.counts.output, Some(10));
    fs::copy(root.join("one.jsonl"), root.join("copy.jsonl")).unwrap();
    assert_eq!(
        transcripts::refresh_for(&paths, &root, Client::Claude)
            .unwrap()
            .accepted,
        1
    );
    assert!(!transcripts::status(&paths).unwrap().enabled);
    transcripts::reset(&paths).unwrap();
    assert!(
        transcripts::status_for(&paths, Client::Claude)
            .unwrap()
            .enabled
    );
    transcripts::disable_for(&paths, Client::Claude).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert_eq!(
        transcripts::status_for(&paths, Client::Claude)
            .unwrap()
            .accepted,
        1
    );
}
#[test]
fn unknown_versions_incomplete_parts_missing_counters_and_conflicts_are_explicit() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("logs");
    fs::create_dir(&root).unwrap();
    let incomplete = message("m").replace("\"end_turn\"", "null");
    fs::write(
        root.join("one.jsonl"),
        format!(
            "{}{}{}{}",
            incomplete,
            message("m"),
            message("newer").replace("2.1.285", "9.9.9"),
            message("other").replace("2.1.285", "nightly")
        ),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    // A newer well-formed version is read and its source counted as untested; a malformed
    // version string is still unsupported.
    assert_eq!(r.accepted, 2);
    assert_eq!(r.coverage.untested, 1);
    assert!(r.coverage.unsupported > 0);
    assert!(r.coverage.rejected > 0);
    let conflicting = message("m").replace("\"input_tokens\":100", "\"input_tokens\":101");
    fs::write(root.join("conflict.jsonl"), conflicting).unwrap();
    // The conflicting response is dropped; the newer-version response is unaffected.
    assert_eq!(
        transcripts::refresh_for(&paths, &root, Client::Claude)
            .unwrap()
            .accepted,
        1
    );
    transcripts::reset_for(&paths, Client::Claude).unwrap();
    fs::remove_dir_all(&root).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("unknown.jsonl"),
        message("unknown").replace("\"cache_creation_input_tokens\":20,", ""),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(r.counts.write, None);
    assert_eq!(r.counts.input, None);
}

#[test]
fn locally_captured_multi_block_message_and_codex_record_remain_qualified() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    for (client, fixture, expected) in [
        (
            Client::Claude,
            include_str!("fixtures/transcripts/qualified/claude-2.1.285.jsonl"),
            180,
        ),
        (
            Client::Codex,
            include_str!("fixtures/transcripts/qualified/codex-0.160.0.jsonl"),
            150,
        ),
        // Shaped from current client records (every value replaced) so a format change in a
        // newer client fails here rather than on a user's Mac.
        (
            Client::Claude,
            include_str!("fixtures/transcripts/qualified/claude-2.1.325.jsonl"),
            180,
        ),
        (
            Client::Claude,
            include_str!("fixtures/transcripts/qualified/claude-2.1.334.jsonl"),
            180,
        ),
        (
            Client::Codex,
            include_str!("fixtures/transcripts/qualified/codex-0.171.0-alpha.13.2.jsonl"),
            150,
        ),
    ] {
        let root = tmp
            .path()
            .join(format!("{client:?}-{expected}-{}", fixture.len()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("captured.jsonl"), fixture).unwrap();
        transcripts::enable_for(&paths, &root, History::Existing, client).unwrap();
        let r = transcripts::refresh_for(&paths, &root, client).unwrap();
        assert_eq!(r.accepted, 1);
        assert_eq!(r.conflicts, 0);
        assert_eq!(r.counts.input, Some(expected));
        assert_eq!(
            r.coverage.untested, 0,
            "fixture versions are on the tested list"
        );
        transcripts::reset_for(&paths, client).unwrap();
    }
}

#[test]
fn conflicting_raw_input_is_detected_even_when_total_input_is_unknown() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("logs");
    fs::create_dir(&root).unwrap();
    let a = message("same").replace("\"cache_creation_input_tokens\":20,", "");
    let b = a.replace("\"input_tokens\":100", "\"input_tokens\":101");
    fs::write(root.join("records.jsonl"), a + &b).unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(r.accepted, 0);
    assert_eq!(r.conflicts, 1);
}
