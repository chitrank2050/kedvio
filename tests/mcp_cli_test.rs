//! Integration tests for `kedvio mcp` enable, disable, and list commands.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::ClientAdapter;
use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
use kedvio::commands::status;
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
        version: "4.9.15".to_string(),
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

#[test]
fn disabled_registration_state_is_cleared_by_rewrite_and_rejects_corruption() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    for adapter in [&adapters.claude as &dyn ClientAdapter, &adapters.codex] {
        let entry = make_test_entry("serena");
        adapter.write_mcp_entry("serena", &entry).unwrap();
        adapter.disable_mcp_entry("serena").unwrap();
        assert!(adapter.is_mcp_disabled("serena").unwrap());
        adapter.disable_mcp_entry("serena").unwrap();
        assert!(adapter.is_mcp_disabled("serena").unwrap());
        adapter.write_mcp_entry("serena", &entry).unwrap();
        adapter.remove_mcp_entry("serena").unwrap();
        assert!(!adapter.is_mcp_disabled("serena").unwrap());
        let marker = paths
            .receipts
            .join(format!("{}_serena.disabled", adapter.id()));
        fs::write(marker, "corrupted").unwrap();
        assert!(adapter.is_mcp_disabled("serena").is_err());
    }
}

#[test]
fn disable_does_not_record_success_when_state_cannot_be_written() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    fs::create_dir(paths.receipts.join("codex_serena.disabled")).unwrap();
    assert!(adapters.codex.disable_mcp_entry("serena").is_err());
}

#[test]
fn catalogue_toggles_respect_the_management_lock() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    adapters
        .codex
        .write_mcp_entry("serena", &make_test_entry("serena"))
        .unwrap();
    let _lock = kedvio::state::lock::StateLock::acquire(&paths.lock).unwrap();
    for action in [
        McpAction::Disable {
            tool: "serena".into(),
            client: Some("codex".into()),
        },
        McpAction::Enable {
            tool: "serena".into(),
            client: Some("codex".into()),
        },
    ] {
        assert!(run_with_adapters(&paths, action, &adapters).is_err());
        assert!(adapters.codex.read_mcp_entry("serena").unwrap().is_some());
        assert!(!adapters.codex.is_mcp_disabled("serena").unwrap());
    }
}

#[test]
fn disablement_records_support_custom_mcp_identifiers() {
    let temp = TempDir::new().unwrap();
    let (_, adapters) = setup_test_env(&temp);
    for adapter in [&adapters.claude as &dyn ClientAdapter, &adapters.codex] {
        for server in ["custom_linter", "org/server", "../server"] {
            adapter
                .write_mcp_entry(server, &make_test_entry(server))
                .unwrap();
            adapter.disable_mcp_entry(server).unwrap();
            assert!(adapter.is_mcp_disabled(server).unwrap());
            adapter
                .write_mcp_entry(server, &make_test_entry(server))
                .unwrap();
            assert!(!adapter.is_mcp_disabled(server).unwrap());
        }
    }
}

#[test]
fn status_separates_disabled_and_unregistered_mcp_clients() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    let version = kedvio::catalog::load_catalog().unwrap().tools["context7"]
        .version
        .clone();
    let entry = make_test_entry("context7");
    let mut clients = BTreeMap::new();
    for client in ["claude", "codex"] {
        clients.insert(
            client.to_string(),
            ClientChange {
                entry_type: "mcp".to_string(),
                entry_name: "context7".to_string(),
                entry_content: serde_json::to_value(&entry).unwrap(),
            },
        );
    }
    Receipt {
        schema_version: 1,
        tool: "context7".to_string(),
        version,
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-12-04T00:00:00Z".to_string(),
        paths: Vec::new(),
        clients,
        extra: BTreeMap::new(),
    }
    .save(&paths.receipts)
    .unwrap();
    adapters.claude.write_mcp_entry("context7", &entry).unwrap();
    adapters.codex.write_mcp_entry("context7", &entry).unwrap();
    let context7 = |adapters: &McpClientAdapters| {
        status::report(&paths, adapters)
            .unwrap()
            .tools
            .into_iter()
            .find(|tool| tool.id == "context7")
            .unwrap()
    };

    let tool = context7(&adapters);
    assert_eq!(tool.status, "ok");
    assert_eq!(tool.configured_clients, ["claude", "codex"]);

    adapters.claude.disable_mcp_entry("context7").unwrap();
    let tool = context7(&adapters);
    assert_eq!(tool.status, "ok");
    assert_eq!(tool.configured_clients, ["codex"]);
    assert_eq!(tool.disabled_clients, ["claude"]);

    adapters.codex.disable_mcp_entry("context7").unwrap();
    let tool = context7(&adapters);
    assert_eq!(tool.status, "disabled");
    assert!(tool.configured_clients.is_empty());

    // Removal without a recorded disablement is drift, not a choice.
    adapters.codex.write_mcp_entry("context7", &entry).unwrap();
    adapters.codex.remove_mcp_entry("context7").unwrap();
    let tool = context7(&adapters);
    assert_eq!(tool.status, "degraded");
    assert_eq!(tool.unregistered_clients, ["codex"]);
    assert_eq!(tool.disabled_clients, ["claude"]);
}

#[test]
fn status_reports_unreadable_client_config_without_failing() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    let version = kedvio::catalog::load_catalog().unwrap().tools["serena"]
        .version
        .clone();
    let entry = make_test_entry("serena");
    let mut clients = BTreeMap::new();
    clients.insert(
        "claude".to_string(),
        ClientChange {
            entry_type: "mcp".to_string(),
            entry_name: "serena".to_string(),
            entry_content: serde_json::to_value(&entry).unwrap(),
        },
    );
    Receipt {
        schema_version: 1,
        tool: "serena".to_string(),
        version,
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-12-04T00:00:00Z".to_string(),
        paths: Vec::new(),
        clients,
        extra: BTreeMap::new(),
    }
    .save(&paths.receipts)
    .unwrap();
    adapters.claude.write_mcp_entry("serena", &entry).unwrap();
    fs::write(
        adapters.claude.managed_files().remove(0),
        "not valid json {",
    )
    .unwrap();

    let report = status::report(&paths, &adapters).unwrap();
    let serena = report.tools.iter().find(|t| t.id == "serena").unwrap();
    assert_eq!(serena.status, "degraded");
    assert_eq!(serena.unreadable_clients, ["claude"]);
}

#[test]
fn disabling_an_unconfigured_server_records_nothing() {
    let temp = TempDir::new().unwrap();
    let (paths, adapters) = setup_test_env(&temp);
    run_with_adapters(
        &paths,
        McpAction::Disable {
            tool: "serena".into(),
            client: None,
        },
        &adapters,
    )
    .unwrap();
    assert!(!adapters.claude.is_mcp_disabled("serena").unwrap());
    assert!(!adapters.codex.is_mcp_disabled("serena").unwrap());
    assert!(!paths.receipts.join("claude_serena.disabled").exists());
}
