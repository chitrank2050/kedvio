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
    let value: serde_json::Value = serde_json::from_str(&compacted_claude).unwrap();
    assert_eq!(
        value["mcpServers"]["weather"]["tools"][0]["name"],
        "get_forecast"
    );
    assert_eq!(
        value["mcpServers"]["weather"]["tools"][0]["inputSchema"]["type"],
        "object"
    );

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
            .starts_with("[3]{active,id,name,notes,score}:\n")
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
        "tool_input": { "command": "kubectl get nodes -o json --token toon-private-command-secret" },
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
    assert!(compacted_stdout.starts_with("[12]{id,latency_ms,node,region,status}:\n"));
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
    assert_eq!(list[0].command, None);
    let metadata_json = fs::read_to_string(store.meta_path(&list[0].id)).unwrap();
    let metadata: serde_json::Value = serde_json::from_str(&metadata_json).unwrap();
    assert!(metadata.get("command").is_none());
    assert!(!metadata_json.contains("toon-private-command-secret"));
    assert_eq!(
        store.load_content(list[0].short_id()).unwrap().as_bytes(),
        original_json.as_bytes()
    );

    let restored = store.load_content(&list[0].id).unwrap();
    assert_eq!(
        restored, original_json,
        "Artifact store must preserve original JSON byte-for-byte"
    );
}

fn compaction_fixture() -> (TempDir, KedvioPaths, McpClientAdapters, std::path::PathBuf) {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    let config = home.join(".claude.json");
    fs::write(
        &config,
        r#"{
  "unrelated": { "description": "Keep this setting", "number": 1e2 },
  "mcpServers": { "demo": { "command": "demo", "tools": [
    { "name": "read", "inputSchema": { "type": "object", "description": "Verbose schema" } }
  ] } }
}
"#,
    )
    .unwrap();
    let adapters = McpClientAdapters::with_home(home, &paths);
    (temp, paths, adapters, config)
}

fn compact(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
) -> Result<(), kedvio::core::error::KedvioError> {
    run_with_adapters(
        paths,
        McpAction::Compact {
            client: Some("claude".into()),
            aggressive: false,
        },
        adapters,
    )
}

fn uncompact(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
) -> Result<(), kedvio::core::error::KedvioError> {
    run_with_adapters(
        paths,
        McpAction::Uncompact {
            client: Some("claude".into()),
        },
        adapters,
    )
}

#[test]
fn restore_refuses_later_edits_and_keeps_recovery_backup() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    compact(&paths, &adapters).unwrap();
    let edited = format!("{}\n ", fs::read_to_string(&config).unwrap());
    fs::write(&config, &edited).unwrap();
    assert!(uncompact(&paths, &adapters).is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), edited);
    assert!(paths.receipts.join("claude_compact_backup.bak").is_file());
    assert!(compact(&paths, &adapters).is_err());
}

#[test]
fn failed_backup_prevents_configuration_mutation() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    let original = fs::read(&config).unwrap();
    fs::create_dir(paths.receipts.join("claude_compact_backup.bak")).unwrap();
    assert!(compact(&paths, &adapters).is_err());
    assert_eq!(fs::read(&config).unwrap(), original);
}

#[test]
fn legacy_backup_is_retained_without_unsafe_automatic_restore() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    let original = fs::read(&config).unwrap();
    fs::write(
        paths.receipts.join("claude_compact_backup.bak"),
        b"old settings",
    )
    .unwrap();
    assert!(uncompact(&paths, &adapters).is_err());
    assert_eq!(fs::read(&config).unwrap(), original);
}

#[test]
fn compact_preserves_unrelated_syntax_and_is_idempotent() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    compact(&paths, &adapters).unwrap();
    let first = fs::read_to_string(&config).unwrap();
    assert!(
        first.contains(r#""unrelated": { "description": "Keep this setting", "number": 1e2 }"#)
    );
    compact(&paths, &adapters).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), first);
    assert!(
        !paths.metrics.exists(),
        "configuration bytes are not model savings"
    );
    uncompact(&paths, &adapters).unwrap();
}

#[test]
fn ordinary_server_registration_is_unchanged() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    let text = "{\n  \"mcpServers\": {\"demo\": {\"command\": \"demo\"}}\n}\n";
    fs::write(&config, text).unwrap();
    compact(&paths, &adapters).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    assert!(!paths.receipts.join("claude_compact_backup.bak").exists());
}

#[test]
fn receipt_creation_failure_and_oversized_input_preserve_configuration() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    let original = fs::read(&config).unwrap();
    fs::create_dir(paths.receipts.join("claude_compact_receipt.json")).unwrap();
    assert!(compact(&paths, &adapters).is_err());
    assert_eq!(fs::read(&config).unwrap(), original);
    fs::remove_dir(paths.receipts.join("claude_compact_receipt.json")).unwrap();
    fs::write(&config, vec![b' '; 1024 * 1024 + 1]).unwrap();
    assert!(compact(&paths, &adapters).is_err());
    assert_eq!(fs::metadata(&config).unwrap().len(), 1024 * 1024 + 1);
}

#[cfg(unix)]
#[test]
fn private_backups_and_symlink_rejection() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (temp, paths, adapters, config) = compaction_fixture();
    compact(&paths, &adapters).unwrap();
    for name in ["claude_compact_backup.bak", "claude_compact_receipt.json"] {
        assert_eq!(
            fs::metadata(paths.receipts.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    let outside = temp.path().join("outside");
    fs::write(&outside, "PRESERVE").unwrap();
    fs::remove_file(&config).unwrap();
    symlink(&outside, &config).unwrap();
    assert!(uncompact(&paths, &adapters).is_err());
    assert_eq!(fs::read_to_string(&outside).unwrap(), "PRESERVE");
}

/// Dotfile managers keep the real settings elsewhere and link to them.
#[cfg(unix)]
#[test]
fn linked_settings_are_compacted_and_restored_through_the_link() {
    let (temp, paths, adapters, config) = compaction_fixture();
    let dotfiles = temp.path().join("dotfiles");
    fs::create_dir(&dotfiles).unwrap();
    let real = dotfiles.join("claude.json");
    fs::rename(&config, &real).unwrap();
    std::os::unix::fs::symlink(&real, &config).unwrap();
    let original = fs::read(&real).unwrap();

    compact(&paths, &adapters).unwrap();
    assert!(config.is_symlink());
    assert!(fs::read(&real).unwrap().len() < original.len());

    uncompact(&paths, &adapters).unwrap();
    assert!(config.is_symlink());
    assert_eq!(fs::read(&real).unwrap(), original);
}

#[test]
fn comments_and_non_tool_configuration_are_preserved() {
    let (_temp, paths, adapters, config) = compaction_fixture();
    let original = fs::read_to_string(&config)
        .unwrap()
        .replace("{\n", "{\n// retained comment\n");
    fs::write(&config, &original).unwrap();
    compact(&paths, &adapters).unwrap();
    assert!(
        fs::read_to_string(&config)
            .unwrap()
            .contains("// retained comment")
    );
    uncompact(&paths, &adapters).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
}
