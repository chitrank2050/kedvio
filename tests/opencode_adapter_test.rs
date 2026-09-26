//! Tests for OpenCode adapter and schema handling.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::Path;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::{Capability, ClientAdapter, HookSpec, PluginAddon};

/// Build an OpenCode adapter rooted in a temp directory.
fn make_adapter(dir: &Path) -> kedvio::clients::OpenCodeAdapter {
    let receipts = dir.join("receipts");
    std::fs::create_dir_all(&receipts).expect("create receipts dir");
    kedvio::clients::OpenCodeAdapter::new(dir.to_path_buf(), receipts)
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

/// Writing into an empty (non-existent) config creates ~/.config/opencode/opencode.json with OpenCode schema.
#[test]
fn write_into_empty_config() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    adapter
        .write_mcp_entry("context7", &test_entry("/bin/context7"))
        .expect("write");
    let read = adapter.read_mcp_entry("context7").expect("read");
    assert_eq!(read.as_ref(), Some(&test_entry("/bin/context7")));

    let cfg_path = dir.join(".config/opencode/opencode.json");
    assert!(cfg_path.exists(), "opencode.json must exist");
    let raw = std::fs::read_to_string(&cfg_path).expect("config file");

    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("parse json");
    let entry = &parsed["mcp"]["context7"];
    assert_eq!(entry["type"], "local");
    assert_eq!(entry["enabled"], true);
    assert_eq!(
        entry["command"],
        serde_json::json!(["/bin/context7", "--test"])
    );
}

/// Environment variables are written under `environment` and round-trip correctly.
#[test]
fn handles_environment_variables() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let mut env = BTreeMap::new();
    env.insert("API_KEY".to_string(), "secret123".to_string());
    env.insert("CACHE_DIR".to_string(), "/tmp/cache".to_string());

    let entry = McpEntry {
        command: "/bin/serena".to_string(),
        args: vec!["start".into()],
        base_args: vec![],
        env: env.clone(),
        env_var: None,
    };

    adapter.write_mcp_entry("serena", &entry).expect("write");

    let cfg_path = dir.join(".config/opencode/opencode.json");
    let raw = std::fs::read_to_string(&cfg_path).expect("read");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("parse");

    assert_eq!(
        parsed["mcp"]["serena"]["environment"]["API_KEY"],
        "secret123"
    );
    assert_eq!(
        parsed["mcp"]["serena"]["environment"]["CACHE_DIR"],
        "/tmp/cache"
    );

    let read_back = adapter
        .read_mcp_entry("serena")
        .expect("read")
        .expect("exists");
    assert_eq!(read_back.command, "/bin/serena");
    assert_eq!(read_back.args, vec!["start"]);
    assert_eq!(read_back.env, env);
}

/// A user MCP entry with a different value is preserved when kedvio has no receipt.
#[test]
fn user_entry_is_preserved() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    let cfg_path = dir.join(".config/opencode/opencode.json");
    std::fs::create_dir_all(cfg_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(
        &cfg_path,
        r#"{"mcp":{"user":{"type":"local","command":["/bin/user"],"enabled":true}}}"#,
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

    let cfg_path = dir.join(".config/opencode/opencode.json");
    let mut cfg = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(&cfg_path).expect("read config"),
    )
    .expect("parse");
    cfg["mcp"]["srv"]["command"] = serde_json::json!(["/bin/edited", "--test"]);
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

    let cfg_path = dir.join(".config/opencode/opencode.json");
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

    let cfg_path = dir.join(".config/opencode/opencode.json");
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
    let cfg_path = dir.join(".config/opencode/opencode.json");
    let mut cfg = serde_json::from_str::<serde_json::Value>(
        &std::fs::read_to_string(&cfg_path).expect("read"),
    )
    .expect("parse");
    cfg["mcp"]["srv"]["command"] = serde_json::json!(["/bin/tampered"]);
    std::fs::write(
        &cfg_path,
        serde_json::to_string_pretty(&cfg).expect("serialize"),
    )
    .expect("write");

    assert!(adapter.verify_mcp_entry("srv").is_err());
}

