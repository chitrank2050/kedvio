//! Tests for doctor diagnosis, drift detection, user modification preservation, and automated repair.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::editors::{EditorAdapter, EditorKind};
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::commands::doctor;
use kedvio::commands::repair;
use kedvio::core::paths::KedvioPaths;
use kedvio::health::doctor::diagnose;
use kedvio::health::drift::DriftKind;
use kedvio::health::repair::{RepairAction, apply_repairs, plan_repairs, scope_repairs};
use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};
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

fn mock_installed_mcp_tool(
    paths: &KedvioPaths,
    tool_id: &str,
    version: &str,
    adapter: &dyn ClientAdapter,
) {
    let tool_dir = paths.tools.join(tool_id);
    let version_dir = tool_dir.join("versions").join(version);
    fs::create_dir_all(&version_dir).unwrap();

    let current_symlink = tool_dir.join("current");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&version_dir, &current_symlink).unwrap();

    let mcp_entry = McpEntry {
        command: format!("{}/bin", version_dir.display()),
        args: vec!["--stdio".to_string()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    };

    adapter.write_mcp_entry(tool_id, &mcp_entry).unwrap();

    let mut client_changes = BTreeMap::new();
    client_changes.insert(
        adapter.id().to_string(),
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
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![tool_dir],
        clients: client_changes,
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();
}

#[test]
fn test_doctor_healthy_installed_system() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    mock_installed_mcp_tool(&paths, "codebase-memory", "0.10.8", &claude);

    let report = diagnose(&paths, &adapters, &shell).expect("diagnose should succeed");

    let cbm = report
        .tools
        .iter()
        .find(|t| t.id == "codebase-memory")
        .unwrap();
    assert!(cbm.installed);
    assert!(cbm.healthy);

    // No issues on codebase-memory
    let cbm_issues: Vec<_> = report
        .issues
        .iter()
        .filter(|i| i.tool_id == "codebase-memory")
        .collect();
    assert!(cbm_issues.is_empty());
}

#[test]
fn test_drift_detects_missing_symlink_and_config() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    mock_installed_mcp_tool(&paths, "codebase-memory", "0.10.8", &claude);

    // 1. Break current symlink
    let symlink = paths.tools.join("codebase-memory/current");
    fs::remove_file(&symlink).unwrap();

    // 2. Break MCP config
    claude.remove_mcp_entry("codebase-memory").unwrap();

    let report = diagnose(&paths, &adapters, &shell).expect("diagnose should succeed");

    let missing_symlink = report
        .issues
        .iter()
        .find(|i| i.tool_id == "codebase-memory" && i.component == "current_symlink");
    assert!(missing_symlink.is_some());
    assert_eq!(missing_symlink.unwrap().kind, DriftKind::Missing);
    assert!(missing_symlink.unwrap().repairable);

    let missing_mcp = report
        .issues
        .iter()
        .find(|i| i.tool_id == "codebase-memory" && i.component == "claude_mcp");
    assert!(missing_mcp.is_some());
    assert_eq!(missing_mcp.unwrap().kind, DriftKind::Missing);
    assert!(missing_mcp.unwrap().repairable);
}

#[test]
fn test_user_modified_config_is_preserved_and_not_repaired() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    mock_installed_mcp_tool(&paths, "codebase-memory", "0.10.8", &claude);

    // Modify the entry intentionally (user customized ~/.claude.json)
    let config_path = temp.path().join("claude_home/.claude.json");
    let mut config_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config_path).unwrap()).unwrap();
    config_json["mcpServers"]["codebase-memory"]["env"]["USER_CUSTOM_ENV"] = serde_json::json!("1");
    fs::write(&config_path, serde_json::to_string(&config_json).unwrap()).unwrap();

    let custom_entry = claude.read_mcp_entry("codebase-memory").unwrap().unwrap();

    let report = diagnose(&paths, &adapters, &shell).unwrap();

    let issue = report
        .issues
        .iter()
        .find(|i| i.tool_id == "codebase-memory" && i.component == "claude_mcp")
        .expect("should detect user-modified entry");

    assert_eq!(issue.kind, DriftKind::UserModified);
    assert!(
        !issue.repairable,
        "User-modified entries must not be marked repairable"
    );

    // Ensure plan_repairs excludes it
    let planned = plan_repairs(&report);
    assert!(
        planned
            .iter()
            .all(|a| !(a.tool_id == "codebase-memory" && a.component == "claude_mcp")),
        "Planned repairs must NEVER touch user-modified configuration!"
    );

    // Apply any repairs and verify user config is preserved untouched
    let count = apply_repairs(&paths, &planned, &adapters, &shell).unwrap();
    assert_eq!(count, 0);

    let live_after = claude.read_mcp_entry("codebase-memory").unwrap().unwrap();
    assert_eq!(live_after, custom_entry);
}

