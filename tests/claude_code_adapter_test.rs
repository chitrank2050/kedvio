//! Tests for Claude Code adapter.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::Path;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::{ClientAdapter, HookSpec, PluginAddon};

/// Build an adapter rooted in a temp directory.
fn make_adapter(dir: &Path) -> kedvio::clients::ClaudeCodeAdapter {
    let receipts = dir.join("receipts");
    std::fs::create_dir_all(&receipts).expect("create receipts dir");
    kedvio::clients::ClaudeCodeAdapter::new(dir.to_path_buf(), receipts)
}

fn test_entry(command: &str) -> McpEntry {
    McpEntry {
        command: command.to_string(),
        args: vec!["--test".into()],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    }
}

/// Writing into an empty (non-existent) config creates the file and stores the entry.
#[test]
fn write_into_empty_config() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect("write");
    let read = adapter.read_mcp_entry("srv").expect("read");
    assert_eq!(read.as_ref(), Some(&test_entry("/bin/srv")));

    let raw = std::fs::read_to_string(dir.join(".claude.json")).expect("config file");
    assert!(raw.contains("\"srv\""), "config must contain the server id");
}

/// A user MCP entry with a different value is preserved when kedvio has no receipt.
#[test]
fn user_entry_is_preserved() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    // Pre-existing user entry that kedvio never installed.
    std::fs::write(
        dir.join(".claude.json"),
        r#"{"mcpServers":{"user":"{\"command\":\"/bin/user\"}"}}"#,
    )
    .expect("seed config");

    let user_entry = McpEntry {
        command: "/bin/user".into(),
        args: vec![],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    };

    adapter
        .write_mcp_entry("user", &test_entry("/bin/kedvio"))
        .expect("write should not overwrite");

    let read = adapter.read_mcp_entry("user").expect("read");
    assert_eq!(read.as_ref(), Some(&user_entry), "user entry must remain");
}

/// Removal leaves the entry untouched when the live value differs from the receipt.
#[test]
fn removal_leaves_modified_entry() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/orig"))
        .expect("install");

    // Simulate the user editing the entry after install.
    let mut cfg = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(dir.join(".claude.json")).expect("read config"),
    )
    .expect("parse");
    cfg["mcpServers"]["srv"]["command"] = serde_json::json!("/bin/edited");
    std::fs::write(
        dir.join(".claude.json"),
        serde_json::to_string_pretty(&cfg).expect("serialize"),
    )
    .expect("write edited");

    adapter.remove_mcp_entry("srv").expect("remove");
    let read = adapter.read_mcp_entry("srv").expect("read");
    assert!(
        read.is_some(),
        "entry modified by user must survive removal"
    );
}

/// Removal deletes the entry when the live value matches the receipt.
#[test]
fn removal_deletes_matching_entry() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect("install");
    adapter.remove_mcp_entry("srv").expect("remove");
    assert_eq!(adapter.read_mcp_entry("srv").expect("read"), None);
}

/// A non-UTF-8 config file is surfaced as an error, not silently dropped.
#[test]
fn non_utf8_config_is_error() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    std::fs::write(dir.join(".claude.json"), vec![0xff, 0xfe, 0x01]).expect("seed");
    let err = adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect_err("non-utf8 must fail");
    assert!(matches!(
        err,
        kedvio::core::error::KedvioError::NonUtf8 { .. }
    ));
}

/// A corrupted (non-JSON) config is surfaced as an error.
#[test]
fn invalid_json_config_is_error() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    std::fs::write(dir.join(".claude.json"), b"not json").expect("seed");
    let err = adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect_err("invalid json must fail");
    assert!(matches!(
        err,
        kedvio::core::error::KedvioError::InvalidConfig(_)
    ));
}

/// Hook install writes under `hooks.PreToolUse` in settings.json.
#[test]
fn hook_install_writes_pretooluse() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let hook = HookSpec {
        id: "hook-1".into(),
        name: "Hook One".into(),
        version: "1.0.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    adapter.install_hook(&hook).expect("install hook");

    let settings = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(dir.join(".claude/settings.json")).expect("read settings"),
    )
    .expect("parse settings");

    let pre = &settings["hooks"]["PreToolUse"];
    assert!(pre.is_array(), "PreToolUse must be an array");
    let last = pre.as_array().expect("array").last().expect("non-empty");
    assert_eq!(pre.as_array().unwrap().len(), 1);
    assert_eq!(last["matcher"], "Bash");
    assert_eq!(last["hooks"][0]["type"], "command");
    assert_eq!(last["hooks"][0]["command"], "test-hook");
}

/// Older persisted hook receipts without event metadata still uninstall safely.
#[test]
fn legacy_hook_receipt_defaults_to_pretooluse() {
    let dir = tempfile::tempdir().expect("tmp");
    let adapter = make_adapter(dir.path());
    let receipt_dir = dir.path().join("receipts");
    std::fs::create_dir_all(&receipt_dir).expect("receipts directory");
    let entry = serde_json::json!({
        "matcher": "Bash",
        "hooks": [{"type": "command", "command": "legacy-hook"}]
    });
    let settings_path = dir.path().join(".claude/settings.json");
    std::fs::create_dir_all(settings_path.parent().expect("settings parent"))
        .expect("settings directory");
    std::fs::write(
        &settings_path,
        serde_json::to_vec(&serde_json::json!({"hooks": {"PreToolUse": [entry.clone()]}}))
            .expect("settings JSON"),
    )
    .expect("settings");
    std::fs::write(
        receipt_dir.join("claude_code_hook_legacy.json"),
        serde_json::to_vec(&entry).expect("receipt JSON"),
    )
    .expect("legacy receipt");
    let hook = HookSpec {
        id: "legacy".into(),
        name: "Legacy hook".into(),
        version: "1.0.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "legacy-hook".into(),
    };

    adapter.remove_hook(&hook).expect("remove legacy hook");
    let settings: serde_json::Value =
        serde_json::from_slice(&std::fs::read(settings_path).expect("settings"))
            .expect("settings JSON");
    assert!(settings["hooks"].get("PreToolUse").is_none());
}

