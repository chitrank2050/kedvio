//! Explicit workspace queries and reviewed generated guidelines preserve source files.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn command(home: &Path, root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(
        std::env::var_os("KEDVIO_TEST_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_kedvio").into()),
    )
    .env("HOME", home)
    .env("KEDVIO_ROOT", root)
    .args(args)
    .output()
    .unwrap()
}
#[test]
fn explicit_outline_and_map_are_bounded_lexical_queries() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&workspace).unwrap();
    let file = workspace.join("main.rs");
    fs::write(&file, "pub fn entry() { println!(\"example\"); }\n").unwrap();
    for args in [
        vec![
            "manage",
            "query",
            "--kind",
            "outline",
            "--path",
            file.to_str().unwrap(),
            "--json",
        ],
        vec![
            "manage",
            "query",
            "--kind",
            "map",
            "--workspace",
            workspace.to_str().unwrap(),
            "--max-tokens",
            "500",
            "--json",
        ],
    ] {
        let output = command(&home, &root, &args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["data"]["schema"], 1);
        assert!(
            value["data"]["content"]
                .as_str()
                .unwrap()
                .contains("main.rs")
        );
        assert!(
            value["data"]["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| warning.as_str().unwrap().contains("lexical"))
        );
    }
    assert!(!root.exists());
    for args in [
        vec!["manage", "query", "--kind", "outline", "--json"],
        vec!["manage", "query", "--kind", "map", "--json"],
        vec![
            "manage", "query", "--kind", "outline", "--path", "main.rs", "--json",
        ],
    ] {
        assert!(!command(&home, &root, &args).status.success());
    }
}
#[test]
fn learned_rules_preview_is_generated_and_stale_apply_preserves_edits() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&workspace).unwrap();
    assert!(
        Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&workspace)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("git")
            .args([
                "-c",
                "user.name=Kedvio Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
                "commit",
                "--allow-empty",
                "--quiet",
                "-m",
                "fix: clippy warnings"
            ])
            .current_dir(&workspace)
            .status()
            .unwrap()
            .success()
    );
    let target = workspace.join("AGENTS.md");
    let original = "# Existing instructions\nPreserve this text.\n";
    fs::write(&target, original).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "query",
            "--kind",
            "learn-preview",
            "--workspace",
            workspace.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--commit-count",
            "10",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), original);
    let rule = &value["data"]["rules"][0];
    assert_eq!(rule["id"], "quality_gates");
    assert_eq!(rule.as_object().unwrap().len(), 3);
    assert!(!rule["rule_text"].as_str().unwrap().contains("cargo"));
    let snapshot = value["data"]["snapshot_id"].as_str().unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "apply-learned-rules",
            "--snapshot-id",
            snapshot,
            "--rule-id",
            "quality_gates",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let preview: Value = serde_json::from_slice(&output.stdout).unwrap();
    fs::write(&target, "concurrent user edit\n").unwrap();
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
        fs::read_to_string(&target).unwrap(),
        "concurrent user edit\n"
    );
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "apply-learned-rules",
                "--snapshot-id",
                snapshot,
                "--rule-id",
                "invented-user-text",
                "--json"
            ]
        )
        .status
        .success()
    );
}

#[test]
fn empty_preview_and_explicit_limits_preserve_workspace_files() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&workspace).unwrap();
    let target = workspace.join("AGENTS.md");
    fs::write(&target, "User-owned instructions\n").unwrap();
    let query = [
        "manage",
        "query",
        "--kind",
        "learn-preview",
        "--workspace",
        workspace.to_str().unwrap(),
        "--target",
        target.to_str().unwrap(),
        "--json",
    ];
    let output = command(&home, &root, &query);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(value["data"]["rules"].as_array().unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "User-owned instructions\n"
    );
    let outside = temporary.path().join("outside.md");
    fs::write(&outside, "preserve").unwrap();
    assert!(
        !command(
            &home,
            &root,
            &[
                "manage",
                "query",
                "--kind",
                "learn-preview",
                "--workspace",
                workspace.to_str().unwrap(),
                "--target",
                outside.to_str().unwrap(),
                "--json"
            ]
        )
        .status
        .success()
    );
    assert_eq!(fs::read_to_string(&outside).unwrap(), "preserve");
    let large = workspace.join("large.rs");
    fs::write(&large, vec![b'x'; 1024 * 1024 + 1]).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "query",
            "--kind",
            "outline",
            "--path",
            large.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(!output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["error"]["code"],
        "result_too_large"
    );
}

