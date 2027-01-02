//! Opted-in native usage accounting without reading real sessions.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, History},
};
use std::fs;

fn setup() -> (tempfile::TempDir, KedvioPaths, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let source = temp.path().join("invented");
    fs::create_dir(&source).unwrap();
    (temp, paths, source)
}
fn log(id: &str, input: u64) -> String {
    let timestamp = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    format!(
        "{{\"type\":\"session_meta\",\"payload\":{{\"cli_version\":\"0.160.0\"}}}}\n{{\"timestamp\":\"{timestamp}\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"{id}\",\"usage\":{{\"input_tokens\":{input},\"cached_input_tokens\":20,\"output_tokens\":10}}}}}}\n"
    )
}

#[test]
fn consent_replay_copies_conflicts_and_private_export() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), log("PRIVATE_ID", 100)).unwrap();
    assert!(!transcripts::status(&paths).unwrap().enabled);
    assert!(transcripts::refresh(&paths, &root).is_err());
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.counts.input, Some(100));
    assert_eq!(report.counts.write, None);
    fs::copy(root.join("a.jsonl"), root.join("b.jsonl")).unwrap();
    assert_eq!(transcripts::refresh(&paths, &root).unwrap().accepted, 1);
    fs::write(root.join("c.jsonl"), log("PRIVATE_ID", 110)).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 0);
    assert_eq!(report.conflicts, 1);
    let exported = serde_json::to_string(&report).unwrap();
    let stored = fs::read_to_string(paths.root.join("transcripts/snapshot.json")).unwrap();
    for text in [&exported, &stored] {
        assert!(!text.contains("PRIVATE_ID"));
        assert!(!text.contains("a.jsonl"));
    }
    assert!(!exported.contains("key"));
}
#[test]
fn new_history_disable_reset_and_ordinary_ledger_isolation() {
    let (_temp, paths, root) = setup();
    fs::create_dir_all(&paths.root).unwrap();
    fs::write(&paths.metrics, "ORDINARY_SENTINEL").unwrap();
    fs::write(root.join("a.jsonl"), log("old", 100)).unwrap();
    transcripts::enable(&paths, &root, History::New).unwrap();
    assert_eq!(transcripts::refresh(&paths, &root).unwrap().accepted, 0);
    use std::io::Write;
    writeln!(
        fs::OpenOptions::new()
            .append(true)
            .open(root.join("a.jsonl"))
            .unwrap(),
        "{}",
        log("fresh", 200)
    )
    .unwrap();
    assert_eq!(
        transcripts::refresh(&paths, &root).unwrap().counts.input,
        Some(200)
    );
    transcripts::disable(&paths).unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(transcripts::status(&paths).unwrap().counts.input, Some(200));
    assert!(transcripts::refresh(&paths, &root).is_err());
    transcripts::reset(&paths).unwrap();
    assert!(!transcripts::status(&paths).unwrap().enabled);
    assert_eq!(
        fs::read_to_string(&paths.metrics).unwrap(),
        "ORDINARY_SENTINEL"
    );
}
#[test]
fn unsupported_version_partial_tail_and_rewrite_are_visible() {
    let (_temp, paths, root) = setup();
    fs::write(
        root.join("bad.jsonl"),
        log("unsupported", 100).replace("0.160.0", "nightly"),
    )
    .unwrap();
    fs::write(root.join("good.jsonl"), log("first", 100)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 1);
    assert!(report.coverage.unsupported > 0);
    fs::write(root.join("good.jsonl"), log("other", 300)).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert!(report.coverage.uncertain > 0);
    assert_eq!(report.counts.input, Some(100));
}

#[test]
fn partial_tail_waits_for_newline_and_new_history_discards_old_fragment() {
    use std::io::Write;
    let (_temp, paths, root) = setup();
    let file = root.join("a.jsonl");
    let whole = log("partial", 100);
    fs::write(&file, whole.trim_end_matches('\n')).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let r = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(r.accepted, 0);
    assert_eq!(r.coverage.partial, 1);
    writeln!(fs::OpenOptions::new().append(true).open(&file).unwrap()).unwrap();
    assert_eq!(transcripts::refresh(&paths, &root).unwrap().accepted, 1);
    transcripts::reset(&paths).unwrap();
    fs::write(&file, whole.trim_end_matches('\n')).unwrap();
    transcripts::enable(&paths, &root, History::New).unwrap();
    writeln!(
        fs::OpenOptions::new().append(true).open(&file).unwrap(),
        "\n{}",
        log("after", 200)
    )
    .unwrap();
    let r = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(r.accepted, 1);
    assert_eq!(r.counts.input, Some(200));
}

