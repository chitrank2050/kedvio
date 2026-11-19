//! Integration tests for `kedvio mcp` enable, disable, and list commands.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::ClientAdapter;
use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
use kedvio::core::paths::KedvioPaths;
use kedvio::state::receipt::{ClientChange, Receipt};
use tempfile::TempDir;

fn make_test_entry(tool: &str) -> McpEntry {
    McpEntry {
        command: format!("/path/to/{tool}"),
        args: vec!["start".to_string()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    }
}

fn setup_test_env(temp: &TempDir) -> (KedvioPaths, McpClientAdapters) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let client_home = temp.path().join("client_home");
    fs::create_dir_all(&client_home).unwrap();

    let adapters = McpClientAdapters::with_home(client_home, &paths);
    (paths, adapters)
}

#[test]
fn mcp_disable_and_enable_toggles_opencode_enabled_flag() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);

    // Initial state: configure Serena for OpenCode
    let entry = make_test_entry("serena");
    adapters.opencode.write_mcp_entry("serena", &entry).unwrap();
    assert_eq!(
        adapters.opencode.is_mcp_enabled("serena").unwrap(),
        Some(true)
    );

    // Disable serena for opencode
    run_with_adapters(
        &paths,
        McpAction::Disable {
            tool: "serena".to_string(),
            client: Some("opencode".to_string()),
        },
        &adapters,
    )
    .unwrap();

    // Verify opencode.json now has "enabled": false
    assert_eq!(
        adapters.opencode.is_mcp_enabled("serena").unwrap(),
        Some(false)
    );

    // Enable serena back for opencode
    run_with_adapters(
        &paths,
        McpAction::Enable {
            tool: "serena".to_string(),
            client: Some("opencode".to_string()),
        },
        &adapters,
    )
    .unwrap();

    // Verify opencode.json now has "enabled": true
    assert_eq!(
        adapters.opencode.is_mcp_enabled("serena").unwrap(),
        Some(true)
    );
}

#[test]
fn mcp_disable_and_enable_claude_preserves_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);

    let entry = make_test_entry("context7");
    adapters.claude.write_mcp_entry("context7", &entry).unwrap();
    assert!(
        adapters
            .claude
            .read_mcp_entry("context7")
            .unwrap()
            .is_some()
    );

    // Save mock tool receipt so enable can find it
    let mut clients = BTreeMap::new();
    clients.insert(
        "claude".to_string(),
        ClientChange {
            entry_type: "mcp".to_string(),
            entry_name: "context7".to_string(),
            entry_content: serde_json::to_value(&entry).unwrap(),
        },
    );
    let receipt = Receipt {
        schema_version: 1,
        tool: "context7".to_string(),
        version: "4.0.6".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-26T00:00:00Z".to_string(),
        paths: Vec::new(),
        clients,
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();

    // Disable context7 for claude
    run_with_adapters(
        &paths,
        McpAction::Disable {
            tool: "context7".to_string(),
            client: Some("claude".to_string()),
        },
        &adapters,
    )
    .unwrap();
    assert!(
        adapters
            .claude
            .read_mcp_entry("context7")
            .unwrap()
            .is_none()
    );

    // Enable context7 back for claude
    run_with_adapters(
        &paths,
        McpAction::Enable {
            tool: "context7".to_string(),
            client: Some("claude".to_string()),
        },
        &adapters,
    )
    .unwrap();
    assert!(
        adapters
            .claude
            .read_mcp_entry("context7")
            .unwrap()
            .is_some()
    );
}

#[test]
fn mcp_non_mcp_tool_returns_clear_error() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);

    let result = run_with_adapters(
        &paths,
        McpAction::Enable {
            tool: "rtk".to_string(),
            client: Some("opencode".to_string()),
        },
        &adapters,
    );
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("not an MCP server"));
}

#[test]
fn mcp_list_runs_without_error() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);

    let result = run_with_adapters(&paths, McpAction::List { json: false }, &adapters);
    assert!(result.is_ok());

    let json_result = run_with_adapters(&paths, McpAction::List { json: true }, &adapters);
    assert!(json_result.is_ok());
}

#[test]
fn mcp_disable_reports_preserved_codex_entry_as_failure() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    adapters
        .codex
        .write_mcp_entry("serena", &make_test_entry("serena"))
        .unwrap();
    let cfg = adapters.codex.managed_files().remove(0);
    let edited = fs::read_to_string(&cfg)
        .unwrap()
        .replace("/path/to/serena", "/custom/serena");
    fs::write(&cfg, &edited).unwrap();

    let result = run_with_adapters(
        &paths,
        McpAction::Disable {
            tool: "serena".into(),
            client: Some("codex".into()),
        },
        &adapters,
    );
    assert!(result.unwrap_err().to_string().contains("still configured"));
    assert_eq!(fs::read_to_string(cfg).unwrap(), edited);
}
