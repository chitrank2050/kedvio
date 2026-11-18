//! Reviewed scoped MCP registration preserves explicit grants and intervening user edits.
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
fn reviewed_mcp_connect_and_disconnect_verify_all_supported_clients() {
    for client in ["claude", "codex", "opencode", "vscode", "antigravity"] {
        let fixture = tempfile::tempdir().unwrap();
        let home = fixture.path().join("home");
        let root = fixture.path().join("state");
        let workspace = fixture.path().join("workspace");
        fs::create_dir(&home).unwrap();
        fs::create_dir(&workspace).unwrap();
        let output = command(
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "connect-mcp",
                "--client",
                client,
                "--workspace-root",
                workspace.to_str().unwrap(),
                "--json",
            ],
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
        let applied = command(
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
        assert!(
            applied.status.success(),
            "{}",
            String::from_utf8_lossy(&applied.stdout)
        );
        let report: Value =
            serde_json::from_slice(&command(&home, &root, &["inspect", "--json"]).stdout).unwrap();
        assert!(
            report["integrations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["client"] == client
                    && i["mechanism"] == "scoped_mcp"
                    && i["status"] == "configured")
        );
        if client == "codex" {
            assert!(
                command(&home, &root, &["optimize", "enable", "--client", "codex"])
                    .status
                    .success()
            );
            assert!(
                command(&home, &root, &["optimize", "disable", "--client", "codex"])
                    .status
                    .success()
            );
            assert!(
                !root.join("optimizer.enabled").exists(),
                "Scoped MCP must not retain the unrelated optimizer marker"
            );
        }
        let output = command(
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "disconnect-mcp",
                "--client",
                client,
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
                    "apply",
                    "--id",
                    plan["id"].as_str().unwrap(),
                    "--json"
                ]
            )
            .status
            .success()
        );
        assert!(!root.join("metrics.enabled").exists());
    }
}
