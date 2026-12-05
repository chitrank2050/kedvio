//! Transcript records are judged by their shape, and tallied by the client version that wrote
//! them, so a format change shows up without a list of tested versions. Logs are invented.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, Client, History},
};
use std::fs;
use std::path::{Path, PathBuf};

fn setup() -> (tempfile::TempDir, KedvioPaths, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let root = temp.path().join("logs");
    fs::create_dir(&root).unwrap();
    (temp, paths, root)
}

fn claude(id: &str, version: &str) -> String {
    format!(
        "{{\"type\":\"assistant\",\"version\":\"{version}\",\"timestamp\":\"2026-12-01T00:00:00Z\",\"message\":{{\"id\":\"{id}\",\"model\":\"claude-opus-5-5\",\"stop_reason\":\"end_turn\",\"usage\":{{\"input_tokens\":100,\"cache_read_input_tokens\":60,\"cache_creation_input_tokens\":20,\"output_tokens\":10}}}}}}\n"
    )
}

fn codex(id: &str, version: &str) -> String {
    format!(
        "{{\"type\":\"session_meta\",\"payload\":{{\"cli_version\":\"{version}\"}}}}\n{{\"timestamp\":\"2026-12-01T00:00:00Z\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"{id}\",\"usage\":{{\"input_tokens\":100,\"cached_input_tokens\":20,\"output_tokens\":10}}}}}}\n"
    )
}

fn refresh(paths: &KedvioPaths, root: &Path, client: Client) -> transcripts::Report {
    transcripts::enable_for(paths, root, History::Existing, client).unwrap();
    transcripts::refresh_for(paths, root, client).unwrap()
}

#[test]
fn any_well_formed_version_is_read_and_tallied() {
    let (_temp, paths, root) = setup();
    fs::write(
        root.join("a.jsonl"),
        claude("one", "9.9.9") + &claude("two", "2.1.334"),
    )
    .unwrap();
    let r = refresh(&paths, &root, Client::Claude);
    assert_eq!(r.accepted, 2);
    assert_eq!(r.coverage.untested, 0);
    assert_eq!(r.versions["9.9.9"].accepted, 1);
    assert_eq!(r.versions["2.1.334"].accepted, 1);
    assert_eq!(r.versions["9.9.9"].rejected, 0);
}

#[test]
fn rejected_records_are_tallied_under_the_version_that_wrote_them() {
    let (_temp, paths, root) = setup();
    let broken = |id: &str| claude(id, "2.1.340").replace("\"input_tokens\":100,", "");
    fs::write(
        root.join("a.jsonl"),
        claude("ok", "2.1.334") + &broken("b1") + &broken("b2") + &broken("b3"),
    )
    .unwrap();
    let r = refresh(&paths, &root, Client::Claude);
    assert_eq!(r.accepted, 1);
    assert_eq!(r.coverage.rejected, 3);
    assert_eq!(r.versions["2.1.340"].rejected, 3);
    assert_eq!(r.versions["2.1.340"].accepted, 0);
    assert_eq!(r.versions["2.1.334"].rejected, 0);
}

#[test]
fn api_error_records_are_not_counted_as_responses() {
    let (_temp, paths, root) = setup();
    let error = claude("err", "2.1.325")
        .replace("\"claude-opus-5-5\"", "\"<synthetic>\"")
        .replace("\"end_turn\"", "\"stop_sequence\"")
        .replace("100", "0")
        .replace(":60", ":0")
        .replace(":20", ":0")
        .replace(":10", ":0");
    fs::write(root.join("a.jsonl"), error + &claude("ok", "2.1.325")).unwrap();
    let r = refresh(&paths, &root, Client::Claude);
    assert_eq!(r.accepted, 1);
    assert_eq!(r.coverage.rejected, 0);
    assert_eq!(r.counts.input, Some(180));
    assert_eq!(r.versions["2.1.325"].accepted, 1);
}

#[test]
fn responses_without_cache_counts_are_tallied() {
    let (_temp, paths, root) = setup();
    let bare = claude("bare", "2.1.340")
        .replace("\"cache_read_input_tokens\":60,", "")
        .replace("\"cache_creation_input_tokens\":20,", "");
    fs::write(root.join("a.jsonl"), bare + &claude("full", "2.1.334")).unwrap();
    let r = refresh(&paths, &root, Client::Claude);
    assert_eq!(r.versions["2.1.340"].accepted, 1);
    assert_eq!(r.versions["2.1.340"].without_cache, 1);
    assert_eq!(r.versions["2.1.334"].without_cache, 0);
}