#[test]
fn test_repair_restores_symlink() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    mock_installed_mcp_tool(&paths, "codebase-memory", "0.10.8", &claude);

    // Remove the current symlink
    let symlink = paths.tools.join("codebase-memory/current");
    fs::remove_file(&symlink).unwrap();
    assert!(!symlink.exists());

    // Diagnose and plan repairs
    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let planned = plan_repairs(&report);
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].component, "current_symlink");

    // Apply repairs
    let applied = apply_repairs(&paths, &planned, &adapters, &shell).unwrap();
    assert_eq!(applied, 1);

    // Verify current symlink was restored and points to version directory
    assert!(symlink.exists());
    let target = fs::read_link(&symlink).unwrap();
    assert!(target.ends_with("0.10.8"));
}

#[test]
fn repair_restores_the_numerically_latest_version() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let tool = paths.tools.join("markitdown");
    for version in ["0.1.2", "0.1.10"] {
        fs::create_dir_all(tool.join("versions").join(version)).unwrap();
    }
    let action = RepairAction {
        tool_id: "markitdown".into(),
        component: "current_symlink".into(),
        description: String::new(),
    };
    assert_eq!(apply_repairs(&paths, &[action], &[], &shell).unwrap(), 1);
    assert!(
        fs::read_link(tool.join("current"))
            .unwrap()
            .ends_with("0.1.10")
    );
}

#[test]
fn test_doctor_and_repair_commands() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Run doctor command
    doctor::run_with_adapters(&paths, &adapters, &shell, false).unwrap();
    doctor::run_with_adapters(&paths, &adapters, &shell, true).unwrap();

    // Run repair command dry-run and non-interactive
    repair::run_with_adapters(&paths, &adapters, &shell, true, true).unwrap();
    repair::run_with_adapters(&paths, &adapters, &shell, true, false).unwrap();
}

#[test]
fn test_doctor_and_repair_corrupt_metrics_ledger() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Create a corrupt metrics file
    fs::write(&paths.metrics, b"NOT VALID JSON LINES\n").unwrap();

    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let metrics_issue = report
        .issues
        .iter()
        .find(|i| i.tool_id == "metrics" && i.component == "ledger")
        .expect("should detect corrupt metrics ledger");
    assert!(metrics_issue.repairable);

    let planned = plan_repairs(&report);
    assert!(
        planned
            .iter()
            .any(|a| a.tool_id == "metrics" && a.component == "ledger")
    );

    let count = apply_repairs(&paths, &planned, &adapters, &shell).unwrap();
    assert!(count >= 1);

    // Verify metrics ledger is now valid and readable
    let healed = kedvio::metrics::MetricsLedger::load(&paths.metrics).unwrap();
    assert_eq!(healed.events.len(), 0);
}

fn metrics_backups(paths: &KedvioPaths) -> Vec<PathBuf> {
    fs::read_dir(paths.metrics.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().contains("metrics.corrupt."))
        .collect()
}

#[test]
fn repair_keeps_the_original_ledger_and_every_readable_event() {
    let event = r#"{"timestamp":"2026-09-22T00:00:00Z","client":"codex","source":"rtk","input_bytes":100,"output_bytes":40,"failed_open":false}"#;
    for (header, kept_field) in [
        (r#"{"header":{"schema_version":2,"future":"kept"}}"#, true),
        (r#"{"header":{"sche"#, false),
    ] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let original = format!("{header}\n{event}\n{{\"timest\n{event}\n");
        fs::write(&paths.metrics, &original).unwrap();

        let report = diagnose(&paths, &[], &shell).unwrap();
        let planned = scope_repairs(plan_repairs(&report), Some("metrics"));
        assert_eq!(planned.len(), 1);
        assert_eq!(apply_repairs(&paths, &planned, &[], &shell).unwrap(), 1);

        let healed = kedvio::metrics::MetricsLedger::load(&paths.metrics).unwrap();
        assert_eq!(healed.events.len(), 2);
        assert_eq!(healed.extra.contains_key("future"), kept_field);
        let backups = metrics_backups(&paths);
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(&backups[0]).unwrap(), original);
        let report = diagnose(&paths, &[], &shell).unwrap();
        assert!(!report.issues.iter().any(|i| i.tool_id == "metrics"));
    }
}

#[cfg(unix)]
#[test]
fn repair_changes_nothing_when_the_ledger_backup_fails() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    fs::write(&paths.metrics, b"NOT VALID JSON LINES\n").unwrap();
    let planned = scope_repairs(
        plan_repairs(&diagnose(&paths, &[], &shell).unwrap()),
        Some("metrics"),
    );
    let directory = paths.metrics.parent().unwrap();
    // The lock already exists, so only creating the backup is refused.
    fs::write(&paths.metrics_lock, b"").unwrap();
    fs::set_permissions(directory, fs::Permissions::from_mode(0o500)).unwrap();
    let result = apply_repairs(&paths, &planned, &[], &shell);
    fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(result.unwrap_err().to_string().contains("back up"));
    assert_eq!(fs::read(&paths.metrics).unwrap(), b"NOT VALID JSON LINES\n");
    assert!(metrics_backups(&paths).is_empty());
}

