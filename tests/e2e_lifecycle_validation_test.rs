#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
//! End-to-end lifecycle validation tests.
//!
//! Tests the complete sequence across clean machine detection, tool planning,
//! multi-client integration verification, doctor diagnostics, updates, atomic rollback,
//! and clean uninstallation with zero-trace verification.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::claude_code::ClaudeCodeAdapter;
use kedvio::clients::codex::CodexAdapter;
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClientAdapter, HookSpec};
use kedvio::commands::{doctor, plan, rollback, status, uninstall, update};
use kedvio::core::paths::KedvioPaths;
use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

fn setup_environment(temp: &TempDir) -> (KedvioPaths, ShellManager, PathBuf, PathBuf) {
    let root = temp.path().join(".kedvio");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let fake_home = temp.path().join("home");
    fs::create_dir_all(&fake_home).unwrap();
    let shell_profile = fake_home.join(".zshrc");
    fs::write(&shell_profile, "# user zshrc\n").unwrap();
    let shell = ShellManager::with_targets(vec![shell_profile]);

    let claude_home = temp.path().join("claude_home");
    let codex_home = temp.path().join("codex_home");
    fs::create_dir_all(&claude_home).unwrap();
    fs::create_dir_all(&codex_home).unwrap();

    (paths, shell, claude_home, codex_home)
}

