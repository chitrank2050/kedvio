//! Explicit measurement controls preserve independent consent, source logs and shared state.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn executable() -> std::path::PathBuf {
    std::env::var_os("KEDVIO_TEST_CLI")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_kedvio").into())
}

fn command(home: &Path, root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(executable())
        .env("HOME", home)
        .env("KEDVIO_ROOT", root)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn measurement_and_storage_queries_do_not_collect_or_create_state() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    for kind in ["measurement-settings", "storage"] {
        let output = command(&home, &root, &["manage", "query", "--kind", kind, "--json"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["schema"], 1);
        assert_eq!(report["kind"], kind);
        assert!(report["data"].is_object());
        assert!(!root.exists());
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
    }
}

#[test]
fn output_recording_requires_review_and_keeps_transcript_consent_separate() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(root.clone());
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "set-output-recording",
            "--enabled",
            "true",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!paths.metrics.with_extension("enabled").exists());
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            preview["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["status"],
        "completed"
    );
    assert!(
        kedvio::metrics::MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock)
            .unwrap()
    );
    assert!(!root.join("transcripts/snapshot.json").exists());
    assert!(!root.join("transcripts-claude/snapshot.json").exists());
}

#[test]
fn recording_review_rejects_changed_consent_and_unrelated_flags() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "set-output-recording",
            "--enabled",
            "true",
            "--json",
        ],
    );
    let preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    fs::write(root.join("metrics.enabled"), b"enabled\n").unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            preview["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(!output.status.success());
    assert_eq!(
        fs::read(root.join("metrics.enabled")).unwrap(),
        b"enabled\n"
    );
    for args in [
        vec![
            "manage",
            "plan",
            "--action",
            "set-output-recording",
            "--enabled",
            "false",
            "--client",
            "codex",
            "--json",
        ],
        vec![
            "manage",
            "plan",
            "--action",
            "remove-all-managed",
            "--enabled",
            "false",
            "--json",
        ],
    ] {
        assert!(!command(&home, &root, &args).status.success());
    }
}

#[test]
fn artifact_reads_are_explicit_bounded_and_content_addressed() {
    use sha2::{Digest, Sha256};
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    fs::create_dir_all(root.join("artifacts")).unwrap();
    let content = b"synthetic test output\n";
    let id = hex::encode(Sha256::digest(content));
    fs::write(root.join("artifacts").join(format!("{id}.log")), content).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "query",
            "--kind",
            "artifact",
            "--artifact-id",
            &id[..12],
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["data"]["id"], id);
    assert_eq!(
        value["data"]["content"],
        std::str::from_utf8(content).unwrap()
    );
    for bad in ["../../private", "", "deadbeef"] {
        assert!(
            !command(
                &home,
                &root,
                &[
                    "manage",
                    "query",
                    "--kind",
                    "artifact",
                    "--artifact-id",
                    bad,
                    "--json"
                ]
            )
            .status
            .success()
        );
    }
    for suffix in ["a", "b"] {
        let ambiguous = format!("cafefeed{}", suffix.repeat(56));
        fs::write(
            root.join("artifacts").join(format!("{ambiguous}.log")),
            b"fixture",
        )
        .unwrap();
    }
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "query",
                "--kind",
                "artifact",
                "--artifact-id",
                "cafefeed",
                "--json"
            ]
        )
        .status
        .success()
    );
    let large = vec![b'x'; 1024 * 1024 + 1];
    let id = hex::encode(Sha256::digest(&large));
    fs::write(root.join("artifacts").join(format!("{id}.log")), &large).unwrap();
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "query",
                "--kind",
                "artifact",
                "--artifact-id",
                &id,
                "--json"
            ]
        )
        .status
        .success()
    );
}

