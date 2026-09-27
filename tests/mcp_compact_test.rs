//! Integration tests for MCP tool schema compacting and uncompacting across clients.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;

use kedvio::clients::ClaudeCodeAdapter;
use kedvio::clients::OpenCodeAdapter;
use kedvio::clients::codex::CodexAdapter;
use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
use kedvio::core::paths::KedvioPaths;
use tempfile::TempDir;

#[test]
fn test_mcp_compact_and_uncompact_lifecycle() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let home = temp.path().join("user_home");
    fs::create_dir_all(&home).unwrap();

    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());

    let adapters = McpClientAdapters {
        claude,
        codex,
        opencode,
    };

    // Seed Claude Code config with verbose tool schema
    let claude_cfg = home.join(".claude.json");
    let original_claude_json = r#"{
  "mcpServers": {
    "weather": {
      "command": "weather-cli",
      "args": ["run"],
      "tools": [
        {
          "name": "get_forecast",
          "description": "Fetch weather forecast for city. Detailed explanation here.",
          "inputSchema": {
            "title": "ForecastArgs",
            "type": "object",
            "properties": {
              "city": {
                "type": "string",
                "description": "Name of the target city for forecast query."
              }
            },
            "required": ["city"]
          }
        }
      ]
    }
  }
}
"#;
    fs::write(&claude_cfg, original_claude_json).unwrap();

    // Run compact on all clients
    run_with_adapters(
        &paths,
        McpAction::Compact {
            client: None,
            aggressive: false,
        },
        &adapters,
    )
    .unwrap();

    let compacted_claude = fs::read_to_string(&claude_cfg).unwrap();
    assert!(compacted_claude.len() < original_claude_json.len());
    assert!(!compacted_claude.contains("Name of the target city for forecast query"));
    assert!(compacted_claude.contains("\"name\":\"get_forecast\""));
    assert!(compacted_claude.contains("\"type\":\"string\""));

    // Verify backup was saved
    let backup_path = paths.receipts.join("claude_compact_backup.bak");
    assert!(backup_path.exists());
    let backup_content = fs::read_to_string(&backup_path).unwrap();
    assert_eq!(backup_content, original_claude_json);

    // Run uncompact on all clients
    run_with_adapters(
        &paths,
        McpAction::Uncompact {
            client: Some("claude".to_string()),
        },
        &adapters,
    )
    .unwrap();

    let restored_claude = fs::read_to_string(&claude_cfg).unwrap();
    assert_eq!(restored_claude, original_claude_json);
    assert!(
        !backup_path.exists(),
        "Backup must be cleaned up after uncompact"
    );
}