#[test]
fn benchmark_reports_synthetic_samples_without_selected_state() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    fs::create_dir(&home).unwrap();
    let output = command(
        &home,
        &root,
        &["manage", "query", "--kind", "benchmark", "--json"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["data"]["synthetic"], true);
    assert_eq!(value["data"]["provider_requests"], false);
    let rows = value["data"]["rows"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["name"] == "status"));
    assert!(
        rows.iter()
            .any(|row| row["name"].as_str().unwrap().starts_with("ledger:"))
    );
    for row in rows {
        if row["unavailable"].is_null() {
            assert!(row["samples"].as_u64().unwrap() > 0);
            assert!(row["p95_ms"].as_f64().unwrap() >= row["p50_ms"].as_f64().unwrap());
        } else {
            assert_eq!(row["samples"], 0);
        }
    }
    assert!(!root.exists());
    assert!(fs::read_dir(&home).unwrap().next().is_none());
}

#[test]
fn selected_generated_rules_apply_with_backup_and_preserve_permissions() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&workspace).unwrap();
    let target = workspace.join("AGENTS.md");
    fs::write(&target, "# My instructions\nKeep this text.\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    let store = kedvio::state::artifacts::ArtifactStore::new(root.join("artifacts"));
    let artifact = store.store("E0308: mismatched types", None, None).unwrap();
    let before = fs::read(store.log_path(&artifact.id)).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "query",
            "--kind",
            "learn-preview",
            "--workspace",
            workspace.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
            "--json",
        ],
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let snapshot = value["data"]["snapshot_id"].as_str().unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "apply-learned-rules",
            "--snapshot-id",
            snapshot,
            "--rule-id",
            "rust_type_safety",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let id = value["id"].as_str().unwrap();
    let output = command(&home, &root, &["manage", "apply", "--id", id, "--json"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let updated = fs::read_to_string(&target).unwrap();
    assert!(updated.contains("# My instructions\nKeep this text."));
    assert!(updated.contains("Compiler Feedback"));
    assert_eq!(fs::metadata(&target).unwrap().mode() & 0o777, 0o644);
    assert_eq!(
        fs::read(root.join("management/backups").join(format!("{id}.md"))).unwrap(),
        b"# My instructions\nKeep this text.\n"
    );
    assert_eq!(fs::read(store.log_path(&artifact.id)).unwrap(), before);
}

#[test]
fn source_aggregate_limit_fails_before_emitting_a_map() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&workspace).unwrap();
    let content = vec![b' '; 1024 * 1024];
    for index in 0..9 {
        fs::write(workspace.join(format!("source{index}.rs")), &content).unwrap();
    }
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "query",
            "--kind",
            "map",
            "--workspace",
            workspace.to_str().unwrap(),
            "--max-tokens",
            "500",
            "--json",
        ],
    );
    assert!(!output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["code"], "result_too_large");
    assert!(value["data"].is_null());
    assert!(!root.exists());
}

#[test]
fn partial_clone_analysis_does_not_fetch_missing_history() {
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    let root = temporary.path().join("state");
    let workspace = temporary.path().join("workspace");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&workspace).unwrap();
    assert!(
        Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&workspace)
            .status()
            .unwrap()
            .success()
    );
    for (key, value) in [
        ("core.repositoryFormatVersion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
        (
            "remote.origin.url",
            "file:///private/tmp/kedvio-no-such-promisor",
        ),
    ] {
        assert!(
            Command::new("git")
                .args(["config", key, value])
                .current_dir(&workspace)
                .status()
                .unwrap()
                .success()
        );
    }
    fs::write(workspace.join(".git/HEAD"), "ref: refs/heads/fixture\n").unwrap();
    fs::write(
        workspace.join(".git/refs/heads/fixture"),
        format!("{}\n", "a".repeat(40)),
    )
    .unwrap();
    let target = workspace.join("AGENTS.md");
    fs::write(&target, "preserve\n").unwrap();
    let trace = temporary.path().join("trace.jsonl");
    let output = Command::new(
        std::env::var_os("KEDVIO_TEST_CLI").unwrap_or_else(|| env!("CARGO_BIN_EXE_kedvio").into()),
    )
    .env("HOME", &home)
    .env("KEDVIO_ROOT", &root)
    .env("GIT_TRACE2_EVENT", &trace)
    .args([
        "manage",
        "query",
        "--kind",
        "learn-preview",
        "--workspace",
        workspace.to_str().unwrap(),
        "--target",
        target.to_str().unwrap(),
        "--json",
    ])
    .output()
    .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let events = fs::read_to_string(trace).unwrap();
    assert!(!events.contains("\"fetch\""), "{events}");
    assert_eq!(fs::read_to_string(target).unwrap(), "preserve\n");
}