fn apply_request(home: &Path, root: &Path, arguments: &[&str]) -> Value {
    let mut args = vec!["manage", "plan"];
    args.extend_from_slice(arguments);
    args.push("--json");
    let output = command(home, root, &args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    let output = command(
        home,
        root,
        &[
            "manage",
            "apply",
            "--id",
            preview["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["status"], "completed", "{value}");
    value
}

#[test]
fn transcript_actions_preserve_sources_and_separate_consent() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let source = temporary.path().join("source");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&source).unwrap();
    let original = b"{\"synthetic\":true}\n";
    fs::write(source.join("session.jsonl"), original).unwrap();
    for client in ["claude", "codex"] {
        apply_request(
            &home,
            &root,
            &[
                "--action",
                "enable-transcript-accounting",
                "--client",
                client,
                "--source-root",
                source.to_str().unwrap(),
                "--history",
                "new",
            ],
        );
        let output = command(
            &home,
            &root,
            &[
                "manage",
                "query",
                "--kind",
                "measurement-settings",
                "--json",
            ],
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["data"][client]["report"]["enabled"], true);
        assert_eq!(report["data"]["outputRecording"], false);
        assert_eq!(report["data"][client]["history"], "new");
        assert_eq!(
            report["data"][client]["report"]["refreshed_at"],
            Value::Null
        );
        apply_request(
            &home,
            &root,
            &["--action", "reset-measurements", "--target", client],
        );
        let output = command(
            &home,
            &root,
            &[
                "manage",
                "query",
                "--kind",
                "measurement-settings",
                "--json",
            ],
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["data"][client]["report"]["enabled"], true);
        apply_request(
            &home,
            &root,
            &[
                "--action",
                "disable-transcript-accounting",
                "--client",
                client,
            ],
        );
        let output = command(
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "refresh-transcript-accounting",
                "--client",
                client,
                "--source-root",
                source.to_str().unwrap(),
                "--json",
            ],
        );
        assert!(!output.status.success());
    }
    assert_eq!(fs::read(source.join("session.jsonl")).unwrap(), original);
}

#[test]
fn cleanup_review_preserves_new_artifacts_and_cancelled_work() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let store = kedvio::state::artifacts::ArtifactStore::new(root.join("artifacts"));
    let original = store
        .store("original synthetic output", None, None)
        .unwrap();
    let plan = || {
        let output = command(
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "prune-artifacts",
                "--days",
                "0",
                "--max-mb",
                "0",
                "--json",
            ],
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let reviewed = plan();
    let newer = store.store("new synthetic output", None, None).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            reviewed["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(!output.status.success());
    assert!(store.log_path(&original.id).exists());
    assert!(store.log_path(&newer.id).exists());
    let reviewed = plan();
    assert!(
        command(
            &home,
            &root,
            &[
                "manage",
                "cancel",
                "--id",
                reviewed["id"].as_str().unwrap(),
                "--json"
            ]
        )
        .status
        .success()
    );
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            reviewed["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["status"],
        "cancelled"
    );
    assert!(store.log_path(&original.id).exists());
    let result = apply_request(
        &home,
        &root,
        &[
            "--action",
            "prune-artifacts",
            "--days",
            "0",
            "--max-mb",
            "0",
        ],
    );
    assert!(
        result["committed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value.as_str().unwrap().contains("artifact"))
    );
    assert!(!store.log_path(&original.id).exists());
    assert!(!store.log_path(&newer.id).exists());
    assert!(root.join("backups").exists());
}

#[test]
fn existing_history_requires_refresh_and_reset_does_not_recount_duplicates() {
    for (client, fixture) in [
        (
            "claude",
            include_str!("fixtures/transcripts/qualified/claude-2.1.285.jsonl"),
        ),
        (
            "codex",
            include_str!("fixtures/transcripts/qualified/codex-0.160.0.jsonl"),
        ),
    ] {
        let temporary = tempfile::tempdir().unwrap();
        let home = temporary.path().join("home");
        let root = temporary.path().join("state");
        let source = temporary.path().join("source");
        let other = temporary.path().join("other");
        fs::create_dir(&home).unwrap();
        fs::create_dir(&source).unwrap();
        fs::create_dir(&other).unwrap();
        fs::write(source.join("session.jsonl"), fixture).unwrap();
        let settings = || {
            let output = command(
                &home,
                &root,
                &[
                    "manage",
                    "query",
                    "--kind",
                    "measurement-settings",
                    "--json",
                ],
            );
            assert!(output.status.success());
            serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"][client].clone()
        };
        apply_request(
            &home,
            &root,
            &[
                "--action",
                "enable-transcript-accounting",
                "--client",
                client,
                "--source-root",
                source.to_str().unwrap(),
                "--history",
                "existing",
            ],
        );
        assert_eq!(settings()["report"]["accepted"], 0);
        assert!(
            !command(
                &home,
                &root,
                &[
                    "manage",
                    "plan",
                    "--action",
                    "refresh-transcript-accounting",
                    "--client",
                    client,
                    "--source-root",
                    other.to_str().unwrap(),
                    "--json"
                ]
            )
            .status
            .success()
        );
        apply_request(
            &home,
            &root,
            &[
                "--action",
                "refresh-transcript-accounting",
                "--client",
                client,
                "--source-root",
                source.to_str().unwrap(),
            ],
        );
        assert!(settings()["report"]["accepted"].as_u64().unwrap() > 0);
        apply_request(
            &home,
            &root,
            &["--action", "reset-measurements", "--target", client],
        );
        assert_eq!(settings()["report"]["accepted"], 0);
        fs::write(source.join("duplicate.jsonl"), fixture).unwrap();
        apply_request(
            &home,
            &root,
            &[
                "--action",
                "refresh-transcript-accounting",
                "--client",
                client,
                "--source-root",
                source.to_str().unwrap(),
            ],
        );
        assert_eq!(settings()["report"]["accepted"], 0);
        assert_eq!(
            fs::read_to_string(source.join("session.jsonl")).unwrap(),
            fixture
        );
    }
}

#[test]
fn cleanup_rejects_replaced_artifacts_and_linked_content() {
    use std::os::unix::fs::symlink;
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let store = kedvio::state::artifacts::ArtifactStore::new(root.join("artifacts"));
    let original = store.store("original", None, None).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "prune-artifacts",
            "--days",
            "0",
            "--max-mb",
            "0",
            "--json",
        ],
    );
    let preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    let replacement = temporary.path().join("replacement");
    fs::write(&replacement, "replacement").unwrap();
    fs::rename(replacement, store.log_path(&original.id)).unwrap();
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "apply",
                "--id",
                preview["id"].as_str().unwrap(),
                "--json"
            ]
        )
        .status
        .success()
    );
    assert_eq!(
        fs::read_to_string(store.log_path(&original.id)).unwrap(),
        "replacement"
    );
    fs::remove_file(store.log_path(&original.id)).unwrap();
    let external = temporary.path().join("external");
    fs::write(&external, "outside").unwrap();
    symlink(&external, store.log_path(&original.id)).unwrap();
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "query",
                "--kind",
                "artifact",
                "--artifact-id",
                &original.id,
                "--json"
            ]
        )
        .status
        .success()
    );
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "prune-artifacts",
                "--days",
                "0",
                "--max-mb",
                "0",
                "--json"
            ]
        )
        .status
        .success()
    );
    assert_eq!(fs::read_to_string(&external).unwrap(), "outside");
}

