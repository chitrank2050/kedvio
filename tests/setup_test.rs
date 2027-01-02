//! Tests for setup orchestrator, plan builder, client detection, tool listing, and status reporting.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::clients::editors::{EditorAdapter, EditorKind};
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::commands::clients;
use kedvio::commands::plan;
use kedvio::commands::setup;
use kedvio::commands::status;
use kedvio::commands::tools;
use kedvio::core::paths::KedvioPaths;
use kedvio::state::receipt::{RECEIPT_SCHEMA_VERSION, Receipt};
use tempfile::TempDir;

fn setup_env(temp: &TempDir) -> (KedvioPaths, ShellManager) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let shell_profile = temp.path().join(".zshrc");
    fs::write(&shell_profile, "# user zshrc\n").unwrap();
    let shell_manager = ShellManager::with_targets(vec![shell_profile]);

    (paths, shell_manager)
}

fn setup_client_adapters(
    temp: &TempDir,
    paths: &KedvioPaths,
) -> (
    ClaudeCodeAdapter,
    EditorAdapter,
    CodexAdapter,
    OpenCodeAdapter,
) {
    let claude_home = temp.path().join("claude_home");
    let desktop_home = temp.path().join("desktop_home");
    let codex_home = temp.path().join("codex_home");
    let opencode_home = temp.path().join("opencode_home");

    fs::create_dir_all(&claude_home).unwrap();
    fs::create_dir_all(&desktop_home).unwrap();
    fs::create_dir_all(&codex_home).unwrap();
    fs::create_dir_all(&opencode_home).unwrap();

    let claude = ClaudeCodeAdapter::new(claude_home, paths.receipts.clone());
    let desktop = EditorAdapter::new(
        desktop_home,
        paths.receipts.clone(),
        EditorKind::ClaudeDesktop,
    );
    let codex = CodexAdapter::new(codex_home, paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(opencode_home, paths.receipts.clone());

    (claude, desktop, codex, opencode)
}

#[test]
fn test_plan_generation_detects_all_uninstalled_tools() {
    let temp = TempDir::new().unwrap();
    let (paths, _shell) = setup_env(&temp);

    let plan = plan::build_plan(&paths, None, None).expect("should build plan");

    // The recommended bundle is planned in a fresh environment.
    let tool_names: Vec<&str> = plan.tool_steps.iter().map(|s| s.name.as_str()).collect();
    assert!(tool_names.contains(&"MarkItDown"));
    assert!(tool_names.contains(&"Context7"));
    assert!(tool_names.contains(&"Serena"));
    assert!(!tool_names.contains(&"Codebase Memory"));
    assert!(tool_names.contains(&"Ponytail"));
    assert!(tool_names.contains(&"RTK"));

    // Runtimes needed for python and node tools
    let runtime_names: Vec<&str> = plan.runtime_steps.iter().map(|s| s.name.as_str()).collect();
    assert!(runtime_names.contains(&"Python runtime"));
    assert!(runtime_names.contains(&"Node runtime"));
}

#[test]
fn test_plan_targeting_specific_client() {
    let temp = TempDir::new().unwrap();
    let (paths, _shell) = setup_env(&temp);

    // Plan specifically for Codex
    let codex_plan = plan::build_plan(&paths, None, Some("codex")).expect("codex plan");
    for client in &codex_plan.clients {
        assert_eq!(client.id, "codex");
    }
    let codex_tools: Vec<&str> = codex_plan
        .tool_steps
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert!(codex_tools.contains(&"MarkItDown"));
    assert!(codex_tools.contains(&"Context7"));
    assert!(codex_tools.contains(&"Serena"));
    assert!(!codex_tools.contains(&"Codebase Memory"));
    assert!(codex_tools.contains(&"Ponytail"));
    assert!(codex_tools.contains(&"RTK"));

    // Plan specifically for OpenCode CLI
    let opencode_plan = plan::build_plan(&paths, None, Some("opencode")).expect("opencode plan");
    let opencode_tools: Vec<&str> = opencode_plan
        .tool_steps
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert!(opencode_tools.contains(&"MarkItDown"));
    assert!(opencode_tools.contains(&"Context7"));
    assert!(opencode_tools.contains(&"Serena"));
    assert!(!opencode_tools.contains(&"Codebase Memory"));
    assert!(opencode_tools.contains(&"RTK"));

    // Desktop and invalid clients return error in CLI-only mode
    assert!(plan::build_plan(&paths, None, Some("claude-desktop")).is_err());
    assert!(plan::build_plan(&paths, None, Some("unknown_client")).is_err());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn test_setup_dry_run_leaves_disk_untouched() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    setup::run_with_adapters(
        &paths,
        &adapters,
        shell,
        Some("codex"),
        &plan::resolve_tools(&[], Some("recommended"), Some("codex")).unwrap(),
        true,  // dry_run
        true,  // yes
        false, // json
        false, // compact
    )
    .await
    .expect("dry run should succeed");

    // No receipts or tools created
    let receipt_entries = fs::read_dir(&paths.receipts)
        .unwrap()
        .filter_map(Result::ok)
        .count();
    assert_eq!(receipt_entries, 0);

    let tools_entries = fs::read_dir(&paths.tools)
        .unwrap()
        .filter_map(Result::ok)
        .count();
    assert_eq!(tools_entries, 0);
}

#[test]
fn test_plan_and_clients_and_tools_commands() {
    let temp = TempDir::new().unwrap();
    let (paths, _shell) = setup_env(&temp);

    // Test tools list
    tools::run(&paths, false).expect("tools command should succeed");
    tools::run(&paths, true).expect("tools json command should succeed");

    // Test clients list
    clients::run(&paths, false).expect("clients command should succeed");
    clients::run(&paths, true).expect("clients json command should succeed");

    // Test plan command
    plan::run(&paths, None, false).expect("plan command should succeed");
    plan::run(&paths, Some("codex"), true).expect("plan json codex command should succeed");
}

#[test]
fn test_status_command_reports_uninstalled_then_installed() {
    let temp = TempDir::new().unwrap();
    let (paths, _shell) = setup_env(&temp);

    // Initial status: all missing
    status::run(&paths, false).expect("status command should succeed");
    status::run(&paths, true).expect("status json command should succeed");

    // Simulate installed tool by writing a valid receipt
    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "rtk".to_string(),
        version: "1.4.0".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![paths.tools.join("rtk")],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();

    // Verify status output handles mixed states
    status::run(&paths, false).expect("status command should succeed");
    status::run(&paths, true).expect("status json command should succeed");

    // Verify plan no longer includes installed RTK
    let plan = plan::build_plan(&paths, None, None).unwrap();
    let tool_names: Vec<&str> = plan.tool_steps.iter().map(|s| s.name.as_str()).collect();
    assert!(!tool_names.contains(&"RTK"));
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[tokio::test]
async fn test_setup_empty_when_all_installed() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    let all_tools = [
        ("markitdown", "0.1.10"),
        ("context7", "4.9.15"),
        ("serena", "1.7.0"),
        ("codebase-memory", "0.10.8"),
        ("ponytail", "1.0.0"),
        ("rtk", "1.4.0"),
    ];

    for (tool, version) in all_tools {
        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: tool.to_string(),
            version: version.to_string(),
            checksum: "sha256:dummy".to_string(),
            installed_at: "2026-09-22T00:00:00Z".to_string(),
            paths: vec![paths.tools.join(tool)],
            clients: BTreeMap::new(),
            extra: BTreeMap::from([(
                "source_commit".into(),
                serde_json::json!(kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT),
            )]),
        };
        receipt.save(&paths.receipts).unwrap();
    }

    let plan = plan::build_plan(&paths, None, None).unwrap();
    assert!(plan.tool_steps.is_empty());

    let cbm_before =
        serde_json::to_value(Receipt::load(&paths.receipts, "codebase-memory", "0.10.8").unwrap())
            .unwrap();
    // Run setup on already complete setup
    setup::run_with_adapters(
        &paths,
        &adapters,
        shell,
        None,
        &plan::resolve_tools(&[], Some("recommended"), None).unwrap(),
        false,
        true,
        false,
        false,
    )
    .await
    .expect("setup should succeed when already installed");
    assert_eq!(
        serde_json::to_value(Receipt::load(&paths.receipts, "codebase-memory", "0.10.8").unwrap())
            .unwrap(),
        cbm_before
    );
}