#[test]
fn repair_leaves_a_ledger_from_a_newer_version_alone() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let newer = "{\"header\":{\"schema_version\":99}}\n";
    fs::write(&paths.metrics, newer).unwrap();
    let report = diagnose(&paths, &[], &shell).unwrap();
    let issue = report.issues.iter().find(|i| i.tool_id == "metrics");
    assert!(!issue.unwrap().repairable);
    let action = kedvio::health::repair::RepairAction {
        tool_id: "metrics".into(),
        component: "ledger".into(),
        description: String::new(),
    };
    assert!(apply_repairs(&paths, &[action], &[], &shell).is_err());
    assert_eq!(fs::read_to_string(&paths.metrics).unwrap(), newer);
}

#[test]
fn test_doctor_and_repair_orphaned_optimizer_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    let receipt = paths
        .receipts
        .join("claude_code_hook_kedvio-output-optimizer.json");
    fs::write(&receipt, b"{}").unwrap();

    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let issue = report
        .issues
        .iter()
        .find(|i| i.tool_id == "optimizer" && i.component == "claude_receipt")
        .expect("should detect orphaned optimizer receipt");
    assert!(issue.repairable);

    let planned = plan_repairs(&report);
    let count = apply_repairs(&paths, &planned, &adapters, &shell).unwrap();
    assert_eq!(count, 1);
    assert!(!receipt.exists());
}

#[test]
fn test_doctor_and_repair_stale_artifacts() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    let store = kedvio::state::artifacts::ArtifactStore::new(&paths.artifacts);
    let meta = store
        .store("stale tool output content", Some("test-client"), None)
        .unwrap();

    let log_path = store.log_path(&meta.id);
    assert!(log_path.exists());

    // Age the artifact file by 8 days using std::fs::FileTimes
    let file = std::fs::File::options()
        .write(true)
        .open(&log_path)
        .unwrap();
    let eight_days_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(8 * 86400);
    file.set_times(std::fs::FileTimes::new().set_modified(eight_days_ago))
        .unwrap();
    drop(file);

    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let issue = report
        .issues
        .iter()
        .find(|i| i.tool_id == "artifacts" && i.component == "store")
        .expect("should detect stale artifacts");
    assert!(issue.repairable);

    let planned = plan_repairs(&report);
    assert!(planned[0].description.starts_with("Delete "), "{planned:?}");
    assert!(
        planned[0].description.contains("older than 7 days"),
        "{planned:?}"
    );
    // The plan names the person's own limits, not the defaults.
    let limits = |days| kedvio::state::artifacts::Limits { days, max_mb: 50 };
    store.set_limits(limits(3)).unwrap();
    let chosen = plan_repairs(&diagnose(&paths, &adapters, &shell).unwrap());
    assert!(
        chosen[0].description.contains("older than 3 days"),
        "{chosen:?}"
    );
    // With damaged limits nothing is judged against defaults the person may not have chosen.
    let file = paths.root.join("artifacts.limits.json");
    fs::write(&file, "{").unwrap();
    let damaged = diagnose(&paths, &adapters, &shell).unwrap();
    let parts: Vec<_> = damaged
        .issues
        .iter()
        .filter(|i| i.tool_id == "artifacts")
        .map(|i| i.component.as_str())
        .collect();
    assert_eq!(parts, ["limits"]);
    fs::remove_file(&file).unwrap();
    let count = apply_repairs(&paths, &planned, &adapters, &shell).unwrap();
    assert_eq!(count, 1);

    // Verify stale artifact was pruned
    assert!(!log_path.exists());
}

#[test]
fn artifact_warning_names_only_the_limit_that_was_passed() {
    for (old, large, expected) in [
        (
            true,
            false,
            "Artifact store has 1 artifact older than 7 days",
        ),
        (false, true, "Artifact store uses 60.0 MB, more than 50 MB"),
        (
            true,
            true,
            "Artifact store has 1 artifact older than 7 days and uses 60.0 MB, more than 50 MB",
        ),
    ] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        fs::create_dir_all(&paths.artifacts).unwrap();
        let file =
            fs::File::create(paths.artifacts.join(format!("{}.log", "a".repeat(64)))).unwrap();
        if large {
            file.set_len(60 * 1024 * 1024).unwrap();
        }
        if old {
            let modified = std::time::SystemTime::now() - std::time::Duration::from_secs(8 * 86400);
            file.set_times(fs::FileTimes::new().set_modified(modified))
                .unwrap();
        }
        let report = diagnose(&paths, &[], &shell).unwrap();
        let issue = report
            .issues
            .iter()
            .find(|issue| issue.tool_id == "artifacts")
            .unwrap();
        assert_eq!(
            serde_json::to_value(issue).unwrap(),
            serde_json::json!({
                "tool_id": "artifacts",
                "component": "store",
                "kind": "ConfigDrift",
                "description": expected,
                "repairable": true
            })
        );
    }
}

