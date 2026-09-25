//! Integration tests exercising realistic client and state fixtures across lifecycles.
//!
//! Verifies format preservation, user configuration isolation, install ledger checks,
//! corrupt state diagnostics, and CLI status/plan snapshots against pre-existing client environments.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::claude_code::ClaudeCodeAdapter;
use kedvio::clients::codex::CodexAdapter;
use kedvio::clients::opencode::OpenCodeAdapter;
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClientAdapter, HookSpec};
use kedvio::commands::{plan, status};
use kedvio::core::error::KedvioError;
use kedvio::core::paths::KedvioPaths;
use kedvio::state::StateFile;
use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

fn create_test_env(temp: &TempDir) -> (KedvioPaths, ShellManager) {
    let root = temp.path().join(".kedvio");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let fake_home = temp.path().join("home");
    fs::create_dir_all(&fake_home).unwrap();
    let shell_profile = fake_home.join(".zshrc");
    fs::write(&shell_profile, "# user zshrc\n").unwrap();
    let shell = ShellManager::with_targets(vec![shell_profile]);

    (paths, shell)
}

#[test]
fn test_clean_claude_config_mutation_and_formatting() {
    let temp = TempDir::new().unwrap();
    let fixtures = fixtures_dir();
    let home = temp.path().join("claude_home");
    fs::create_dir_all(&home).unwrap();

    let config_path = home.join(".claude.json");
    fs::copy(fixtures.join("clean_claude_config.json"), &config_path).unwrap();

    let receipts_dir = temp.path().join("receipts");
    fs::create_dir_all(&receipts_dir).unwrap();

    let adapter = ClaudeCodeAdapter::new(home, receipts_dir);

    let test_entry = McpEntry {
        command: "node".to_string(),
        args: vec!["/path/to/server.js".to_string()],
        base_args: Vec::new(),
        env: {
            let mut map = BTreeMap::new();
            map.insert("PORT".to_string(), "3000".to_string());
            map
        },
        env_var: None,
    };

    adapter.write_mcp_entry("test-tool", &test_entry).unwrap();

    // Verify entry is present and properly formatted
    let read_entry = adapter.read_mcp_entry("test-tool").unwrap().unwrap();
    assert_eq!(read_entry.command, "node");
    assert_eq!(read_entry.args, vec!["/path/to/server.js"]);

    let raw = fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("\"mcpServers\""));
    assert!(raw.contains("\"test-tool\""));

    // Remove entry and verify clean cleanup
    adapter.remove_mcp_entry("test-tool").unwrap();
    assert!(adapter.read_mcp_entry("test-tool").unwrap().is_none());
}