fn metric_event() -> kedvio::metrics::MetricEvent {
    kedvio::metrics::MetricEvent {
        timestamp: "2026-09-22T00:00:00Z".into(),
        client: "codex".into(),
        source: "synthetic".into(),
        tool: None,
        command_category: None,
        input_bytes: 12,
        output_bytes: 8,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: None,
        tool_failed: None,
    }
}

#[test]
fn output_reset_and_prune_preserve_consent_and_reject_unsupported_scope() {
    use kedvio::metrics::MetricsLedger;
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(root.clone());
    apply_request(
        &home,
        &root,
        &["--action", "set-output-recording", "--enabled", "true"],
    );
    MetricsLedger::record(&paths.metrics, &paths.metrics_lock, metric_event()).unwrap();
    let before = fs::read(&paths.metrics).unwrap();
    for args in [
        vec![
            "manage",
            "plan",
            "--action",
            "prune-measurements",
            "--before",
            "invalid",
            "--json",
        ],
        vec![
            "manage",
            "plan",
            "--action",
            "reset-measurements",
            "--target",
            "claude",
            "--include-rtk",
            "--json",
        ],
        vec![
            "manage",
            "plan",
            "--action",
            "reset-measurements",
            "--target",
            "output",
            "--include-rtk",
            "--json",
        ],
    ] {
        assert!(!command(&home, &root, &args).status.success());
    }
    assert_eq!(fs::read(&paths.metrics).unwrap(), before);
    apply_request(
        &home,
        &root,
        &[
            "--action",
            "prune-measurements",
            "--before",
            "2026-10-01T00:00:00Z",
        ],
    );
    assert!(
        MetricsLedger::load(&paths.metrics)
            .unwrap()
            .events
            .is_empty()
    );
    MetricsLedger::record(&paths.metrics, &paths.metrics_lock, metric_event()).unwrap();
    apply_request(
        &home,
        &root,
        &["--action", "reset-measurements", "--target", "output"],
    );
    assert!(
        MetricsLedger::load(&paths.metrics)
            .unwrap()
            .events
            .is_empty()
    );
    assert!(MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock).unwrap());
}