#[test]
fn test_doctor_and_repair_cache_alignment() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Seed Claude Code config with out-of-order mcpServers keys
    let claude_cfg = claude.managed_files().into_iter().next().unwrap();
    if let Some(parent) = claude_cfg.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &claude_cfg,
        r#"{
  "mcpServers": {
    "zebra": {
      "command": "z"
    },
    "alpha": {
      "command": "a"
    }
  }
}
"#,
    )
    .unwrap();

    // Seed OpenCode config with out-of-order mcp keys
    let opencode_cfg = opencode.managed_files().into_iter().next().unwrap();
    if let Some(parent) = opencode_cfg.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &opencode_cfg,
        r#"{
  "mcp": {
    "zebra": {
      "type": "local"
    },
    "alpha": {
      "type": "local"
    }
  }
}
"#,
    )
    .unwrap();

    // Seed Codex config with out-of-order [mcp_servers]
    let codex_cfg = codex.managed_files().into_iter().next().unwrap();
    if let Some(parent) = codex_cfg.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &codex_cfg,
        r#"[mcp_servers.zebra]
command = "z"

[mcp_servers.alpha]
command = "a"
"#,
    )
    .unwrap();

    let originals =
        [&claude_cfg, &opencode_cfg, &codex_cfg].map(|path| fs::read_to_string(path).unwrap());

    // Diagnose should flag cache alignment issues on all 3 clients
    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let cache_issues: Vec<_> = report
        .issues
        .iter()
        .filter(|i| i.component == "cache_alignment")
        .collect();
    assert_eq!(
        cache_issues.len(),
        3,
        "Doctor should detect cache alignment drift across Claude, OpenCode, and Codex"
    );

    // Apply repairs
    let planned = plan_repairs(&report);
    let count = apply_repairs(&paths, &planned, &adapters, &shell).unwrap();
    assert_eq!(count, 3, "All 3 cache alignment issues should be repaired");

    let mut saved: Vec<String> = fs::read_dir(&paths.backups)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    saved.sort();
    let mut before = originals.to_vec();
    before.sort();
    assert_eq!(saved, before, "every file is backed up as it was");

    // Subsequent diagnosis should have zero cache alignment issues
    let clean_report = diagnose(&paths, &adapters, &shell).unwrap();
    let remaining_cache_issues: Vec<_> = clean_report
        .issues
        .iter()
        .filter(|i| i.component == "cache_alignment")
        .collect();
    assert!(
        remaining_cache_issues.is_empty(),
        "All cache alignment issues must be resolved after repair: {:?}",
        remaining_cache_issues
    );
}

#[test]
fn old_plugin_receipt_does_not_establish_qualified_source_provenance() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "ponytail".into(),
        version: "1.0.0".into(),
        checksum: "marketplace:ponytail@ponytail".into(),
        installed_at: "2026-11-12T00:00:00Z".into(),
        paths: vec![],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();
    let report = diagnose(&paths, &[], &shell).unwrap();
    assert!(
        !report
            .tools
            .iter()
            .find(|tool| tool.id == "ponytail")
            .unwrap()
            .healthy
    );
    let issue = report
        .issues
        .iter()
        .find(|issue| issue.tool_id == "ponytail" && issue.component == "source_pin")
        .unwrap();
    assert!(!issue.repairable);
    let plan =
        kedvio::commands::plan::build_plan_for_tools(&paths, Some(&[]), None, &["ponytail".into()])
            .unwrap();
    assert_eq!(plan.tool_steps.len(), 1);
}

/// Installs an RTK receipt whose hook script was written by an older Kedvio, plus a
/// codebase-memory install whose Claude MCP entry the user removed.
fn mock_stale_rtk_hook_and_removed_mcp(
    paths: &KedvioPaths,
    shell: &ShellManager,
    claude: &ClaudeCodeAdapter,
) -> std::path::PathBuf {
    let rtk_version = kedvio::catalog::load_catalog()
        .unwrap()
        .tools
        .get("rtk")
        .unwrap()
        .version
        .clone();
    mock_installed_mcp_tool(paths, "rtk", &rtk_version, claude);

    let rtk = kedvio::integrations::RtkIntegration::new(paths.clone(), shell.clone());
    let hook_path = rtk.hook_script_path();
    fs::create_dir_all(hook_path.parent().unwrap()).unwrap();
    fs::write(
        &hook_path,
        "#!/bin/bash\n# BEGIN KEDVIO MANAGED: rtk\n# older categorisation\n",
    )
    .unwrap();

    mock_installed_mcp_tool(paths, "codebase-memory", "0.10.8", claude);
    claude.remove_mcp_entry("codebase-memory").unwrap();

    hook_path
}

#[test]
fn stale_hook_script_is_reported_as_drift() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    mock_stale_rtk_hook_and_removed_mcp(&paths, &shell, &claude);

    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let issue = report
        .issues
        .iter()
        .find(|i| i.tool_id == "rtk" && i.component == "hook_script")
        .expect("stale RTK hook script must be reported");
    assert_eq!(issue.kind, DriftKind::ConfigDrift);
    assert!(issue.repairable);
    assert!(issue.description.contains("older Kedvio"));
}

#[test]
fn current_hook_script_is_not_reported() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    let hook_path = mock_stale_rtk_hook_and_removed_mcp(&paths, &shell, &claude);
    let rtk = kedvio::integrations::RtkIntegration::new(paths.clone(), shell.clone());
    fs::write(&hook_path, rtk.generate_hook_script()).unwrap();

    let report = diagnose(&paths, &adapters, &shell).unwrap();
    assert!(
        !report
            .issues
            .iter()
            .any(|i| i.tool_id == "rtk" && i.component == "hook_script"),
        "a hook script matching the generated one is healthy"
    );
}