#[test]
fn codebase_memory_requires_explicit_selection_and_discloses_daemon_in_preview() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let recommended = plan::resolve_tools(&[], Some("recommended"), Some("codex")).unwrap();
    assert!(!recommended.iter().any(|id| id == "codebase-memory"));
    let selected = plan::resolve_tools(&["codebase-memory".into()], None, Some("codex")).unwrap();
    assert_eq!(selected, ["codebase-memory"]);
    let preview = plan::build_plan_for_tools(&paths, Some(&[]), Some("codex"), &selected).unwrap();
    let step = preview
        .tool_steps
        .iter()
        .find(|step| step.name == "Codebase Memory")
        .unwrap();
    assert!(
        step.detail
            .contains("detached per-user local coordination daemon")
    );
    assert_eq!(step.estimated_size.as_deref(), Some("~15 MB"));
    assert!(
        serde_json::to_string(&preview)
            .unwrap()
            .contains("detached per-user local coordination daemon")
    );
    assert!(
        !paths.root.exists(),
        "preview must not install or create state"
    );
}

#[test]
fn additional_presets_include_codebase_memory_and_respect_client_compatibility() {
    for preset in ["full", "focused"] {
        let tools = plan::resolve_tools(&[], Some(preset), None).unwrap();
        assert_eq!(tools.len(), 6);
        assert!(tools.iter().any(|tool| tool == "codebase-memory"));

        let tools = plan::resolve_tools(&[], Some(preset), Some("opencode")).unwrap();
        assert!(tools.iter().any(|tool| tool == "codebase-memory"));
        assert!(!tools.iter().any(|tool| tool == "ponytail"));
    }
    let tools = plan::resolve_tools(&[], Some("recommended"), None).unwrap();
    assert!(!tools.iter().any(|tool| tool == "codebase-memory"));
}