/// Managed instructions in AGENTS.md round-trip: write, read back, rewrite, remove.
#[test]
fn managed_instructions_roundtrip() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert_eq!(adapter.read_managed_instructions(), None);

    let agents_path = dir.join(".config/opencode/AGENTS.md");
    std::fs::create_dir_all(agents_path.parent().expect("parent")).expect("create dirs");
    std::fs::write(
        &agents_path,
        "# Global OpenCode Guidelines\nFollow clean code principles.\n",
    )
    .expect("write guidelines");

    let instruction_body = "## Document Conversion (Kedvio-managed)\nUse markitdown for documents.";
    adapter
        .write_managed_instructions(instruction_body)
        .expect("write instructions");

    let read_back = adapter.read_managed_instructions();
    assert_eq!(read_back.as_deref(), Some(instruction_body));

    let file_content = std::fs::read_to_string(&agents_path).expect("read");
    assert!(file_content.contains("# Global OpenCode Guidelines"));
    assert!(file_content.contains("<!-- BEGIN KEDVIO MANAGED -->"));
    assert!(file_content.contains("<!-- END KEDVIO MANAGED -->"));

    // Rewriting replaces block in place
    let updated_body = "## Document Conversion (Kedvio-managed)\nUpdated instructions.";
    adapter
        .write_managed_instructions(updated_body)
        .expect("rewrite");
    assert_eq!(
        adapter.read_managed_instructions().as_deref(),
        Some(updated_body)
    );

    adapter.remove_managed_instructions().expect("remove");
    assert_eq!(adapter.read_managed_instructions(), None);

    let remaining = std::fs::read_to_string(&agents_path).expect("read remaining");
    assert!(remaining.contains("# Global OpenCode Guidelines"));
    assert!(remaining.contains("Follow clean code principles."));
    assert!(!remaining.contains("KEDVIO MANAGED"));
}

/// OpenCode creates backups prior to modifying an existing config.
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

    let backup_file = dir.join("receipts/opencode_backups/srv2.json.bak");
    assert!(
        backup_file.exists(),
        "backup file must exist after second write"
    );
}

/// OpenCode adapter reports proper metadata, capabilities, and rejects plugins/hooks.
#[test]
fn opencode_metadata_and_capabilities() {
    let dir = tempfile::tempdir().expect("tmp").keep();
    let adapter = make_adapter(&dir);

    assert_eq!(adapter.id(), "opencode");
    assert_eq!(adapter.name(), "OpenCode CLI");
    assert_eq!(
        adapter.capabilities(),
        vec![
            Capability::Mcp,
            Capability::Plugin,
            Capability::Instructions
        ]
    );

    let addon = PluginAddon {
        id: "kedvio-output-optimizer".into(),
        name: "Kedvio Output Optimizer".into(),
        version: "0.1.0".into(),
        client: "opencode".into(),
        marketplace: None,
        plugin_ref: None,
    };
    assert!(adapter.install_plugin(&addon).is_ok());

    let plugin_file = dir.join(".config/opencode/plugins/kedvio-output-optimizer.js");
    assert!(plugin_file.exists(), "plugin file must be created");
    let content = std::fs::read_to_string(&plugin_file).expect("read plugin file");
    assert!(content.contains("foldRepeatedLines"));
    assert!(content.contains("kedvio-output-optimizer"));

    let receipt_file = dir.join("receipts/opencode_plugin_kedvio-output-optimizer.json");
    assert!(receipt_file.exists(), "plugin receipt must be created");

    assert!(adapter.remove_plugin(&addon).is_ok());
    assert!(!plugin_file.exists(), "plugin file must be removed");
    assert!(!receipt_file.exists(), "plugin receipt must be removed");

    let hook = HookSpec {
        id: "h".into(),
        name: "H".into(),
        version: "1.0.0".into(),
        client: "opencode".into(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    assert!(adapter.install_hook(&hook).is_err());
    assert!(adapter.remove_hook(&hook).is_ok());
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

    let path = dir.path().join(".config/opencode/opencode.json");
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