#[test]
fn scoped_repair_rewrites_stale_hook_and_leaves_other_tools_alone() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    let hook_path = mock_stale_rtk_hook_and_removed_mcp(&paths, &shell, &claude);

    // Unscoped, repair would restore the MCP entry the user removed.
    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let all = plan_repairs(&report);
    assert!(
        all.iter()
            .any(|a| a.tool_id == "codebase-memory" && a.component == "claude_mcp")
    );

    let scoped = scope_repairs(all, Some("rtk"));
    assert!(!scoped.is_empty());
    assert!(scoped.iter().all(|a| a.tool_id == "rtk"));

    repair::run_scoped(&paths, &adapters, &shell, true, false, Some("rtk")).unwrap();

    let rtk = kedvio::integrations::RtkIntegration::new(paths.clone(), shell.clone());
    assert_eq!(
        fs::read_to_string(&hook_path).unwrap(),
        rtk.generate_hook_script()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&hook_path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    assert!(
        claude.read_mcp_entry("codebase-memory").unwrap().is_none(),
        "repair --tool rtk must not restore other tools' removed MCP entries"
    );

    let after = diagnose(&paths, &adapters, &shell).unwrap();
    assert!(
        !after
            .issues
            .iter()
            .any(|i| i.tool_id == "rtk" && i.component == "hook_script")
    );
}

#[test]
fn disabled_mcp_entries_are_not_repaired_but_deleted_entries_are() {
    use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
    for client in ["claude", "codex"] {
        for (tool, version) in [("context7", "4.9.15"), ("serena", "1.7.0")] {
            let temp = TempDir::new().unwrap();
            let (paths, shell) = setup_env(&temp);
            let home = temp.path().join("home");
            fs::create_dir_all(&home).unwrap();
            let clients = McpClientAdapters::with_home(home, &paths);
            let adapter: &dyn ClientAdapter = if client == "claude" {
                &clients.claude
            } else {
                &clients.codex
            };
            mock_installed_mcp_tool(&paths, tool, version, adapter);
            // An unrecorded deletion must remain repairable.
            adapter.remove_mcp_entry(tool).unwrap();
            let report = diagnose(&paths, &[adapter], &shell).unwrap();
            let stale_repairs = plan_repairs(&report);
            assert!(
                stale_repairs
                    .iter()
                    .any(|a| a.component == format!("{client}_mcp"))
            );
            run_with_adapters(
                &paths,
                McpAction::Disable {
                    tool: tool.into(),
                    client: Some(client.into()),
                },
                &clients,
            )
            .unwrap();
            let report = diagnose(&paths, &[adapter], &shell).unwrap();
            assert!(
                !report.issues.iter().any(|i| i.tool_id == tool
                    && (i.component.ends_with("_mcp") || i.component.ends_with("_guidance"))),
                "{client}/{tool}: {:?}",
                report.issues
            );
            let health = report.tools.iter().find(|t| t.id == tool).unwrap();
            assert_eq!(health.disabled_clients, vec![client.to_string()]);
            apply_repairs(&paths, &stale_repairs, &[adapter], &shell).unwrap();
            assert!(adapter.read_mcp_entry(tool).unwrap().is_none());
            run_with_adapters(
                &paths,
                McpAction::Enable {
                    tool: tool.into(),
                    client: Some(client.into()),
                },
                &clients,
            )
            .unwrap();
            assert!(adapter.read_mcp_entry(tool).unwrap().is_some());
            adapter.remove_mcp_entry(tool).unwrap();
            let report = diagnose(&paths, &[adapter], &shell).unwrap();
            assert!(
                report
                    .issues
                    .iter()
                    .any(|i| i.component == format!("{client}_mcp"))
            );
        }
    }
}

#[test]
fn unreadable_mcp_state_is_reported_without_automatic_repair() {
    for malformed_config in [false, true] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let (claude, _, codex, _) = setup_client_adapters(&temp, &paths);
        for adapter in [&claude as &dyn ClientAdapter, &codex] {
            // A separate tool receipt avoids replacing the other client's fixture.
            let (tool, version) = if adapter.id() == "claude" {
                ("context7", "4.9.15")
            } else {
                ("serena", "1.7.0")
            };
            mock_installed_mcp_tool(&paths, tool, version, adapter);
            if malformed_config {
                fs::write(adapter.managed_files().remove(0), "not valid config {").unwrap();
            } else {
                adapter.remove_mcp_entry(tool).unwrap();
                fs::write(
                    paths
                        .receipts
                        .join(format!("{}_{tool}.disabled", adapter.id())),
                    "bad record",
                )
                .unwrap();
            }
            let report = diagnose(&paths, &[adapter], &shell).unwrap();
            assert!(
                report
                    .issues
                    .iter()
                    .any(|i| i.component == format!("{}_mcp", adapter.id()) && !i.repairable)
            );
            assert!(
                !plan_repairs(&report)
                    .iter()
                    .any(|a| a.component == format!("{}_mcp", adapter.id()))
            );
        }
    }
}

