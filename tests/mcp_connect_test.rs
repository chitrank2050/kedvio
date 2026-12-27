//! Scoped server onboarding is explicit, reversible and isolated from client approval.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(unix)]
use std::{path::Path, process::Command};

fn run(home: &Path, state: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", home)
        .env("KEDVIO_ROOT", state)
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn connect_check_disconnect_all_clients_without_metrics_consent() {
    for client in [
        "cursor",
        "windsurf",
        "devin",
        "vscode",
        "claude-desktop",
        "codex",
        "claude",
        "opencode",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let state = temp.path().join("state");
        let root = temp.path().join("project with spaces");
        std::fs::create_dir_all(&root).unwrap();
        let result = run(
            &home,
            &state,
            &[
                "mcp",
                "connect",
                "--client",
                client,
                "--root",
                root.to_str().unwrap(),
            ],
        );
        assert!(
            result.status.success(),
            "{client}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let listed = run(&home, &state, &["mcp", "list", "--json"]);
        assert!(listed.status.success());
        let listed: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
        assert!(
            listed
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["tool"] == "kedvio" && v["status"] == "configured"),
            "managed scoped server absent from list"
        );
        let checked = run(
            &home,
            &state,
            &["mcp", "check", "kedvio", "--client", client],
        );
        assert!(
            checked.status.success(),
            "{client}: {}",
            String::from_utf8_lossy(&checked.stderr)
        );
        let result = run(&home, &state, &["mcp", "disconnect", "--client", client]);
        assert!(
            result.status.success(),
            "{client}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(
            !run(
                &home,
                &state,
                &["mcp", "check", "kedvio", "--client", client]
            )
            .status
            .success()
        );
        assert!(!state.join("metrics.jsonl").exists());
        assert!(!state.join("transcripts").exists());
    }
}
#[test]
fn failed_grants_and_external_entries_do_not_mutate_config_or_execute() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let state = temp.path().join("state");
    let config = home.join(".cursor/mcp.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let original = b"{\"mcpServers\":{\"kedvio\":{\"command\":\"/do-not-execute\",\"args\":[]}}}";
    std::fs::write(&config, original).unwrap();
    assert!(
        !run(
            &home,
            &state,
            &[
                "mcp",
                "connect",
                "--client",
                "cursor",
                "--root",
                temp.path().to_str().unwrap()
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &home,
            &state,
            &["mcp", "check", "kedvio", "--client", "cursor"]
        )
        .status
        .success()
    );
    assert!(
        !run(&home, &state, &["mcp", "disconnect", "--client", "cursor"])
            .status
            .success()
    );
    assert_eq!(std::fs::read(&config).unwrap(), original);
    std::fs::remove_file(&config).unwrap();
    assert!(
        !run(
            &home,
            &state,
            &[
                "mcp",
                "connect",
                "--client",
                "cursor",
                "--root",
                "/nonexistent/kedvio-test-root"
            ]
        )
        .status
        .success()
    );
    assert!(!config.exists());
}

#[test]
fn scoped_setup_rejects_raw_drift_and_malformed_shapes_across_clients() {
    for (client, relative, section) in [
        (
            "claude-desktop",
            "Library/Application Support/Claude/claude_desktop_config.json",
            "mcpServers",
        ),
        ("devin", ".config/devin/mcp_config.json", "mcpServers"),
        ("claude", ".claude.json", "mcpServers"),
        ("codex", ".codex/config.toml", "mcp_servers"),
        ("opencode", ".config/opencode/opencode.json", "mcp"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let state = temp.path().join("state");
        assert!(
            run(
                &home,
                &state,
                &[
                    "mcp",
                    "connect",
                    "--client",
                    client,
                    "--root",
                    temp.path().to_str().unwrap()
                ]
            )
            .status
            .success()
        );
        let path = home.join(relative);
        let raw = std::fs::read_to_string(&path).unwrap();
        let customized = if client == "codex" {
            raw.replace("command =", "custom = true\ncommand =")
        } else {
            let mut value: serde_json::Value = serde_json::from_str(&raw).unwrap();
            value[section]["kedvio"]["custom"] = serde_json::json!(true);
            serde_json::to_string(&value).unwrap()
        };
        std::fs::write(&path, &customized).unwrap();
        for args in [
            vec!["mcp", "check", "kedvio", "--client", client],
            vec!["mcp", "disconnect", "--client", client],
            vec![
                "mcp",
                "connect",
                "--client",
                client,
                "--root",
                temp.path().to_str().unwrap(),
            ],
        ] {
            assert!(
                !run(&home, &state, &args).status.success(),
                "{client} accepted customization"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), customized);
        }
    }
    for raw in [
        "[{\"user\":\"keep\"}]",
        "{\"mcpServers\":[{\"external\":\"keep\"}],\"other\":true}",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let state = temp.path().join("state");
        let path = home.join("Library/Application Support/Claude/claude_desktop_config.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, raw).unwrap();
        assert!(
            !run(
                &home,
                &state,
                &[
                    "mcp",
                    "connect",
                    "--client",
                    "claude-desktop",
                    "--root",
                    temp.path().to_str().unwrap()
                ]
            )
            .status
            .success()
        );
        assert_eq!(std::fs::read_to_string(path).unwrap(), raw);
    }
}

#[test]
fn broken_desktop_receipt_does_not_install_an_unmanaged_entry() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let state = temp.path().join("state");
    let path = home.join("Library/Application Support/Claude/claude_desktop_config.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let original = "{\"other\":true}";
    std::fs::write(&path, original).unwrap();
    std::fs::create_dir_all(state.join("receipts/claude_desktop_editor_kedvio.json")).unwrap();
    let result = run(
        &home,
        &state,
        &[
            "mcp",
            "connect",
            "--client",
            "claude-desktop",
            "--root",
            temp.path().to_str().unwrap(),
        ],
    );
    assert!(!result.status.success());
    assert_eq!(std::fs::read_to_string(path).unwrap(), original);
}

#[test]
fn devin_setup_does_not_migrate_or_share_legacy_windsurf_authority() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let state = temp.path().join("state");
    let legacy = home.join(".codeium/windsurf/mcp_config.json");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    let original = "{\"mcpServers\":{\"custom\":{\"command\":\"never-execute\"}}}\n";
    std::fs::write(&legacy, original).unwrap();
    let result = run(
        &home,
        &state,
        &[
            "mcp",
            "connect",
            "--client",
            "devin",
            "--root",
            temp.path().to_str().unwrap(),
        ],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let current = home.join(".config/devin/mcp_config.json");
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&current).unwrap()).unwrap();
    assert!(value["mcpServers"]["kedvio"].is_object());
    assert!(value["mcpServers"].get("custom").is_none());
    assert_eq!(std::fs::read_to_string(&legacy).unwrap(), original);
    assert!(
        !run(
            &home,
            &state,
            &["mcp", "check", "kedvio", "--client", "windsurf"]
        )
        .status
        .success()
    );
    assert!(
        run(
            &home,
            &state,
            &["mcp", "check", "kedvio", "--client", "devin"]
        )
        .status
        .success()
    );
    assert!(
        run(&home, &state, &["mcp", "disconnect", "--client", "devin"])
            .status
            .success()
    );
    assert_eq!(std::fs::read_to_string(&legacy).unwrap(), original);
}

#[test]
fn uninstall_disconnects_owned_entries_and_names_changed_ones() {
    let temp = tempfile::tempdir().unwrap();
    let (home, state) = (temp.path().join("home"), temp.path().join("state"));
    let root = temp.path().join("project");
    std::fs::create_dir_all(&root).unwrap();
    for client in ["cursor", "windsurf", "claude"] {
        let args = ["mcp", "connect", "--client", client, "--root"];
        let result = run(
            &home,
            &state,
            &[&args[..], &[root.to_str().unwrap()]].concat(),
        );
        assert!(result.status.success(), "{result:?}");
    }
    let cursor = home.join(".cursor/mcp.json");
    let windsurf = home.join(".codeium/windsurf/mcp_config.json");
    let changed = std::fs::read_to_string(&windsurf)
        .unwrap()
        .replace("--mcp", "--mcp-changed");
    std::fs::write(&windsurf, &changed).unwrap();
    let connected = std::fs::read_to_string(&cursor).unwrap();

    // A file Kedvio can't read stops the clean-up, and the record needed to retry stays.
    std::fs::write(&cursor, "{ broken").unwrap();
    let result = run(&home, &state, &["uninstall", "--yes"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("cursor"));
    assert!(state.join("receipts/cursor_editor_kedvio.json").exists());
    let text = String::from_utf8_lossy(&result.stdout);
    assert!(text.contains("Windsurf"), "{text}");
    assert!(text.contains(windsurf.to_str().unwrap()), "{text}");
    assert!(!text.contains("Cursor"), "{text}");
    std::fs::write(&cursor, connected).unwrap();

    let result = run(&home, &state, &["uninstall", "--yes"]);
    assert!(result.status.success(), "{result:?}");
    assert!(!std::fs::read_to_string(&cursor).unwrap().contains("serve"));
    let claude = std::fs::read_to_string(home.join(".claude.json")).unwrap();
    assert!(!claude.contains("serve"), "{claude}");
    assert_eq!(std::fs::read_to_string(&windsurf).unwrap(), changed);
    assert!(!state.exists());
}
