//! Tests for Claude Desktop adapter.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::Path;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::{Capability, ClientAdapter, HookSpec, PluginAddon};

/// Build a Claude Desktop adapter rooted in a temp directory.
fn make_adapter(dir: &Path) -> kedvio::clients::ClaudeDesktopAdapter {
    let receipts = dir.join("receipts");
    std::fs::create_dir_all(&receipts).expect("create receipts dir");
    kedvio::clients::ClaudeDesktopAdapter::new(dir.to_path_buf(), receipts)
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

/// Writing into an empty (non-existent) config creates the directory structure, file, and stores entry.
#[test]
fn write_into_empty_config() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("desktop_srv", &test_entry("/bin/desktop_srv"))
        .expect("write");
    let read = adapter.read_mcp_entry("desktop_srv").expect("read");
    assert_eq!(read.as_ref(), Some(&test_entry("/bin/desktop_srv")));

    let cfg_path = dir.join("Library/Application Support/Claude/claude_desktop_config.json");
    assert!(cfg_path.exists(), "claude_desktop_config.json must exist");
    let raw = std::fs::read_to_string(cfg_path).expect("config file");
    assert!(
        raw.contains("\"desktop_srv\""),
        "config must contain the server id"
    );
}

/// A user MCP entry with a different value is preserved when kedvio has no receipt.
#[test]
fn user_entry_is_preserved() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let cfg_path = dir.join("Library/Application Support/Claude/claude_desktop_config.json");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(
        &cfg_path,
        r#"{"mcpServers":{"user":{"command":"/bin/user"}}}"#,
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

    let cfg_path = dir.join("Library/Application Support/Claude/claude_desktop_config.json");
    let mut cfg = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(&cfg_path).expect("read config"),
    )
    .expect("parse");
    cfg["mcpServers"]["srv"]["command"] = serde_json::json!("/bin/edited");
    std::fs::write(
        &cfg_path,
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

    let cfg_path = dir.join("Library/Application Support/Claude/claude_desktop_config.json");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(&cfg_path, vec![0xff, 0xfe, 0x01]).expect("seed");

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

    let cfg_path = dir.join("Library/Application Support/Claude/claude_desktop_config.json");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(&cfg_path, b"not json").expect("seed");

    let err = adapter
        .write_mcp_entry("srv", &test_entry("/bin/srv"))
        .expect_err("invalid json must fail");
    assert!(matches!(
        err,
        kedvio::core::error::KedvioError::InvalidConfig(_)
    ));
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
    let cfg_path = dir.join("Library/Application Support/Claude/claude_desktop_config.json");
    let mut cfg = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(&cfg_path).expect("read"),
    )
    .expect("parse");
    cfg["mcpServers"]["srv"]["command"] = serde_json::json!("/bin/tampered");
    std::fs::write(
        &cfg_path,
        serde_json::to_string_pretty(&cfg).expect("serialize"),
    )
    .expect("write");

    assert!(adapter.verify_mcp_entry("srv").is_err());
}

/// Claude Desktop creates backups prior to modifying an existing config.
#[test]
fn backup_created_on_write() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("srv1", &test_entry("/bin/srv1"))
        .expect("install 1");
    adapter
        .write_mcp_entry("srv2", &test_entry("/bin/srv2"))
        .expect("install 2");

    let backup_file = dir.join("receipts/claude_desktop_backups/srv2.json.bak");
    assert!(
        backup_file.exists(),
        "backup file must exist after second write"
    );
}

/// Unsupported capabilities return appropriate errors or defaults.
#[test]
fn unsupported_features_report_error_or_none() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert_eq!(adapter.id(), "claude_desktop");
    assert_eq!(adapter.name(), "Claude Desktop");
    assert_eq!(adapter.capabilities(), vec![Capability::Mcp]);

    let addon = PluginAddon {
        id: "p".into(),
        name: "P".into(),
        version: "1.0.0".into(),
        client: "claude_desktop".into(),
        marketplace: Some("m/p".into()),
        plugin_ref: Some("p@1".into()),
    };
    assert!(adapter.install_plugin(&addon).is_err());
    assert!(adapter.remove_plugin(&addon).is_ok());

    let hook = HookSpec {
        id: "h".into(),
        name: "H".into(),
        version: "1.0.0".into(),
        client: "claude_desktop".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    assert!(adapter.install_hook(&hook).is_err());
    assert!(adapter.remove_hook(&hook).is_ok());

    assert!(adapter.write_managed_instructions("test").is_err());
    assert_eq!(adapter.read_managed_instructions(), None);
    assert!(adapter.remove_managed_instructions().is_ok());
}

#[test]
fn managed_entry_updates_and_user_customizations_survive_reinstall() {
    let dir = tempfile::tempdir().expect("tmp");
    let adapter = make_adapter(dir.path());
    let original = test_entry("/managed/original");
    let updated = test_entry("/managed/updated");
    adapter
        .write_mcp_entry("serena", &original)
        .expect("initial install");
    adapter
        .write_mcp_entry("serena", &updated)
        .expect("managed update");
    assert_eq!(
        adapter.read_mcp_entry("serena").expect("read"),
        Some(updated.clone())
    );

    let path = dir
        .path()
        .join("Library/Application Support/Claude/claude_desktop_config.json");
    let text = std::fs::read_to_string(&path).expect("read config");
    std::fs::write(&path, text.replace("/managed/updated", "/user/custom")).expect("customize");
    adapter
        .write_mcp_entry("serena", &original)
        .expect("reinstall");
    assert_eq!(
        adapter.read_mcp_entry("serena").expect("read"),
        Some(test_entry("/user/custom"))
    );
    adapter.remove_mcp_entry("serena").expect("uninstall");
    assert_eq!(
        adapter.read_mcp_entry("serena").expect("read"),
        Some(test_entry("/user/custom"))
    );
}