#[test]
fn enabling_an_externally_restored_registration_clears_disablement() {
    use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
    for client in ["claude", "codex"] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let clients = McpClientAdapters::with_home(temp.path().join("home"), &paths);
        let adapter: &dyn ClientAdapter = if client == "claude" {
            &clients.claude
        } else {
            &clients.codex
        };
        mock_installed_mcp_tool(&paths, "serena", "1.7.0", adapter);
        let config = adapter.managed_files().remove(0);
        let original = fs::read(&config).unwrap();
        adapter.disable_mcp_entry("serena").unwrap();
        fs::write(&config, original).unwrap();
        run_with_adapters(
            &paths,
            McpAction::Enable {
                tool: "serena".into(),
                client: Some(client.into()),
            },
            &clients,
        )
        .unwrap();
        fs::remove_file(config).unwrap();
        let report = diagnose(&paths, &[adapter], &shell).unwrap();
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.component == format!("{client}_mcp"))
        );
    }
}

#[test]
fn opencode_servers_turned_off_in_its_config_are_disabled_not_drift() {
    use kedvio::commands::mcp::{McpAction, McpClientAdapters, run_with_adapters};
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let home = temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let clients = McpClientAdapters::with_home(home, &paths);
    mock_installed_mcp_tool(&paths, "serena", "1.7.0", &clients.opencode);
    let report = diagnose(&paths, &[&clients.opencode], &shell).unwrap();
    let health = report.tools.iter().find(|t| t.id == "serena").unwrap();
    assert!(health.disabled_clients.is_empty());

    run_with_adapters(
        &paths,
        McpAction::Disable {
            tool: "serena".into(),
            client: Some("opencode".into()),
        },
        &clients,
    )
    .unwrap();
    assert_eq!(
        clients.opencode.is_mcp_enabled("serena").unwrap(),
        Some(false)
    );
    let report = diagnose(&paths, &[&clients.opencode], &shell).unwrap();
    let health = report.tools.iter().find(|t| t.id == "serena").unwrap();
    assert_eq!(health.disabled_clients, vec!["opencode".to_string()]);
    assert!(health.healthy);
    assert!(
        !plan_repairs(&report)
            .iter()
            .any(|a| a.component == "opencode_mcp"),
        "{:?}",
        report.issues
    );
    // Switched off is not exempt from checks: a changed entry is still reported.
    let config = temp.path().join("home/.config/opencode/opencode.json");
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
    value["mcp"]["serena"]["command"][0] = serde_json::json!("/elsewhere/serena");
    fs::write(&config, serde_json::to_string(&value).unwrap()).unwrap();
    let report = diagnose(&paths, &[&clients.opencode], &shell).unwrap();
    assert!(
        report.issues.iter().any(|i| i.component == "opencode_mcp"),
        "{:?}",
        report.issues
    );
}

#[test]
fn doctor_json_lists_disabled_clients_only_when_present() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, _, _, _) = setup_client_adapters(&temp, &paths);
    mock_installed_mcp_tool(&paths, "serena", "1.7.0", &claude);
    let report = diagnose(&paths, &[&claude], &shell).unwrap();
    let json = serde_json::to_value(&report).unwrap();
    let serena = json["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "serena")
        .unwrap();
    assert!(serena.get("disabled_clients").is_none());
}

#[test]
fn a_tool_older_than_its_pin_is_reported_as_installed() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    mock_installed_mcp_tool(&paths, "codebase-memory", "0.9.0", &claude);

    let check = || {
        let report = diagnose(&paths, &adapters, &shell).unwrap();
        let tool = report
            .tools
            .iter()
            .find(|tool| tool.id == "codebase-memory")
            .unwrap()
            .clone();
        assert!(tool.installed);
        assert_eq!(tool.version.as_deref(), Some("0.9.0"));
        let advice = report
            .issues
            .iter()
            .find(|issue| issue.component == "version")
            .unwrap();
        assert_eq!(advice.kind, DriftKind::Unverified);
        assert!(advice.description.contains("v0.9.0 is installed"));
        assert!(advice.description.contains("kedvio update codebase-memory"));
        (tool.healthy, plan_repairs(&report))
    };
    let (healthy, planned) = check();
    assert!(healthy);
    assert!(planned.is_empty());

    // Drift on the older version is still found and repaired from its own receipt.
    claude.remove_mcp_entry("codebase-memory").unwrap();
    fs::remove_file(paths.tools.join("codebase-memory/current")).unwrap();
    let (healthy, planned) = check();
    assert!(!healthy);
    assert_eq!(planned.len(), 2);
    assert_eq!(
        apply_repairs(&paths, &planned, &adapters, &shell).unwrap(),
        2
    );
    assert!(check().0);
    assert!(claude.read_mcp_entry("codebase-memory").unwrap().is_some());
}

#[test]
fn doctor_reports_the_active_version_after_a_rollback() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    mock_installed_mcp_tool(&paths, "codebase-memory", "0.10.8", &claude);
    fs::create_dir_all(paths.tools.join("codebase-memory/versions/0.9.0")).unwrap();
    kedvio::commands::rollback::rollback_tool(&paths, "codebase-memory").unwrap();

    let report = diagnose(&paths, &adapters, &shell).unwrap();
    let tool = report
        .tools
        .iter()
        .find(|tool| tool.id == "codebase-memory")
        .unwrap();
    assert_eq!(tool.version.as_deref(), Some("0.9.0"));
}