#[test]
fn output_reset_rechecks_snapshot_after_waiting_for_metrics_writer() {
    use fs2::FileExt;
    use kedvio::metrics::MetricsLedger;
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(root.clone());
    MetricsLedger::record(&paths.metrics, &paths.metrics_lock, metric_event()).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "reset-measurements",
            "--target",
            "output",
            "--json",
        ],
    );
    let preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    let id = preview["id"].as_str().unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&paths.metrics_lock)
        .unwrap();
    lock.lock_exclusive().unwrap();
    let child = Command::new(executable())
        .env("HOME", &home)
        .env("KEDVIO_ROOT", &root)
        .args(["manage", "apply", "--id", id, "--json"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let operation = root
        .join("management/operations")
        .join(format!("{id}.json"));
    // Only a stuck process should reach this limit; a busy machine is slow to start one.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !operation.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(operation.exists());
    let mut ledger = MetricsLedger::load(&paths.metrics).unwrap();
    ledger.events.push(metric_event());
    ledger.save(&paths.metrics).unwrap();
    let updated = fs::read(&paths.metrics).unwrap();
    fs2::FileExt::unlock(&lock).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read(&paths.metrics).unwrap(), updated);
}

/// The largest limits allow far more small outputs than the 32,768 the report once stopped at.
#[test]
fn storage_counts_more_than_32768_outputs() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let artifacts = root.join("artifacts");
    fs::create_dir(&home).unwrap();
    fs::create_dir_all(&artifacts).unwrap();
    use std::os::unix::fs::PermissionsExt;
    for directory in [&root, &artifacts] {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for index in 0..33_000 {
        fs::write(artifacts.join(format!("{index:064x}.log")), "x").unwrap();
        fs::write(artifacts.join(format!("{index:064x}.meta.json")), "").unwrap();
    }
    let output = command(
        &home,
        &root,
        &["manage", "query", "--kind", "storage", "--json"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["data"]["artifactCount"], 33_000);
    assert_eq!(report["data"]["artifactBytes"], 33_000);

    // A clean-up of them all is too large to review: say so at once, not when it is applied.
    let prune = |home: &Path| {
        let args = "manage plan --action prune-artifacts --days 7 --max-mb 50 --json";
        let output = command(home, &root, &args.split(' ').collect::<Vec<_>>());
        assert!(!output.status.success());
        let text =
            String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
        assert!(text.contains("plan_too_large"), "{text}");
    };
    prune(&home);
    for index in 8_000..33_000 {
        fs::remove_file(artifacts.join(format!("{index:064x}.log"))).unwrap();
        fs::remove_file(artifacts.join(format!("{index:064x}.meta.json"))).unwrap();
    }
    prune(&home);
    assert_eq!(
        fs::read_dir(root.join("management/plans")).unwrap().count(),
        0
    );
}