#[test]
fn invalid_json_duplicates_depth_and_secret_content_never_reach_state() {
    let (_temp, paths, root) = setup();
    let header = "{\"type\":\"session_meta\",\"payload\":{\"cli_version\":\"0.160.0\"}}\n";
    let malformed = [
        "{\"type\":\"token_usage_record\",\"type\":\"token_usage_record\",\"SECRET_CONTENT\":1}",
        "{\"type\":\"token_usage_record\",\"payload\":{\"response_id\":\"SECRET_CONTENT\",\"usage\":{\"input_tokens\":-1}}}",
        "{\"type\":\"token_usage_record\",\"payload\":{\"response_id\":\"SECRET_CONTENT\",\"usage\":{\"input_tokens\":1,\"cached_input_tokens\":2,\"output_tokens\":1}}}",
    ];
    let deep = format!(
        "{{\"type\":\"other\",\"payload\":{}{}}}",
        "[".repeat(66),
        "]".repeat(66)
    );
    fs::write(
        root.join("bad.jsonl"),
        format!(
            "{header}{}\n{deep}\n{}",
            malformed.join("\n"),
            log("valid", 100)
        ),
    )
    .unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let r = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(r.accepted, 1);
    assert_eq!(r.coverage.rejected, 4);
    assert!(
        !fs::read_to_string(paths.root.join("transcripts/snapshot.json"))
            .unwrap()
            .contains("SECRET_CONTENT")
    );
}

#[test]
fn symlinks_hardlinks_permissions_and_unknown_state_fail_closed() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (temp, paths, root) = setup();
    fs::write(temp.path().join("outside"), log("outside", 100)).unwrap();
    symlink(temp.path().join("outside"), root.join("link.jsonl")).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let r = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(r.accepted, 0);
    assert_eq!(r.coverage.skipped, 1);
    let state = paths.root.join("transcripts/snapshot.json");
    let bytes = fs::read(&state).unwrap();
    fs::hard_link(&state, temp.path().join("hard")).unwrap();
    assert!(transcripts::status(&paths).is_err());
    fs::remove_file(temp.path().join("hard")).unwrap();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(transcripts::status(&paths).is_err());
    fs::set_permissions(&state, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&state, bytes).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
    value["schema"] = serde_json::json!(999);
    fs::write(&state, serde_json::to_vec(&value).unwrap()).unwrap();
    let corrupt = fs::read(&state).unwrap();
    assert!(transcripts::refresh(&paths, &root).is_err());
    assert_eq!(fs::read(&state).unwrap(), corrupt);
    transcripts::reset(&paths).unwrap();
    assert!(transcripts::status(&paths).is_ok());
}

#[test]
fn state_symlink_never_reads_or_modifies_target_and_reset_only_unlinks_entry() {
    use std::os::unix::fs::symlink;
    let (temp, paths, root) = setup();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let state = paths.root.join("transcripts/snapshot.json");
    fs::remove_file(&state).unwrap();
    let outside = temp.path().join("sentinel");
    fs::write(&outside, "SECRET_SENTINEL").unwrap();
    symlink(&outside, &state).unwrap();
    let error = transcripts::status(&paths).unwrap_err().to_string();
    assert!(!error.contains("SECRET_SENTINEL"));
    assert!(!error.contains(temp.path().to_str().unwrap()));
    assert!(transcripts::enable(&paths, &root, History::Existing).is_err());
    transcripts::reset(&paths).unwrap();
    assert_eq!(fs::read_to_string(outside).unwrap(), "SECRET_SENTINEL");
}

