//! Setup reviews bind configuration and catalog intent; cancellation never enables collection.
#![cfg(unix)]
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