#[test]
fn rtk_wrapper_repair_targets_the_installed_older_version() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    mock_installed_mcp_tool(&paths, "rtk", "0.49.0", &claude);
    let wrapper = paths.tools.join("rtk/versions/0.49.0/rtk");
    fs::write(&wrapper, "#!/bin/sh\n# older wrapper\n").unwrap();

    let planned: Vec<_> = plan_repairs(&diagnose(&paths, &adapters, &shell).unwrap())
        .into_iter()
        .filter(|action| action.component == "wrapper")
        .collect();
    assert_eq!(planned.len(), 1);
    assert_eq!(
        apply_repairs(&paths, &planned, &adapters, &shell).unwrap(),
        1
    );
    assert!(
        fs::read_to_string(wrapper)
            .unwrap()
            .contains("kedvio|node|sed|cat")
    );
}

#[test]
fn status_and_mcp_state_recognise_an_older_installed_version() {
    let temp = TempDir::new().unwrap();
    let (paths, _) = setup_env(&temp);
    let home = temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    mock_installed_mcp_tool(&paths, "codebase-memory", "0.9.0", &claude);
    let adapters = kedvio::commands::mcp::McpClientAdapters::with_home(home, &paths);
    let report = kedvio::commands::status::report(&paths, &adapters).unwrap();
    let tool = report
        .tools
        .iter()
        .find(|tool| tool.id == "codebase-memory")
        .unwrap();
    assert_eq!(tool.status, "ok");
    assert_eq!(tool.installed_version.as_deref(), Some("0.9.0"));
    assert_eq!(tool.expected_version, "0.10.8");
}

#[cfg(unix)]
#[test]
fn a_context7_folder_without_its_program_is_reported_and_reinstalled() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, ..) = setup_client_adapters(&temp, &paths);
    mock_installed_mcp_tool(&paths, "context7", "4.9.15", &claude);
    let state = || {
        let report = diagnose(&paths, &[&claude], &shell).unwrap();
        let reported = report
            .issues
            .iter()
            .any(|i| i.component == "program" && i.description.contains("kedvio update context7"));
        let plan = kedvio::commands::plan::build_plan_for_tools(
            &paths,
            None,
            Some("claude"),
            &["context7".to_string()],
        )
        .unwrap();
        (reported, plan.tool_steps.len())
    };
    assert_eq!(state(), (true, 1));

    let program = paths
        .tools
        .join("context7/current")
        .join(kedvio::integrations::context7::CONTEXT7_ENTRYPOINT_REL);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(program, "").unwrap();
    assert_eq!(state(), (false, 0));
}

/// Records RTK and MarkItDown as installed with their Claude Code hooks, and returns the settings.
fn mock_hook_tools(
    paths: &KedvioPaths,
    shell: &ShellManager,
    claude: &ClaudeCodeAdapter,
) -> std::path::PathBuf {
    let rtk = kedvio::integrations::RtkIntegration::new(paths.clone(), shell.clone());
    let markitdown = kedvio::integrations::MarkItDownIntegration::new(
        paths.clone(),
        kedvio::runtime::PythonRuntime::new(paths.clone()),
        shell.clone(),
    );
    for hook in [rtk.hook_spec(), markitdown.hook_spec()] {
        claude.install_hook(&hook).unwrap();
        Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: hook.id.clone(),
            version: hook.version.clone(),
            checksum: "sha256:dummy".into(),
            installed_at: "2026-09-22T00:00:00Z".into(),
            paths: vec![],
            clients: BTreeMap::from([(
                "claude".to_string(),
                ClientChange {
                    entry_type: "hook".into(),
                    entry_name: hook.id.clone(),
                    entry_content: serde_json::to_value(&hook).unwrap(),
                },
            )]),
            extra: BTreeMap::new(),
        }
        .save(&paths.receipts)
        .unwrap();
    }
    claude
        .managed_files()
        .into_iter()
        .find(|path| path.ends_with("settings.json"))
        .unwrap()
}

#[test]
fn removed_tool_hooks_are_reported_and_restored() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, ..) = setup_client_adapters(&temp, &paths);
    let settings = mock_hook_tools(&paths, &shell, &claude);
    let hooks = || {
        let mut issues = diagnose(&paths, &[&claude], &shell).unwrap().issues;
        issues.retain(|issue| issue.component == "claude_hook");
        issues
    };
    assert!(hooks().is_empty());

    // The user's own Bash hook is not RTK's.
    let own = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"mine"}]}]}}"#;
    fs::write(&settings, own).unwrap();
    let missing = hooks();
    assert_eq!(missing.len(), 2);
    assert!(
        missing
            .iter()
            .all(|issue| issue.repairable && issue.kind == DriftKind::Missing)
    );

    let report = diagnose(&paths, &[&claude], &shell).unwrap();
    let mut planned = plan_repairs(&report);
    planned.retain(|action| action.component == "claude_hook");
    assert_eq!(
        apply_repairs(&paths, &planned, &[&claude], &shell).unwrap(),
        2
    );
    assert!(hooks().is_empty());
    assert!(fs::read_to_string(&settings).unwrap().contains("\"mine\""));
}