#[test]
fn fair_refresh_eventually_visits_every_source_without_double_counting() {
    let (_temp, paths, root) = setup();
    for i in 0..9 {
        fs::write(root.join(format!("{i}.jsonl")), log(&format!("id{i}"), 100)).unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let first = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(first.accepted, 4);
    assert_eq!(first.coverage.backlog, 5);
    transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(transcripts::refresh(&paths, &root).unwrap().accepted, 9);
    assert_eq!(transcripts::refresh(&paths, &root).unwrap().accepted, 9);
}

#[test]
fn concurrent_writers_serialize_or_return_controlled_busy_without_recounting() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), log("one", 100)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    std::thread::scope(|scope| {
        let a = scope.spawn(|| transcripts::refresh(&paths, &root));
        let b = scope.spawn(|| transcripts::refresh(&paths, &root));
        let results = [a.join().unwrap(), b.join().unwrap()];
        assert!(results.iter().any(Result::is_ok));
    });
    assert_eq!(transcripts::refresh(&paths, &root).unwrap().accepted, 1);
}

#[test]
fn capacity_stop_keeps_progress_and_oversized_records_skip_whole_line() {
    let (_temp, paths, root) = setup();
    let huge = format!(
        "{{\"type\":\"other\",\"x\":\"{}\"}}\n",
        "X".repeat(1024 * 1024)
    );
    fs::write(
        root.join("a.jsonl"),
        format!("{}{}{}", log("one", 100), huge, log("two", 200)),
    )
    .unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let r = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(r.accepted, 2);
    assert_eq!(r.coverage.oversized, 1);
    let snapshot = paths.root.join("transcripts/snapshot.json");
    let before = fs::read(&snapshot).unwrap();
    // Two sources read in one refresh pass the identity cap together.
    for (name, range) in [("b.jsonl", 0..12_501), ("c.jsonl", 12_501..25_001)] {
        let mut many = log(&format!("initial-{name}"), 100);
        for i in range {
            many.push_str(&format!("{{\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"r{i}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}}}\n"));
        }
        fs::write(root.join(name), many).unwrap();
    }
    // Reading stops at the cap and keeps what it read; untimed responses cannot be folded.
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.coverage.capacity, 1);
    assert!(report.coverage.backlog > 0);
    assert_ne!(fs::read(&snapshot).unwrap(), before);
    // The few timed responses fold to make room; the untimed rest still waits at the cap.
    let again = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(again.coverage.capacity, 1);
    assert!(again.accepted >= report.accepted);
    assert!(again.coverage.backlog > 0);
}

#[test]
fn new_history_excludes_baseline_copies_and_late_historical_files() {
    use std::io::Write;
    let (_temp, paths, root) = setup();
    let old = log("pre-consent", 100);
    fs::write(root.join("a.jsonl"), &old).unwrap();
    transcripts::enable(&paths, &root, History::New).unwrap();
    fs::rename(root.join("a.jsonl"), root.join("rotated.jsonl")).unwrap();
    fs::write(root.join("copied.jsonl"), &old).unwrap();
    let historical = log("unseen-old", 300)
        .lines()
        .map(|line| {
            let mut value: serde_json::Value = serde_json::from_str(line).unwrap();
            if value["type"] == "token_usage_record" {
                value["timestamp"] = serde_json::json!("2000-01-01T00:00:00Z");
            }
            serde_json::to_string(&value).unwrap() + "\n"
        })
        .collect::<String>();
    fs::write(root.join("late.jsonl"), historical).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 0);
    writeln!(
        fs::OpenOptions::new()
            .append(true)
            .open(root.join("copied.jsonl"))
            .unwrap(),
        "{}",
        log("fresh-after-copy", 200)
    )
    .unwrap();
    assert_eq!(
        transcripts::refresh(&paths, &root).unwrap().counts.input,
        Some(200)
    );
}

#[test]
fn cli_requires_separate_history_choice_and_reset_confirmation() {
    use clap::Parser;
    use kedvio::cli::{Cli, MetricsCommand, TranscriptCommand};
    assert!(
        Cli::try_parse_from([
            "kedvio",
            "metrics",
            "transcripts",
            "enable",
            "--root",
            "invented"
        ])
        .is_err()
    );
    assert!(
        Cli::try_parse_from([
            "kedvio",
            "metrics",
            "transcripts",
            "enable",
            "--history",
            "new"
        ])
        .is_err()
    );
    let (_temp, paths, root) = setup();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let command = MetricsCommand::Transcripts {
        client: transcripts::Client::Codex,
        command: TranscriptCommand::Reset { yes: false },
    };
    assert!(kedvio::commands::metrics::manage_with_interactive(&paths, command, false).is_err());
    assert!(transcripts::status(&paths).unwrap().enabled);
    let command = MetricsCommand::Transcripts {
        client: transcripts::Client::Codex,
        command: TranscriptCommand::Reset { yes: true },
    };
    kedvio::commands::metrics::manage_with_interactive(&paths, command, false).unwrap();
    assert!(!transcripts::status(&paths).unwrap().enabled);
}