#[test]
fn codex_records_are_tallied_under_their_session_version() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), codex("one", "0.172.0")).unwrap();
    let broken = codex("two", "0.172.0").replace("\"input_tokens\":100,", "");
    fs::write(root.join("b.jsonl"), broken).unwrap();
    let r = refresh(&paths, &root, Client::Codex);
    assert_eq!(r.accepted, 1);
    assert_eq!(r.coverage.untested, 0);
    assert_eq!(r.versions["0.172.0"].accepted, 1);
    assert_eq!(r.versions["0.172.0"].rejected, 1);
}

#[test]
fn tallies_survive_a_status_read_and_go_with_a_reset() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), claude("one", "2.1.334")).unwrap();
    refresh(&paths, &root, Client::Claude);
    let status = transcripts::status_read_only_for(&paths, Client::Claude).unwrap();
    assert_eq!(status.versions["2.1.334"].accepted, 1);
    transcripts::reset_for(&paths, Client::Claude).unwrap();
    let status = transcripts::status_read_only_for(&paths, Client::Claude).unwrap();
    assert!(status.versions.is_empty());
}

#[test]
fn json_status_omits_versions_until_some_are_read() {
    let (_temp, paths, _root) = setup();
    let empty = transcripts::status_read_only_for(&paths, Client::Claude).unwrap();
    let json = serde_json::to_value(&empty).unwrap();
    assert!(json.get("versions").is_none(), "{json}");
    assert!(json["coverage"].get("untested").is_none(), "{json}");
}

#[test]
fn streaming_parts_are_not_format_failures() {
    let (_temp, paths, root) = setup();
    let part = |id: &str| claude(id, "2.1.170").replace("\"end_turn\"", "null");
    let parts: String = (0..30).map(|n| part(&format!("p{n}"))).collect();
    fs::write(root.join("a.jsonl"), parts + &claude("done", "2.1.170")).unwrap();
    let r = refresh(&paths, &root, Client::Claude);
    assert_eq!(r.accepted, 1);
    assert_eq!(r.coverage.rejected, 30, "still reported as coverage");
    assert_eq!(r.versions["2.1.170"].rejected, 0);
    assert!(transcripts::format_changes(&r.versions).is_empty());
    // An unknown stop reason is a real failure.
    fs::write(
        root.join("b.jsonl"),
        claude("odd", "2.1.170").replace("\"end_turn\"", "\"new_reason\""),
    )
    .unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(r.versions["2.1.170"].rejected, 1);
}

#[test]
fn each_record_is_tallied_once_across_refreshes() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), claude("one", "2.1.334")).unwrap();
    refresh(&paths, &root, Client::Claude);
    let mut appended = fs::read_to_string(root.join("a.jsonl")).unwrap();
    appended.push_str(&claude("two", "2.1.334"));
    fs::write(root.join("a.jsonl"), appended).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(r.versions["2.1.334"].accepted, 2);
    assert!(!r.versions["2.1.334"].last_seen.is_empty());
}

#[test]
fn records_from_before_consent_are_not_tallied_under_new_history() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("old.jsonl"), claude("old", "2.1.331")).unwrap();
    transcripts::enable_for(&paths, &root, History::New, Client::Claude).unwrap();
    let later = (time::OffsetDateTime::now_utc() + time::Duration::minutes(1))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let fresh = claude("fresh", "2.1.334").replace("2026-12-01T00:00:00Z", &later);
    let early = claude("early", "2.1.331").replace("\"input_tokens\":100,", "");
    fs::write(root.join("new.jsonl"), fresh + &early).unwrap();
    let r = transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(r.versions["2.1.334"].accepted, 1);
    assert!(!r.versions.contains_key("2.1.331"), "{:?}", r.versions);
}

#[test]
fn last_seen_is_the_day_records_were_written() {
    let (_temp, paths, root) = setup();
    let old = claude("old", "2.1.170").replace("2026-12-01T00:00:00Z", "2025-06-01T08:00:00Z");
    fs::write(root.join("a.jsonl"), old).unwrap();
    let r = refresh(&paths, &root, Client::Claude);
    assert_eq!(r.versions["2.1.170"].last_seen, "2025-06-01");
}
