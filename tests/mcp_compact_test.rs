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
        ..McpClientAdapters::with_home(home.clone(), &paths)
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

#[test]
fn test_minified_schema_preserves_functional_validation_constraints() {
    let schema_json = r#"{
  "name": "deploy_service",
  "description": "Deploys a containerized service to the target cluster with advanced routing and health checks.",
  "inputSchema": {
    "title": "DeployParams",
    "$schema": "http://json-schema.org/draft-07/schema#",
    "type": "object",
    "required": ["service_name", "environment", "replicas"],
    "properties": {
      "service_name": {
        "type": "string",
        "description": "Unique identifier of the microservice."
      },
      "environment": {
        "type": "string",
        "enum": ["staging", "production"],
        "description": "Target deployment environment."
      },
      "replicas": {
        "type": "integer",
        "minimum": 1,
        "maximum": 50,
        "description": "Desired replica count."
      },
      "tags": {
        "type": "array",
        "items": { "type": "string" },
        "description": "Optional metadata tags."
      }
    }
  }
}"#;

    let mut parsed: serde_json::Value = serde_json::from_str(schema_json).unwrap();
    let options = kedvio::integrations::schema::SchemaMinifyOptions::aggressive();
    kedvio::integrations::schema::minify_tool_definition(&mut parsed, &options);

    // Verify descriptions and title are pruned
    assert!(parsed.get("description").is_none());
    assert!(parsed["inputSchema"].get("title").is_none());
    assert!(
        parsed["inputSchema"]["properties"]["service_name"]
            .get("description")
            .is_none()
    );
    assert!(
        parsed["inputSchema"]["properties"]["environment"]
            .get("description")
            .is_none()
    );
    assert!(
        parsed["inputSchema"]["properties"]["replicas"]
            .get("description")
            .is_none()
    );
    assert!(
        parsed["inputSchema"]["properties"]["tags"]
            .get("description")
            .is_none()
    );

    // Verify all validation constraints are 100% preserved
    assert_eq!(parsed["name"], "deploy_service");
    assert_eq!(parsed["inputSchema"]["type"], "object");
    assert_eq!(
        parsed["inputSchema"]["properties"]["service_name"]["type"],
        "string"
    );
    assert_eq!(
        parsed["inputSchema"]["properties"]["environment"]["type"],
        "string"
    );
    assert_eq!(
        parsed["inputSchema"]["properties"]["environment"]["enum"],
        serde_json::json!(["staging", "production"])
    );
    assert_eq!(
        parsed["inputSchema"]["properties"]["replicas"]["type"],
        "integer"
    );
    assert_eq!(
        parsed["inputSchema"]["properties"]["replicas"]["minimum"],
        1
    );
    assert_eq!(
        parsed["inputSchema"]["properties"]["replicas"]["maximum"],
        50
    );
    assert_eq!(parsed["inputSchema"]["properties"]["tags"]["type"], "array");
    assert_eq!(
        parsed["inputSchema"]["properties"]["tags"]["items"]["type"],
        "string"
    );
    assert_eq!(
        parsed["inputSchema"]["required"],
        serde_json::json!(["service_name", "environment", "replicas"])
    );
}

#[test]
fn test_toon_tabular_transformer_fact_preservation_and_roundtrip() {
    let original_records = vec![
        serde_json::json!({
            "id": 1,
            "name": "alpha",
            "active": true,
            "score": 98.5,
            "notes": "normal note"
        }),
        serde_json::json!({
            "id": 2,
            "name": "beta",
            "active": false,
            "score": 72.0,
            "notes": "note with, commas, and \"quotes\""
        }),
        serde_json::json!({
            "id": 3,
            "name": "gamma",
            "active": true,
            "score": 100.0,
            "notes": "clean"
        }),
    ];

    let original_json = serde_json::to_string_pretty(&original_records).unwrap();
    let toon_res =
        kedvio::optimizer::toon::try_encode_toon(&original_json).expect("should encode to TOON");

    assert_eq!(toon_res.record_count, 3);
    assert!(toon_res.toon_bytes < toon_res.original_bytes);
    assert!(
        toon_res
            .formatted
            .starts_with("items[3]{active,id,name,notes,score}:\n")
    );

    // Verify row contents preserve facts
    assert!(
        toon_res
            .formatted
            .contains("true,1,\"alpha\",\"normal note\",98.5")
    );
    assert!(
        toon_res
            .formatted
            .contains("false,2,\"beta\",\"note with, commas, and \\\"quotes\\\"\",72")
    );
    assert!(
        toon_res
            .formatted
            .contains("true,3,\"gamma\",\"clean\",100")
    );
}

#[test]
fn test_toon_hook_transient_compaction_and_artifact_retrieval() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().unwrap();
    std::fs::write(&paths.optimizer_enabled, b"enabled\n").unwrap();

    let records: Vec<serde_json::Value> = (1..=12)
        .map(|i| {
            serde_json::json!({
                "id": i,
                "node": format!("cluster-node-{i:02}"),
                "status": if i % 3 == 0 { "offline" } else { "online" },
                "latency_ms": i * 15,
                "region": "us-east-1"
            })
        })
        .collect();

    let original_json = serde_json::to_string_pretty(&records).unwrap();
    let original_bytes = original_json.len();

    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": { "command": "kubectl get nodes -o json" },
        "tool_response": {
            "stdout": original_json,
            "stderr": "",
            "interrupted": false
        }
    });

    let mut output = Vec::new();
    kedvio::optimizer::run_claude_hook(
        &paths,
        std::io::Cursor::new(serde_json::to_vec(&payload).unwrap()),
        &mut output,
    );

    assert!(!output.is_empty(), "Hook should emit compacted output");
    let result: serde_json::Value = serde_json::from_slice(&output).unwrap();
    let compacted_stdout = result["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
        .as_str()
        .unwrap();

    // Verify TOON header and records
    assert!(compacted_stdout.contains("items[12]{id,latency_ms,node,region,status}:"));
    assert!(compacted_stdout.contains("cluster-node-01"));
    assert!(compacted_stdout.contains("cluster-node-12"));
    assert!(compacted_stdout.len() < original_json.len());

    // Verify breadcrumb format
    assert!(compacted_stdout.contains("[Kedvio: TOON-compacted 12 records"));
    assert!(compacted_stdout.contains("Retrieve full output with 'kedvio expand"));

    // Verify reversible artifact storage: load_content must match byte-for-byte
    let store = kedvio::state::artifacts::ArtifactStore::new(&paths.artifacts);
    let list = store.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].byte_count, original_bytes);
    assert_eq!(
        list[0].command.as_deref(),
        Some("kubectl get nodes -o json")
    );

    let restored = store.load_content(&list[0].id).unwrap();
    assert_eq!(
        restored, original_json,
        "Artifact store must preserve original JSON byte-for-byte"
    );
}