#[test]
fn symlink_ancestors_in_state_and_source_roots_are_rejected() {
    use std::os::unix::fs::symlink;
    let (temp, paths, root) = setup();
    let actual = temp.path().join("actual");
    fs::create_dir(&actual).unwrap();
    symlink(&actual, temp.path().join("alias")).unwrap();
    fs::create_dir(actual.join("nested")).unwrap();
    let redirected = KedvioPaths::from_root(temp.path().join("alias/nested"));
    assert!(transcripts::status(&redirected).is_err());
    assert!(
        transcripts::enable(&paths, &temp.path().join("alias/nested"), History::Existing).is_err()
    );
    let result = transcripts::enable(&paths, &root, History::Existing);
    assert!(
        result.is_ok(),
        "valid source after rejected alias: {result:?}"
    );
}

#[test]
fn real_cli_refresh_emits_only_content_free_json_and_disabled_does_not_read_root() {
    use std::process::Command;
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), log("CLI_PRIVATE_ID", 100)).unwrap();
    let run = |args: &[&std::ffi::OsStr]| {
        Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("KEDVIO_ROOT", &paths.root)
            .env("KEDVIO_NON_INTERACTIVE", "1")
            .args(args)
            .output()
            .unwrap()
    };
    let enabled = run(&[
        "metrics".as_ref(),
        "transcripts".as_ref(),
        "enable".as_ref(),
        "--root".as_ref(),
        root.as_os_str(),
        "--history".as_ref(),
        "existing".as_ref(),
    ]);
    assert!(enabled.status.success());
    let output = run(&[
        "metrics".as_ref(),
        "transcripts".as_ref(),
        "refresh".as_ref(),
        "--root".as_ref(),
        root.as_os_str(),
        "--json".as_ref(),
    ]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["counts"]["input"], 100);
    assert!(!String::from_utf8_lossy(&output.stdout).contains("CLI_PRIVATE_ID"));
    assert!(
        run(&[
            "metrics".as_ref(),
            "transcripts".as_ref(),
            "disable".as_ref()
        ])
        .status
        .success()
    );
    fs::remove_dir_all(&root).unwrap();
    let output = run(&[
        "metrics".as_ref(),
        "transcripts".as_ref(),
        "refresh".as_ref(),
        "--root".as_ref(),
        root.as_os_str(),
        "--json".as_ref(),
    ]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("disabled"));
}

#[test]
fn original_codex_snapshot_loads_without_new_client_or_raw_input_metadata() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), log("legacy", 100)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    transcripts::refresh(&paths, &root).unwrap();
    let path = paths.root.join("transcripts/snapshot.json");
    let mut snapshot: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    snapshot.as_object_mut().unwrap().remove("source_inputs");
    snapshot.as_object_mut().unwrap().remove("client");
    fs::write(&path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
    fs::copy(root.join("a.jsonl"), root.join("copy.jsonl")).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 1);
    assert_eq!(report.conflicts, 0);
    assert_eq!(report.counts.input, Some(100));
}

#[test]
fn newer_codex_versions_are_read_like_any_other() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("tested.jsonl"), log("tested", 100)).unwrap();
    fs::write(
        root.join("newer.jsonl"),
        log("newer", 50).replace("0.160.0", "0.172.0"),
    )
    .unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 2);
    assert_eq!(report.coverage.untested, 0);
    assert_eq!(report.versions["0.172.0"].accepted, 1);
    assert_eq!(report.coverage.unsupported, 0);
}

#[test]
fn refresh_all_reads_a_long_history_in_one_go() {
    let (_temp, paths, root) = setup();
    for i in 0..11 {
        fs::write(
            root.join(format!("{i}.jsonl")),
            log(&format!("reply-{i}"), 100),
        )
        .unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let refresh = |all: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("KEDVIO_ROOT", &paths.root)
            .args(["metrics", "transcripts", "refresh", "--json", "--root"])
            .arg(&root)
            .args(all)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    assert_ne!(refresh(&[])["coverage"]["backlog"], 0);
    let report = refresh(&["--all"]);
    assert_eq!(report["coverage"]["backlog"], 0);
    assert_eq!(report["accepted"], 11);
}
