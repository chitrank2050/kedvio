//! Setup reviews bind configuration and catalog intent; cancellation never enables collection.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
#![allow(clippy::unwrap_used)]
use serde_json::Value;
use std::{fs, path::Path};
fn command(home: &Path, root: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", home)
        .env("KEDVIO_ROOT", root)
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn setup_review_exposes_network_and_rejects_changed_configuration_before_downloads() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "# original\n").unwrap();
    let missing = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "setup-client",
            "--preset",
            "recommended",
            "--client",
            "codex",
            "--json",
        ],
    );
    assert!(!missing.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&missing.stdout).unwrap()["error"]["code"],
        "missing_prerequisite"
    );
    assert!(!root.join("runtimes").exists());
    let client_executable = home.join("codex");
    fs::write(&client_executable, "#!/bin/sh\nexit 0\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&client_executable, fs::Permissions::from_mode(0o700)).unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "setup-client",
            "--preset",
            "recommended",
            "--client",
            "codex",
            "--client-executable",
            client_executable.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        plan["effects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|effect| effect["network"] == true)
    );
    assert!(!root.join("runtimes/node").exists());
    fs::write(
        home.join(".codex/config.toml"),
        "# secret-fixture-user-edit\n",
    )
    .unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            plan["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("secret-fixture-user-edit"));
    assert_eq!(
        fs::read_to_string(home.join(".codex/config.toml")).unwrap(),
        "# secret-fixture-user-edit\n"
    );
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "setup-client",
            "--preset",
            "recommended",
            "--client",
            "codex",
            "--client-executable",
            client_executable.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(output.status.success());
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        command(
            &home,
            &root,
            &[
                "manage",
                "cancel",
                "--id",
                plan["id"].as_str().unwrap(),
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
            plan["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(output.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["status"],
        "cancelled"
    );
    assert!(!root.join("metrics.enabled").exists());
}

#[test]
fn explicit_codebase_memory_review_discloses_daemon_without_installation() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(home.join(".codex")).unwrap();
    let config = home.join(".codex/config.toml");
    fs::write(&config, "# preserve fixture\n").unwrap();
    let output = command(
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "setup-client",
            "--tools",
            "codebase-memory",
            "--client",
            "codex",
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let preview = command(
        &home,
        &root,
        &[
            "setup",
            "--tools",
            "codebase-memory",
            "--client",
            "codex",
            "--dry-run",
        ],
    );
    assert!(preview.status.success());
    let human = String::from_utf8(preview.stdout).unwrap();
    assert!(human.contains("detached per-user local coordination daemon"));
    assert!(human.contains("~15 MB"));
    let review: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(review["effects"].as_array().unwrap().iter().any(|effect| {
        effect["change"]
            .as_str()
            .is_some_and(|change| change.contains("detached per-user local coordination daemon"))
    }));
    assert!(!root.join("tools/codebase-memory").exists());
    assert!(!root.join("runtimes").exists());
    assert_eq!(fs::read_to_string(config).unwrap(), "# preserve fixture\n");
}

#[test]
fn already_installed_codebase_memory_setup_keeps_daemon_notice_with_empty_plan() {
    use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir_all(home.join(".codex")).unwrap();
    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "codebase-memory".into(),
        version: "0.10.8".into(),
        checksum: "sha256:fixture".into(),
        installed_at: "2026-11-13T00:00:00Z".into(),
        paths: vec![],
        clients: std::collections::BTreeMap::from([(
            "codex".into(),
            ClientChange {
                entry_type: "mcp".into(),
                entry_name: "codebase-memory".into(),
                entry_content: serde_json::json!({}),
            },
        )]),
        extra: Default::default(),
    };
    let receipt_path = receipt.save(&root.join("receipts")).unwrap();
    let original = fs::read(&receipt_path).unwrap();
    for mode in ["--dry-run", "--yes"] {
        let output = command(
            &home,
            &root,
            &[
                "setup",
                "--tools",
                "codebase-memory",
                "--client",
                "codex",
                mode,
                "--json",
            ],
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("detached per-user local coordination daemon")
        );
        let json: Value = serde_json::from_slice(&output.stdout).unwrap();
        if mode == "--dry-run" {
            assert!(json["tool_steps"].as_array().unwrap().is_empty());
        }
        assert_eq!(fs::read(&receipt_path).unwrap(), original);
        assert!(!root.join("tools/codebase-memory").exists());
    }
}