#[tokio::test]
async fn test_full_lifecycle_sequence() {
    let temp = TempDir::new().unwrap();
    let (paths, shell, claude_home, codex_home) = setup_environment(&temp);

    let claude = ClaudeCodeAdapter::new(claude_home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(codex_home.clone(), paths.receipts.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];

    // 1. Initial Clean State
    let initial_plan = plan::build_plan(&paths, None, None).expect("plan generation");
    assert_eq!(initial_plan.tool_steps.len(), 5);
    assert_eq!(initial_plan.runtime_steps.len(), 2);

    // Initial status verifies no tools installed
    let initial_status_res = status::run(&paths, true);
    assert!(initial_status_res.is_ok());

    // 2. Simulate complete installation of tools & receipts across Claude and Codex
    let mcp_tools = [
        ("context7", "4.9.15"),
        ("serena", "1.7.0"),
        ("codebase-memory", "0.10.8"),
    ];

    for (tool_id, version) in mcp_tools {
        let tool_dir = paths.tools.join(tool_id).join("versions").join(version);
        fs::create_dir_all(&tool_dir).unwrap();
        if tool_id == "context7" {
            let program = tool_dir.join(kedvio::integrations::context7::CONTEXT7_ENTRYPOINT_REL);
            fs::create_dir_all(program.parent().unwrap()).unwrap();
            fs::write(program, "").unwrap();
        }
        let current_symlink = paths.tools.join(tool_id).join("current");
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&tool_dir, &current_symlink);

        let mut client_changes = BTreeMap::new();

        // Write MCP entry to Claude Code
        let mcp_entry = McpEntry {
            command: format!("/path/to/{tool_id}"),
            args: vec!["--flag".to_string()],
            base_args: Vec::new(),
            env: BTreeMap::new(),
            env_var: None,
        };
        claude.write_mcp_entry(tool_id, &mcp_entry).unwrap();
        client_changes.insert(
            claude.id().to_string(),
            ClientChange {
                entry_type: "mcp".to_string(),
                entry_name: tool_id.to_string(),
                entry_content: serde_json::to_value(&mcp_entry).unwrap(),
            },
        );

        // Write MCP entry to Codex
        codex.write_mcp_entry(tool_id, &mcp_entry).unwrap();
        client_changes.insert(
            codex.id().to_string(),
            ClientChange {
                entry_type: "mcp".to_string(),
                entry_name: tool_id.to_string(),
                entry_content: serde_json::to_value(&mcp_entry).unwrap(),
            },
        );

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: tool_id.to_string(),
            version: version.to_string(),
            checksum: "sha256:verified".to_string(),
            installed_at: "2026-09-22T00:00:00Z".to_string(),
            paths: vec![paths.tools.join(tool_id)],
            clients: client_changes,
            extra: BTreeMap::from([(
                "source_commit".into(),
                serde_json::json!(kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT),
            )]),
        };
        receipt.save(&paths.receipts).unwrap();
    }

    let rtk = kedvio::integrations::rtk::RtkIntegration::new(paths.clone(), shell.clone());
    // MarkItDown, Ponytail, and RTK receipts
    for (tool_id, version) in [
        ("markitdown", "0.1.10"),
        ("ponytail", "1.0.0"),
        ("rtk", "1.4.0"),
    ] {
        let tool_dir = paths.tools.join(tool_id).join("versions").join(version);
        fs::create_dir_all(&tool_dir).unwrap();
        let current_symlink = paths.tools.join(tool_id).join("current");
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&tool_dir, &current_symlink);

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: tool_id.to_string(),
            version: version.to_string(),
            checksum: "sha256:verified".to_string(),
            installed_at: "2026-09-22T00:00:00Z".to_string(),
            paths: vec![paths.tools.join(tool_id)],
            clients: if tool_id == "rtk" {
                BTreeMap::from([(
                    "codex".into(),
                    ClientChange {
                        entry_type: "instructions".into(),
                        entry_name: "rtk".into(),
                        entry_content: serde_json::json!({"instructions":rtk.managed_instructions()}),
                    },
                )])
            } else {
                BTreeMap::new()
            },
            extra: BTreeMap::from([(
                "source_commit".into(),
                serde_json::json!(kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT),
            )]),
        };
        receipt.save(&paths.receipts).unwrap();
    }

    // Add shell profile block
    shell.ensure_path_block(&paths.root.join("bin")).unwrap();

    // Add managed instructions to Codex
    codex
        .write_tool_instructions("rtk", rtk.managed_instructions())
        .unwrap();

    // Add hook to Claude
    let hook_spec = HookSpec {
        id: "rtk".to_string(),
        name: "RTK Hook".to_string(),
        version: "1.4.0".to_string(),
        client: "claude".to_string(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    claude.install_hook(&hook_spec).unwrap();

    // 3. Verify status reports installed state
    let post_install_status = status::run(&paths, true);
    assert!(post_install_status.is_ok());

    // Verify plan now contains no uninstalled tools
    let empty_plan = plan::build_plan(&paths, None, None).unwrap();
    assert!(empty_plan.tool_steps.is_empty());

    // 4. Verify doctor runs against full installed state
    let doctor_status = doctor::run_with_adapters(&paths, &adapters, &shell, false);
    assert!(doctor_status.is_ok());

    // 5. Verify update check: tool at pinned catalog version returns false (up to date)
    let update_needed = update::update_single_tool(&paths, &adapters, &shell, "serena")
        .await
        .unwrap();
    assert!(!update_needed);

    // 6. Rollback verification: simulate a second version for serena
    let serena_dir = paths.tools.join("serena");
    let serena_v180 = serena_dir.join("versions/1.8.0");
    fs::create_dir_all(&serena_v180).unwrap();
    let serena_current = serena_dir.join("current");
    let _ = fs::remove_file(&serena_current);
    #[cfg(unix)]
    std::os::unix::fs::symlink(&serena_v180, &serena_current).unwrap();

    // First rollback switches current from 1.8.0 back to 1.7.0
    rollback::run(&paths, Some("serena")).expect("first rollback should succeed");
    let target = fs::read_link(&serena_current).unwrap();
    assert!(target.to_string_lossy().contains("1.7.0"));

    // Second rollback restores current back to 1.8.0
    rollback::run(&paths, Some("serena")).expect("second rollback should succeed");
    let target2 = fs::read_link(&serena_current).unwrap();
    assert!(target2.to_string_lossy().contains("1.8.0"));

    // 7. Clean Uninstall Execution
    uninstall::run_with_adapters(
        &paths, &adapters, &shell, false, // keep_cache
        false, // dry_run
        true,  // yes (non-interactive)
        false, // purge
    )
    .expect("uninstall should succeed");

    // 8. Verify client configs have ZERO Kedvio artifacts remaining
    for (tool_id, _) in mcp_tools {
        assert!(claude.read_mcp_entry(tool_id).unwrap().is_none());
        assert!(codex.read_mcp_entry(tool_id).unwrap().is_none());
    }
    assert!(claude.read_managed_instructions().is_none());
    assert!(codex.read_managed_instructions().is_none());

    // Verify tool, staging, and receipts directories were wiped
    assert!(!paths.tools.join("serena").exists());
    assert!(!paths.tools.join("context7").exists());
    assert!(!paths.receipts.exists());
    assert!(!paths.staging.exists());

    // 9. Post-uninstall doctor: state is clean, nothing installed
    let post_doctor_status = doctor::run_with_adapters(&paths, &adapters, &shell, false);
    assert!(post_doctor_status.is_ok());
}
