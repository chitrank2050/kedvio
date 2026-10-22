//! Cache reports exercise isolated aggregate state, never private sessions.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]
use std::process::Command;

#[test]
fn empty_cache_report_preserves_unknown_and_does_not_enable_consent() {
    let tmp = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("KEDVIO_ROOT", tmp.path().join("state"))
        .args(["savings", "--cache", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["clients"].as_array().unwrap().len(), 2);
    for client in json["clients"].as_array().unwrap() {
        assert_eq!(client["status"], "not_enabled");
        assert!(client["cache_read_share_percent"].is_null());
        assert!(client["observations"]["counts"]["input"].is_null());
        assert!(client["estimated_net_usd"].is_null());
    }
}

fn cli(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("KEDVIO_ROOT", root)
        .args(args)
        .output()
        .unwrap()
}
fn claude(id: &str, reads: Option<u64>) -> String {
    let read = reads.map_or_else(String::new, |n| format!(",\"cache_read_input_tokens\":{n}"));
    format!(
        "{{\"type\":\"assistant\",\"version\":\"2.1.285\",\"message\":{{\"id\":\"{id}\",\"stop_reason\":\"end_turn\",\"usage\":{{\"input_tokens\":100{read},\"cache_creation_input_tokens\":20,\"output_tokens\":10}}}}}}\n"
    )
}
#[test]
fn partial_share_uses_only_paired_counts_and_disabled_reports_never_open_sources() {
    use kedvio::{
        core::paths::KedvioPaths,
        metrics::transcripts::{self, Client, History},
    };
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("invented");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(
        root.join("a.jsonl"),
        claude("PRIVATE_ONE", Some(60)) + &claude("PRIVATE_TWO", None),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    let out = cli(
        &paths.root,
        &[
            "savings",
            "--cache",
            "--client",
            "claude",
            "--cache-root",
            root.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let client = &report["clients"][0];
    assert_eq!(client["observations"]["accepted"], 2);
    assert!(client["observations"]["counts"]["input"].is_null());
    assert_eq!(client["observations"]["covered_input"], 180);
    assert_eq!(client["observations"]["covered_read"], 60);
    assert_eq!(client["partial_denominator"], true);
    assert!(
        (client["cache_read_share_percent"].as_f64().unwrap() - 33.3333333333).abs() < 0.000001
    );
    assert!(!String::from_utf8_lossy(&out.stdout).contains("PRIVATE_"));
    transcripts::disable_for(&paths, Client::Claude).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    let out = cli(
        &paths.root,
        &[
            "savings",
            "--cache",
            "--client",
            "claude",
            "--cache-root",
            root.to_str().unwrap(),
            "--json",
        ],
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["clients"][0]["refresh_status"], "skipped_no_consent");
    assert_eq!(report["clients"][0]["observations"]["accepted"], 2);
}
#[test]
fn cache_rejects_unsupported_filters_and_invalid_client_without_stdout() {
    let tmp = tempfile::tempdir().unwrap();
    for extra in [
        ["--since", "2026-10-22"],
        ["--tool", "rtk"],
        ["--client", "other"],
        ["--cost-per-million", "3"],
    ] {
        let out = cli(tmp.path(), &["savings", "--cache", extra[0], extra[1]]);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
    let out = cli(
        tmp.path(),
        &["savings", "--cache", "--cache-root", "/absent"],
    );
    assert!(!out.status.success());
}
#[test]
fn zero_reads_with_positive_input_is_zero_percent_and_bad_state_is_unavailable() {
    use kedvio::{
        core::paths::KedvioPaths,
        metrics::transcripts::{self, Client, History},
    };
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("logs");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("a.jsonl"), claude("zero", Some(0))).unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let report = kedvio::commands::cache::load(&paths, Some(Client::Claude), None);
    assert_eq!(report.clients[0].cache_read_share_percent, Some(0.0));
    std::fs::write(
        paths.root.join("transcripts-claude/snapshot.json"),
        "PRIVATE_CORRUPT",
    )
    .unwrap();
    let report = kedvio::commands::cache::load(&paths, Some(Client::Claude), None);
    assert_eq!(report.clients[0].status, "unavailable");
    assert!(report.clients[0].observations.is_none());
    assert!(!report.render_text().contains("PRIVATE_CORRUPT"));
}

#[test]
fn explicit_pricing_preserves_negative_net_and_displays_assumptions() {
    use kedvio::{
        core::paths::KedvioPaths,
        metrics::transcripts::{self, Client, History},
    };
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("logs");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("a.jsonl"), claude("priced", Some(60))).unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let profile = tmp.path().join("pricing.json");
    std::fs::write(&profile, r#"{
        "provider":"example", "model":"assumed-model", "currency":"USD",
        "effective_date":"2026-10-22", "scope":"all_selected_observations",
        "ordinary_input_usd_per_million":"1", "cache_read_usd_per_million":"0.1",
        "cache_write_usd_per_million":"10", "cache_write_assumption":"All writes use the declared TTL and tier",
        "assume_missing_cache_writes_zero":false
    }"#).unwrap();
    let out = cli(
        &paths.root,
        &[
            "savings",
            "--cache",
            "--client",
            "claude",
            "--cache-pricing",
            profile.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["clients"][0]["estimated_net_usd"], "-0.000126000000");
    assert_eq!(
        json["clients"][0]["estimated_baseline_usd"],
        "0.000180000000"
    );
    assert_eq!(
        json["clients"][0]["estimated_observed_usd"],
        "0.000306000000"
    );
    assert_eq!(json["pricing_assumptions"]["model"], "assumed-model");
    assert!(json["clients"][0]["observation_interval"].is_null());
}

#[test]
fn invalid_pricing_is_rejected_before_a_requested_refresh_changes_state() {
    use kedvio::{
        core::paths::KedvioPaths,
        metrics::transcripts::{self, Client, History},
    };
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let root = tmp.path().join("logs");
    std::fs::create_dir(&root).unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    std::fs::write(
        root.join("a.jsonl"),
        claude("must-not-be-ingested", Some(0)),
    )
    .unwrap();
    let profile = tmp.path().join("invalid.json");
    std::fs::write(&profile, "PRIVATE_PROFILE_CONTENT").unwrap();
    let before = std::fs::read(paths.root.join("transcripts-claude/snapshot.json")).unwrap();
    let out = cli(
        &paths.root,
        &[
            "savings",
            "--cache",
            "--client",
            "claude",
            "--cache-root",
            root.to_str().unwrap(),
            "--cache-pricing",
            profile.to_str().unwrap(),
        ],
    );
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("PRIVATE_PROFILE_CONTENT"));
    assert_eq!(
        std::fs::read(paths.root.join("transcripts-claude/snapshot.json")).unwrap(),
        before
    );
}