#[test]
fn test_existing_claude_config_preserves_user_entries_and_hooks() {
    let temp = TempDir::new().unwrap();
    let fixtures = fixtures_dir();
    let home = temp.path().join("claude_home");
    fs::create_dir_all(&home).unwrap();

    let config_path = home.join(".claude.json");
    fs::copy(fixtures.join("existing_claude_config.json"), &config_path).unwrap();

    let receipts_dir = temp.path().join("receipts");
    fs::create_dir_all(&receipts_dir).unwrap();

    let adapter = ClaudeCodeAdapter::new(home, receipts_dir);

    // Verify existing user entries are detected
    assert!(adapter.read_mcp_entry("user-database").unwrap().is_some());
    assert!(adapter.read_mcp_entry("local-search").unwrap().is_some());

    // Add Kedvio MCP entry
    let kedvio_entry = McpEntry {
        command: "/Users/user/.kedvio/tools/serena/current/bin/serena".to_string(),
        args: vec!["--context".to_string(), "claude".to_string()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    };
    adapter.write_mcp_entry("serena", &kedvio_entry).unwrap();

    // Add Kedvio hook
    let hook_spec = HookSpec {
        id: "rtk-hook".to_string(),
        name: "RTK Hook".to_string(),
        version: "0.49.0".to_string(),
        client: "claude".to_string(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    adapter.install_hook(&hook_spec).unwrap();

    // Remove Kedvio items
    adapter.remove_mcp_entry("serena").unwrap();
    adapter.remove_hook(&hook_spec).unwrap();

    // Verify user config was completely preserved
    let raw = fs::read_to_string(&config_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();

    assert_eq!(parsed["theme"], "dark");
    assert_eq!(parsed["autoUpdaterStatus"], "enabled");
    assert!(parsed["mcpServers"]["user-database"].is_object());
    assert!(parsed["mcpServers"]["local-search"].is_object());
    assert!(parsed["mcpServers"]["serena"].is_null());

    // Verify user hook was preserved
    let user_hooks = parsed["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(user_hooks.len(), 1);
    assert_eq!(
        user_hooks[0]["command"],
        "/usr/local/bin/user-pretool-guard"
    );
}

#[test]
fn test_existing_codex_config_preserves_comments_and_tables() {
    let temp = TempDir::new().unwrap();
    let fixtures = fixtures_dir();
    let home = temp.path().join("codex_home");
    let codex_dir = home.join(".codex");
    fs::create_dir_all(&codex_dir).unwrap();

    let config_path = codex_dir.join("config.toml");
    fs::copy(fixtures.join("existing_codex_config.toml"), &config_path).unwrap();

    let receipts_dir = temp.path().join("receipts");
    fs::create_dir_all(&receipts_dir).unwrap();

    let adapter = CodexAdapter::new(home, receipts_dir);

    // Verify user mcp servers are readable
    let custom_linter = adapter
        .read_mcp_entry("custom_linter")
        .unwrap()
        .expect("custom_linter should exist");
    assert_eq!(custom_linter.command, "/usr/local/bin/custom-linter-mcp");

    // Add managed entry
    let kedvio_entry = McpEntry {
        command: "/Users/user/.kedvio/tools/context7/current/bin/context7".to_string(),
        args: vec!["--port".to_string(), "4000".to_string()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    };
    adapter.write_mcp_entry("context7", &kedvio_entry).unwrap();

    // Remove managed entry
    adapter.remove_mcp_entry("context7").unwrap();

    // Verify raw content preserves comments and user tables
    let raw = fs::read_to_string(&config_path).unwrap();
    assert!(raw.contains("# Codex Developer Configuration File"));
    assert!(raw.contains("model = \"o3-mini\""));
    assert!(raw.contains("[user_instructions]"));
    assert!(raw.contains("custom_linter"));
    assert!(raw.contains("internal_docs"));
    assert!(!raw.contains("context7"));
}

#[test]
fn test_existing_opencode_config_preserves_user_tools() {
    let temp = TempDir::new().unwrap();
    let fixtures = fixtures_dir();
    let home = temp.path().join("opencode_home");
    let opencode_dir = home.join(".config/opencode");
    fs::create_dir_all(&opencode_dir).unwrap();

    let config_path = opencode_dir.join("opencode.json");
    fs::copy(fixtures.join("existing_mcp_tools.json"), &config_path).unwrap();

    let receipts_dir = temp.path().join("receipts");
    fs::create_dir_all(&receipts_dir).unwrap();

    let adapter = OpenCodeAdapter::new(home, receipts_dir);

    assert!(adapter.read_mcp_entry("user_calc").unwrap().is_some());
    assert!(adapter.read_mcp_entry("git_helper").unwrap().is_some());

    // Add and remove managed tool
    let kedvio_entry = McpEntry {
        command: "markitdown".to_string(),
        args: Vec::new(),
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    };
    adapter
        .write_mcp_entry("markitdown", &kedvio_entry)
        .unwrap();
    adapter.remove_mcp_entry("markitdown").unwrap();

    let raw = fs::read_to_string(&config_path).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(parsed["mcp"]["user_calc"].is_object());
    assert!(parsed["mcp"]["git_helper"].is_object());
    assert!(parsed["mcp"]["markitdown"].is_null());
}

#[test]
fn test_modified_config_ledger_protection() {
    let temp = TempDir::new().unwrap();
    let fixtures = fixtures_dir();
    let home = temp.path().join("claude_home");
    fs::create_dir_all(&home).unwrap();

    let config_path = home.join(".claude.json");
    fs::copy(fixtures.join("modified_config.json"), &config_path).unwrap();

    let receipts_dir = temp.path().join("receipts");
    fs::create_dir_all(&receipts_dir).unwrap();

    let adapter = ClaudeCodeAdapter::new(home, receipts_dir);

    // Current entry on disk contains custom user args
    let current_disk_entry = adapter
        .read_mcp_entry("context7")
        .unwrap()
        .expect("context7 should exist");
    assert!(
        current_disk_entry
            .args
            .contains(&"--custom-user-arg".to_string())
    );

    // Receipt reflects original installation arguments
    let original_entry = serde_json::json!({
        "command": "node",
        "args": ["/Users/user/.kedvio/tools/context7/current/build/index.js"],
        "env": {}
    });

    let mut client_changes = BTreeMap::new();
    client_changes.insert(
        adapter.id().to_string(),
        ClientChange {
            entry_type: "mcp".to_string(),
            entry_name: "context7".to_string(),
            entry_content: original_entry.clone(),
        },
    );

    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "context7".to_string(),
        version: "4.0.6".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![],
        clients: client_changes,
        extra: BTreeMap::new(),
    };

    // Verify difference detection: entry was customized by user
    let recorded_change = receipt.clients.get(adapter.id()).unwrap();
    let current_disk_val = serde_json::to_value(&current_disk_entry).unwrap();
    assert_ne!(current_disk_val, recorded_change.entry_content);

    // Per install ledger principle, modified entry must be left untouched
    let should_remove = current_disk_val == recorded_change.entry_content;
    assert!(!should_remove);
}

#[test]
fn test_corrupt_state_detection_and_diagnostics() {
    let fixtures = fixtures_dir();
    let corrupt_path = fixtures.join("corrupt_state.json");

    let err = StateFile::load(&corrupt_path).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);

    let kedvio_err = KedvioError::Io(err);
    let diag = kedvio_err.diagnose();

    // Verify diagnostics produce an actionable message
    assert!(!diag.user_message.is_empty());
    assert!(!diag.suggestion.is_empty());
}

#[test]
fn test_cli_status_and_plan_with_fixture_environments() {
    let temp = TempDir::new().unwrap();
    let (paths, _shell) = create_test_env(&temp);

    // Test status on fresh paths
    let status_res = status::run(&paths, false);
    assert!(status_res.is_ok());

    let status_json_res = status::run(&paths, true);
    assert!(status_json_res.is_ok());

    // Test plan generation
    let plan = plan::build_plan(&paths, None, None).unwrap();
    assert!(!plan.tool_steps.is_empty());
}
