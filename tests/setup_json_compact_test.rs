//! Setup machine output remains one success document after selected configuration work.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic)]
#[path = "support/ponytail.rs"]
mod native_marketplace;
use kedvio::{
    catalog::load_catalog,
    core::paths::KedvioPaths,
    state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt},
};
use serde_json::Value;
use std::{collections::BTreeMap, fs, os::unix::fs::PermissionsExt, process::Command};

fn fixture(install_plugin: bool) -> (tempfile::TempDir, KedvioPaths) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join("bin")).unwrap();
    native_marketplace::seed(&home, &paths);
    fs::write(
        home.join("bin/claude"),
        "#!/bin/sh\nprintf 'fixture native output\\n'\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(home.join("bin/claude"), fs::Permissions::from_mode(0o700)).unwrap();
    let config = r#"{"mcpServers":{"demo":{"command":"demo","tools":[{"name":"read","inputSchema":{"type":"object","description":"REMOVE_SCHEMA_DESCRIPTION"}}]}}}"#;
    fs::write(home.join(".claude.json"), config).unwrap();
    fs::create_dir_all(home.join(".config/opencode")).unwrap();
    fs::write(
        home.join(".config/opencode/opencode.json"),
        "{\"untouched\":true}",
    )
    .unwrap();
    for (tool, entry) in load_catalog().unwrap().tools {
        if install_plugin && tool == "ponytail" {
            continue;
        }
        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: tool.clone(),
            version: entry.version,
            checksum: "fixture".into(),
            installed_at: "2026-11-12T00:00:00Z".into(),
            paths: vec![],
            clients: BTreeMap::from([(
                "claude".into(),
                ClientChange {
                    entry_type: "fixture".into(),
                    entry_name: tool.clone(),
                    entry_content: if tool == "ponytail" {
                        serde_json::json!({"source_commit":kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT})
                    } else {
                        Value::Null
                    },
                },
            )]),
            extra: BTreeMap::from([(
                "source_commit".into(),
                serde_json::json!(kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT),
            )]),
        };
        receipt.save(&paths.receipts).unwrap();
    }
    (temp, paths)
}
fn run(temp: &tempfile::TempDir, paths: &KedvioPaths, args: &[&str]) -> std::process::Output {
    let home = temp.path().join("home");
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", &home)
        .env("CODEX_HOME", home.join(".codex"))
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("KEDVIO_ROOT", &paths.root)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", home.join("bin").display()),
        )
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn setup_json_compact_finishes_selected_work_before_one_success_document() {
    let (temp, paths) = fixture(true);
    let result = run(
        &temp,
        &paths,
        &[
            "setup",
            "--preset",
            "recommended",
            "--client",
            "claude",
            "--yes",
            "--json",
            "--compact",
        ],
    );
    assert!(
        result.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let report: Value = serde_json::from_slice(&result.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&result.stdout)));
    assert_eq!(report["plan"]["tool_steps"][0]["name"], "Ponytail");
    assert!(String::from_utf8_lossy(&result.stderr).contains("Retained displaced configuration"));
    assert!(
        !fs::read_to_string(temp.path().join("home/.claude.json"))
            .unwrap()
            .contains("REMOVE_SCHEMA_DESCRIPTION")
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("home/.config/opencode/opencode.json")).unwrap(),
        "{\"untouched\":true}"
    );
}
#[test]
fn setup_compacts_an_already_installed_selection_without_polluting_json() {
    let (temp, paths) = fixture(false);
    let result = run(
        &temp,
        &paths,
        &[
            "setup",
            "--preset",
            "recommended",
            "--client",
            "claude",
            "--yes",
            "--json",
            "--compact",
        ],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: Value = serde_json::from_slice(&result.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&result.stdout)));
    assert!(report["plan"]["tool_steps"].as_array().unwrap().is_empty());
    assert!(
        !fs::read_to_string(temp.path().join("home/.claude.json"))
            .unwrap()
            .contains("REMOVE_SCHEMA_DESCRIPTION")
    );
}
#[test]
fn failed_requested_compaction_keeps_completed_setup_and_emits_no_success_json() {
    let (temp, paths) = fixture(true);
    let compacted = run(&temp, &paths, &["mcp", "compact", "--client", "claude"]);
    assert!(
        compacted.status.success(),
        "{}",
        String::from_utf8_lossy(&compacted.stderr)
    );
    let config = temp.path().join("home/.claude.json");
    let changed = fs::read_to_string(&config)
        .unwrap()
        .replace("\"mcpServers\"", "\"user_added\":true,\"mcpServers\"");
    fs::write(&config, &changed).unwrap();
    let result = run(
        &temp,
        &paths,
        &[
            "setup",
            "--preset",
            "recommended",
            "--client",
            "claude",
            "--yes",
            "--json",
            "--compact",
        ],
    );
    assert!(!result.status.success());
    assert!(
        result.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    assert!(String::from_utf8_lossy(&result.stderr).contains("Setup completed"));
    assert_eq!(fs::read_to_string(config).unwrap(), changed);
    assert!(Receipt::load(&paths.receipts, "ponytail", "1.0.0").is_ok());
}