/// A post-tool hook is registered in its own Claude lifecycle event and removed by receipt.
#[test]
fn post_tool_hook_install_and_remove_are_scoped_to_event() {
    let dir = tempfile::tempdir().expect("tmp");
    let adapter = make_adapter(dir.path());
    let hook = HookSpec {
        id: "optimizer".into(),
        name: "Optimizer".into(),
        version: "0.1.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PostToolUse".into(),
        timeout: Some(2),
        command: "kedvio optimize-hook".into(),
    };
    adapter.install_hook(&hook).expect("install post tool hook");
    let path = dir.path().join(".claude/settings.json");
    let settings: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("settings")).expect("json");
    assert_eq!(settings["hooks"]["PostToolUse"][0]["matcher"], "Bash");
    assert_eq!(
        settings["hooks"]["PostToolUse"][0]["hooks"][0]["timeout"],
        2
    );
    assert!(settings["hooks"].get("PreToolUse").is_none());

    adapter.remove_hook(&hook).expect("remove post tool hook");
    let settings: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("settings")).expect("json");
    assert!(settings["hooks"].get("PostToolUse").is_none());
}

/// Hook removal strips the hook entry from settings.json.
#[test]
fn hook_removal_strips_entry() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let hook = HookSpec {
        id: "hook-1".into(),
        name: "Hook One".into(),
        version: "1.0.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    adapter.install_hook(&hook).expect("install");

    let other = HookSpec {
        id: "hook-2".into(),
        name: "Hook Two".into(),
        version: "1.0.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "other-hook".into(),
    };
    adapter.install_hook(&other).expect("install");

    adapter.remove_hook(&hook).expect("remove hook-1");

    let settings = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(dir.join(".claude/settings.json")).expect("read settings"),
    )
    .expect("parse settings");

    let ids: Vec<&str> = settings["hooks"]["PreToolUse"]
        .as_array()
        .expect("array")
        .iter()
        .filter_map(|v| v["hooks"][0]["command"].as_str())
        .collect();
    assert!(ids.contains(&"other-hook"), "other hook must remain");
    assert!(!ids.contains(&"test-hook"), "removed hook must be gone");
}

/// Managed instructions round-trip: write, read back, remove.
#[test]
fn managed_instructions_roundtrip() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert_eq!(adapter.read_managed_instructions(), None);

    adapter
        .write_managed_instructions("be nice")
        .expect("write");
    assert_eq!(
        adapter.read_managed_instructions().as_deref(),
        Some("be nice")
    );

    // Rewriting replaces the block in place (no duplication).
    adapter
        .write_managed_instructions("be nicer")
        .expect("rewrite");
    assert_eq!(
        adapter.read_managed_instructions().as_deref(),
        Some("be nicer")
    );

    adapter.remove_managed_instructions().expect("remove");
    assert_eq!(adapter.read_managed_instructions(), None);
}

/// `verify_mcp_entry` passes when live matches receipt and fails otherwise.
#[test]
fn verify_mcp_entry_matches_receipt() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert!(adapter.verify_mcp_entry("missing").is_err());

    adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect("install");
    adapter.verify_mcp_entry("srv").expect("verify ok");

    // Tamper the live entry -> verify must fail.
    let mut cfg = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(dir.join(".claude.json")).expect("read"),
    )
    .expect("parse");
    cfg["mcpServers"]["srv"]["command"] = serde_json::json!("/bin/tampered");
    std::fs::write(
        dir.join(".claude.json"),
        serde_json::to_string_pretty(&cfg).expect("serialize"),
    )
    .expect("write");

    assert!(adapter.verify_mcp_entry("srv").is_err());
}

/// Plugin install/remove without a marketplace reports a clear error.
#[test]
fn plugin_addon_requires_marketplace() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let addon = PluginAddon {
        id: "x".into(),
        name: "X".into(),
        version: "1.0.0".into(),
        client: "claude".into(),
        marketplace: None,
        plugin_ref: Some("ref".into()),
    };
    assert!(adapter.install_plugin(&addon).is_err());

    let addon2 = PluginAddon {
        id: "y".into(),
        name: "Y".into(),
        version: "1.0.0".into(),
        client: "claude".into(),
        marketplace: Some("owner/repo".into()),
        plugin_ref: None,
    };
    assert!(adapter.install_plugin(&addon2).is_err());
}

#[test]
fn managed_entry_updates_but_user_edits_survive() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = make_adapter(dir.path());
    adapter.write_mcp_entry("srv", &test_entry("old")).unwrap();
    adapter.write_mcp_entry("srv", &test_entry("new")).unwrap();
    assert_eq!(
        adapter.read_mcp_entry("srv").unwrap(),
        Some(test_entry("new"))
    );
    std::fs::write(
        dir.path().join(".claude.json"),
        serde_json::json!({"mcpServers":{"srv":test_entry("custom")}}).to_string(),
    )
    .unwrap();
    adapter.write_mcp_entry("srv", &test_entry("next")).unwrap();
    assert_eq!(
        adapter.read_mcp_entry("srv").unwrap(),
        Some(test_entry("custom"))
    );
}