#[test]
fn edited_or_switched_off_tool_hooks_are_not_broken() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, ..) = setup_client_adapters(&temp, &paths);
    let settings = mock_hook_tools(&paths, &shell, &claude);

    let edited = fs::read_to_string(&settings)
        .unwrap()
        .replace("\"Bash\"", "\"Bash|Task\"");
    fs::write(&settings, edited).unwrap();
    // Removing a tool from one client takes that client out of the tool's receipt.
    let mut receipt = Receipt::load(&paths.receipts, "markitdown", "0.1.10").unwrap();
    let change = receipt.clients.remove("claude").unwrap();
    receipt.save(&paths.receipts).unwrap();
    claude
        .remove_hook(&serde_json::from_value(change.entry_content).unwrap())
        .unwrap();

    let report = diagnose(&paths, &[&claude], &shell).unwrap();
    let hooks: Vec<_> = report
        .issues
        .iter()
        .filter(|issue| issue.component == "claude_hook")
        .collect();
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0].tool_id, "rtk");
    assert_eq!(hooks[0].kind, DriftKind::UserModified);
    assert!(!hooks[0].repairable);
}

#[tokio::test]
async fn setup_restores_a_removed_hook_without_reinstalling() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, ..) = setup_client_adapters(&temp, &paths);
    let settings = mock_hook_tools(&paths, &shell, &claude);
    fs::write(&settings, "{}").unwrap();
    let setup = async |dry_run| {
        kedvio::commands::setup::run_with_adapters(
            &paths,
            &[&claude],
            shell.clone(),
            None,
            &["rtk".to_string()],
            dry_run,
            true,
            false,
            false,
        )
        .await
        .unwrap();
        fs::read_to_string(&settings).unwrap()
    };
    assert_eq!(setup(true).await, "{}");
    let restored = setup(false).await;
    assert!(restored.contains("rtk-bash-filter.sh"), "{restored}");
    assert!(!restored.contains("markitdown"), "only the selected tool");
    assert!(!paths.tools.join("rtk/versions").exists(), "no download");
}

#[test]
fn doctor_says_when_hooks_cannot_run_without_jq() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let home = temp.path().join("home");
    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    mock_hook_tools(&paths, &shell, &claude);
    let bin = temp.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let hooks = || {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(["doctor", "--json"])
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &paths.root)
            .env("PATH", &bin)
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut issues = report["issues"].as_array().unwrap().clone();
        issues.retain(|issue| issue["component"] == "claude_hook");
        issues
    };
    let without = hooks();
    assert_eq!(without.len(), 2);
    for issue in without {
        let text = issue["description"].as_str().unwrap();
        assert!(text.contains("not found on this PATH"), "{text}");
        // The agent may run hooks with another PATH, so this is not proof of a fault.
        assert_eq!(issue["kind"], "Unverified");
        assert_eq!(issue["repairable"], false);
    }
    fs::write(bin.join("jq"), "").unwrap();
    assert!(hooks().is_empty());
}

#[test]
fn json_setup_lists_the_hooks_it_restores() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let home = temp.path().join("home");
    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let settings = mock_hook_tools(&paths, &shell, &claude);
    fs::write(&settings, "{}").unwrap();
    let setup = |flag: &str| -> serde_json::Value {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(["setup", "--tools", "rtk", "--json", flag])
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &paths.root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let preview = setup("--dry-run");
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{}");
    let done = setup("--yes");
    for steps in [&preview["hook_steps"], &done["plan"]["hook_steps"]] {
        assert_eq!(steps.as_array().map(Vec::len), Some(1), "{steps}");
        assert_eq!(steps[0]["name"], "rtk hook");
    }
    assert!(setup("--dry-run").get("hook_steps").is_none());
}

#[cfg(unix)]
#[test]
fn doctor_and_setup_say_when_an_agent_reads_another_settings_folder() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();
    let run = |args: &[&str], claude: &std::path::Path| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("KEDVIO_ROOT", temp.path().join("state"))
            .env("CLAUDE_CONFIG_DIR", claude)
            .env_remove("CODEX_HOME")
            .args(args)
            .output()
            .unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    };
    let elsewhere = temp.path().join("work-claude");
    let setup = ["setup", "--tools", "rtk", "--client", "claude", "--dry-run"];
    for args in [&["doctor"][..], &setup] {
        let text = run(args, &elsewhere);
        assert!(text.contains("CLAUDE_CONFIG_DIR"), "{args:?}: {text}");
        let text = run(args, &home.join(".claude"));
        assert!(!text.contains("CLAUDE_CONFIG_DIR"), "{args:?}: {text}");
    }
    let ponytail = [
        "setup",
        "--tools",
        "ponytail",
        "--client",
        "claude",
        "--dry-run",
    ];
    let text = run(&ponytail, &elsewhere);
    assert!(!text.contains("CLAUDE_CONFIG_DIR"), "{text}");
}
