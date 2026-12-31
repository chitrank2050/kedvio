//! Tests for clean, safe, and idempotent uninstall orchestration.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::clients::editors::{EditorAdapter, EditorKind};
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, HookSpec, OpenCodeAdapter};
use kedvio::commands::uninstall;
use kedvio::core::paths::KedvioPaths;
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

#[test]
fn test_uninstall_dry_run_leaves_files_untouched() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Create mock tool, runtime, and receipt
    let tool_dir = paths.tools.join("context7/versions/4.9.15");
    fs::create_dir_all(&tool_dir).unwrap();
    fs::write(tool_dir.join("marker"), "v4.9.15").unwrap();

    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "context7".to_string(),
        version: "4.9.15".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![paths.tools.join("context7")],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    let receipt_path = receipt.save(&paths.receipts).unwrap();

    uninstall::run_with_adapters(
        &paths, &adapters, &shell, false, // keep_cache
        true,  // dry_run
        true,  // yes
        false, // purge
    )
    .expect("dry run uninstall should succeed");

    assert!(tool_dir.exists());
    assert!(receipt_path.exists());
}

#[test]
fn test_uninstall_cleans_up_tools_and_runtimes_and_shell() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Create mock tool and runtime
    let tool_dir = paths.tools.join("rtk/versions/0.2.2");
    fs::create_dir_all(&tool_dir).unwrap();
    let runtime_dir = paths.runtimes.join("python");
    fs::create_dir_all(&runtime_dir).unwrap();

    // Add shell block
    shell.ensure_path_block(&paths.root.join("bin")).unwrap();

    // Add mock receipt
    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "rtk".to_string(),
        version: "0.2.2".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![paths.tools.join("rtk")],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();

    uninstall::run_with_adapters(
        &paths, &adapters, &shell, false, // keep_cache
        false, // dry_run
        true,  // yes
        false, // purge
    )
    .expect("uninstall should succeed");

    // All should be removed
    assert!(!tool_dir.exists());
    assert!(!runtime_dir.exists());
    assert!(!paths.receipts.exists());
}

#[test]
fn test_uninstall_removes_optimizer_hook_and_preserves_unrelated_user_hook() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    let settings_path = claude
        .managed_files()
        .into_iter()
        .find(|path| path.ends_with("settings.json"))
        .unwrap();
    fs::create_dir_all(settings_path.parent().unwrap()).unwrap();
    fs::write(
        &settings_path,
        serde_json::to_vec(&serde_json::json!({
            "hooks": {
                "PreToolUse": [{"matcher":"Bash", "hooks":[{"type":"command", "command":"user-hook"}]}]
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let optimizer_hook = HookSpec {
        id: "kedvio-output-optimizer".into(),
        name: "Kedvio optimizer".into(),
        version: "0.1.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PostToolUse".into(),
        command: "kedvio optimize-hook".into(),
        timeout: Some(2),
    };
    claude.install_hook(&optimizer_hook).unwrap();
    fs::write(&paths.optimizer_enabled, b"enabled\n").unwrap();

    uninstall::run_with_adapters(&paths, &adapters, &shell, false, false, true, false).unwrap();

    assert!(!paths.optimizer_enabled.exists());
    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(settings_path).unwrap()).unwrap();
    assert!(settings["hooks"].get("PostToolUse").is_none());
    assert_eq!(
        settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "user-hook"
    );
}

#[test]
fn test_optimizer_cleanup_failure_disables_it_and_retains_its_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    let hook = HookSpec {
        id: "kedvio-output-optimizer".into(),
        name: "Kedvio optimizer".into(),
        version: "0.1.0".into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PostToolUse".into(),
        command: "kedvio optimize-hook".into(),
        timeout: Some(2),
    };
    claude.install_hook(&hook).unwrap();
    fs::write(&paths.optimizer_enabled, b"enabled\n").unwrap();
    let settings_path = claude
        .managed_files()
        .into_iter()
        .find(|path| path.ends_with("settings.json"))
        .unwrap();
    fs::write(&settings_path, "invalid settings").unwrap();
    let receipt = paths
        .receipts
        .join("claude_code_hook_kedvio-output-optimizer.json");

    let result = uninstall::run_with_adapters(&paths, &adapters, &shell, false, false, true, false);

    assert!(result.is_err());
    assert!(!paths.optimizer_enabled.exists());
    assert!(
        receipt.exists(),
        "failed hook cleanup must retain its receipt"
    );
}

#[test]
fn test_uninstall_preserves_cache_when_requested() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Create persistent cache data
    let cbm_cache = paths.cache.join("codebase-memory");
    fs::create_dir_all(&cbm_cache).unwrap();
    let db_file = cbm_cache.join("graph.db");
    fs::write(&db_file, "persisted graph data").unwrap();

    uninstall::run_with_adapters(
        &paths, &adapters, &shell, true,  // keep_cache
        false, // dry_run
        true,  // yes
        false, // purge
    )
    .expect("uninstall with keep_cache should succeed");

    assert!(db_file.exists());
    assert_eq!(
        fs::read_to_string(&db_file).unwrap(),
        "persisted graph data"
    );
}

/// Context7 installed in Codex, where Kedvio last wrote `args` and the user
/// then made `edit`. Returns the arguments uninstall left.
fn uninstall_context7_from_codex(args: &str, edit: impl Fn(&str) -> String) -> Option<Vec<String>> {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Write a recorded receipt
    let mut clients = BTreeMap::new();
    clients.insert(
        "codex".to_string(),
        ClientChange {
            entry_type: "mcp".to_string(),
            entry_name: "context7".to_string(),
            entry_content: serde_json::json!({
                "command": "node",
                "args": ["original"]
            }),
        },
    );

    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "context7".to_string(),
        version: "4.9.15".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![paths.tools.join("context7")],
        clients,
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();

    let entry = kedvio::catalog::schema::McpEntry {
        command: "node".to_string(),
        args: vec![args.to_string()],
        base_args: Vec::new(),
        env: BTreeMap::new(),
        env_var: None,
    };
    codex.write_mcp_entry("context7", &entry).unwrap();
    let config = temp.path().join("codex_home/.codex/config.toml");
    fs::write(&config, edit(&fs::read_to_string(&config).unwrap())).unwrap();

    // Run uninstall
    uninstall::run_with_adapters(&paths, &adapters, &shell, false, false, true, false).unwrap();

    let remaining = codex.read_mcp_entry("context7").unwrap();
    remaining.map(|entry| entry.args)
}

#[test]
fn test_uninstall_preserves_user_customized_config() {
    let left = uninstall_context7_from_codex("original", |config| {
        config.replace("original", "customized_by_user")
    });
    assert_eq!(left, Some(vec!["customized_by_user".to_string()]));
}

#[test]
fn an_entry_kedvio_rewrote_after_installing_is_removed() {
    // Signing in to Context7 writes a new entry without a new tool receipt.
    let left = uninstall_context7_from_codex("rewritten_by_kedvio", str::to_string);
    assert_eq!(left, None);
}

#[test]
fn test_uninstall_is_idempotent() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    // Running on fresh environment should succeed
    uninstall::run_with_adapters(&paths, &adapters, &shell, false, false, true, false).unwrap();

    // Running a second time should also succeed
    uninstall::run_with_adapters(&paths, &adapters, &shell, false, false, true, false).unwrap();
}

#[test]
fn test_uninstall_partial_failure_retains_receipt_and_reports_error() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    fs::create_dir_all(paths.runtimes.join("node/bin")).unwrap();
    fs::write(paths.runtimes.join("node/bin/node"), "retained runtime").unwrap();
    fs::write(paths.cache.join("retained-cache"), "retained data").unwrap();

    // Seed a tool installation and receipt
    let tool_dir = paths.tools.join("context7/versions/4.9.15");
    fs::create_dir_all(&tool_dir).unwrap();
    let mut clients = BTreeMap::new();
    clients.insert(
        "claude".to_string(),
        ClientChange {
            entry_type: "mcp".to_string(),
            entry_name: "context7".to_string(),
            entry_content: serde_json::json!({ "command": "node", "args": [] }),
        },
    );
    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "context7".to_string(),
        version: "4.9.15".to_string(),
        checksum: "sha256:dummy".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: vec![paths.tools.join("context7")],
        clients,
        extra: BTreeMap::new(),
    };
    receipt.save(&paths.receipts).unwrap();

    // Corrupt Claude Code config with non-JSON syntax so read_mcp_entry/remove_mcp_entry fails
    let claude_config = temp.path().join("claude_home/.claude.json");
    fs::create_dir_all(claude_config.parent().unwrap()).unwrap();
    fs::write(&claude_config, "corrupted {{{{ not json").unwrap();

    // Run uninstall - must return Err reporting the failure
    let result = uninstall::run_with_adapters(&paths, &adapters, &shell, false, false, true, false);
    assert!(
        result.is_err(),
        "Uninstall must report error on integration cleanup failure"
    );

    // The receipt for context7 MUST be retained on disk for safe later cleanup/recovery
    let loaded = Receipt::load(&paths.receipts, "context7", "4.9.15");
    assert!(
        loaded.is_ok(),
        "Receipt must be retained when cleanup fails"
    );
    assert!(paths.runtimes.join("node/bin/node").exists());
    assert!(paths.cache.join("retained-cache").exists());
}

#[test]
fn mcp_cleanup_errors_preserve_serena_and_codebase_memory_receipts_and_files() {
    use kedvio::integrations::codebase_memory::{
        CodebaseMemoryIntegration, DEFAULT_CODEBASE_MEMORY_VERSION,
    };
    use kedvio::integrations::serena::{DEFAULT_SERENA_VERSION, SerenaIntegration};
    use kedvio::runtime::PythonRuntime;

    for (tool, version) in [
        ("serena", DEFAULT_SERENA_VERSION),
        ("codebase-memory", DEFAULT_CODEBASE_MEMORY_VERSION),
    ] {
        let temp = TempDir::new().unwrap();
        let (paths, _) = setup_env(&temp);
        let (claude, _, _, _) = setup_client_adapters(&temp, &paths);
        let directory = paths.tools.join(tool).join("versions").join(version);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("marker"), "keep executable").unwrap();
        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: tool.into(),
            version: version.into(),
            checksum: "sha256:fixture".into(),
            installed_at: "2026-10-19T00:00:00Z".into(),
            paths: vec![directory.clone()],
            clients: BTreeMap::from([(
                "claude".into(),
                ClientChange {
                    entry_type: "mcp".into(),
                    entry_name: tool.into(),
                    entry_content: serde_json::json!({"command":"fixture"}),
                },
            )]),
            extra: BTreeMap::new(),
        };
        receipt.save(&paths.receipts).unwrap();
        fs::write(
            temp.path().join("claude_home/.claude.json"),
            "invalid {{{ json",
        )
        .unwrap();
        let adapters: Vec<&dyn ClientAdapter> = vec![&claude];
        let result = if tool == "serena" {
            SerenaIntegration::new(paths.clone(), PythonRuntime::new(paths.clone()))
                .uninstall(&adapters)
        } else {
            CodebaseMemoryIntegration::new(paths.clone()).uninstall(&adapters)
        };
        assert!(result.is_err(), "{tool} must report failed config cleanup");
        assert!(Receipt::load(&paths.receipts, tool, version).is_ok());
        assert!(directory.join("marker").exists());
    }
}

#[test]
fn test_uninstall_purge_removes_executable() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    let fake_bin = temp.path().join("fake_bin/kedvio");
    fs::create_dir_all(fake_bin.parent().unwrap()).unwrap();
    fs::write(&fake_bin, b"binary contents").unwrap();
    assert!(fake_bin.exists());

    uninstall::run_with_adapters_and_target(
        &paths,
        &adapters,
        &shell,
        false, // keep_cache
        false, // dry_run
        true,  // yes
        true,  // purge
        Some(&fake_bin),
    )
    .expect("uninstall with purge should succeed");

    assert!(!fake_bin.exists(), "purge must remove target binary");
}

#[cfg(unix)]
#[test]
fn uninstall_fails_when_the_program_cannot_be_deleted() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let folder = temp.path().join("locked");
    let program = folder.join("kedvio");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&program, b"program").unwrap();
    let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    let result = uninstall::run_with_adapters_and_target(
        &paths,
        &[],
        &shell,
        false,
        false,
        true,
        true,
        Some(&program),
    );
    mode(0o700);
    let error = result.unwrap_err().to_string();
    assert!(error.contains(program.to_str().unwrap()), "{error}");
    assert!(program.exists());
}

/// Runs `kedvio uninstall` with stand-in clients and returns the plugin commands they received.
#[cfg(unix)]
fn plugin_commands_during_uninstall(recorded: &[&str]) -> Vec<String> {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let (paths, _) = setup_env(&temp);
    let bin = temp.path().join("bin");
    let log = temp.path().join("calls");
    fs::create_dir_all(&bin).unwrap();
    fs::write(&log, "").unwrap();
    for client in ["claude", "codex"] {
        let script = bin.join(client);
        let body = format!("#!/bin/sh\necho \"{client} $*\" >> '{}'\n", log.display());
        fs::write(&script, body).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    if !recorded.is_empty() {
        let change = ClientChange {
            entry_type: "plugin".into(),
            entry_name: "ponytail".into(),
            entry_content: serde_json::json!({}),
        };
        Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: "ponytail".into(),
            version: "1.0.0".into(),
            checksum: "source-git:test".into(),
            installed_at: "2026-12-01T00:00:00Z".into(),
            paths: vec![],
            clients: recorded
                .iter()
                .map(|client| ((*client).to_string(), change.clone()))
                .collect(),
            extra: BTreeMap::new(),
        }
        .save(&paths.receipts)
        .unwrap();
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["uninstall", "--yes"])
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", &paths.root)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    fs::read_to_string(&log)
        .unwrap()
        .lines()
        .filter(|call| call.contains(" plugin "))
        .map(str::to_string)
        .collect()
}

#[cfg(unix)]
#[test]
fn uninstall_leaves_a_plugin_kedvio_did_not_install() {
    assert_eq!(
        plugin_commands_during_uninstall(&[]),
        Vec::<String>::new(),
        "no receipt"
    );
    let calls = plugin_commands_during_uninstall(&["codex"]);
    assert_eq!(
        calls,
        [
            "codex plugin remove ponytail@ponytail",
            "codex plugin marketplace remove ponytail"
        ]
    );
}

/// Runs `kedvio uninstall --yes` in `folder` with `KEDVIO_ROOT` set to `root`.
#[cfg(unix)]
fn uninstall_with_root(home: &TempDir, folder: &std::path::Path, root: &str) -> (bool, String) {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["uninstall", "--yes"])
        .current_dir(folder)
        .env("HOME", home.path())
        .env("KEDVIO_ROOT", root)
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&text).into(),
    )
}

#[cfg(unix)]
#[test]
fn uninstall_keeps_files_kedvio_did_not_create() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("shared");
    let paths = KedvioPaths::from_root(root.clone());
    paths.ensure_dirs().unwrap();
    let hash = "a".repeat(64);
    let id = "b".repeat(32);
    let time = "1790000000000000000";
    let own = [
        "tools/rtk/current".to_string(),
        "tools/serena/versions/1.7.3/a".into(),
        "runtimes/node/bin".into(),
        "cache/markitdown/a.md".into(),
        "staging/download/x".into(),
        "receipts/rtk-1_4_0.json".into(),
        "staging/node_runtime/x".into(),
        "staging/python_runtime/x".into(),
        "staging/rtk/x".into(),
        "staging/codebase-memory/x".into(),
        "receipts/claude_code_hook_markitdown.json".into(),
        "receipts/claude_code_backups/hook_kedvio-tool-call-failures.json.bak".into(),
        "receipts/opencode_plugin_rtk.json".into(),
        "receipts/vscode_editor_kedvio.json".into(),
        "receipts/vscode_editor_kedvio.config.bak".into(),
        "receipts/vscode_editor.lock".into(),
        "receipts/codex_context7.disabled".into(),
        "receipts/claude%5Fdesktop_serena.disabled".into(),
        "receipts/claude_compact_backup.bak".into(),
        "receipts/claude_compact_receipt.json".into(),
        "receipts/.kedvio-write-12-0".into(),
        "receipts/.kedvio-compact-recovery-a1B2c3".into(),
        "receipts/claude_code_backups/hook_rtk.json.bak".into(),
        "receipts/codex_backups/serena.toml.bak".into(),
        "receipts/opencode_backups/context7_agents.md.bak".into(),
        "receipts/opencode_backups/context7_skill.md.bak".into(),
        format!("backups/settings.json.backup.{time}"),
        format!("backups/setup-receipts/rtk-1_4_0.json.backup.{time}"),
        format!("backups/committed-{time}/a"),
        format!("backups/tool-removal-{id}/a"),
        format!("backups/artifacts-{id}/a"),
        format!("artifacts/{hash}.log"),
        format!("artifacts/{hash}.meta.json"),
        "artifacts.pruned".into(),
        format!("artifacts/{hash}.meta.tmp.12"),
        "management/key".into(),
        format!("management/key-{id}"),
        format!("management/release-download-{id}/kedvio"),
        format!("management/plans/{id}.json"),
        format!("management/learning/{id}.json"),
        format!("management/operations/tmp-{id}"),
        format!("management/backups/{id}-12.backup"),
        format!("management/backups/{id}-codex.backup"),
        format!("management/backups/{id}.md"),
        format!("management/backups/engine-{id}"),
        "transcripts/snapshot.json".into(),
        "transcripts/writer.lock".into(),
        format!("transcripts-claude/snapshot-{id}.tmp"),
        "credentials/context7.env".into(),
        "credentials/.tmpa1B2c3".into(),
        format!("bin/engine-{id}"),
        format!("bin/release-engine-{id}"),
        "metrics.jsonl".into(),
        "metrics.enabled".into(),
        "metrics.corrupt.1".into(),
        "state.json".into(),
        "rtk-sandbox-totals.json".into(),
    ];
    let mine = [
        "thesis/chapter.txt",
        "notes.md",
        "metrics.csv",
        "artifacts/.gitkeep",
        "state.txt",
        "tools/hammer.txt",
        "tools/rtk/my-notes/a.txt",
        "metrics.corrupt.personal",
        "artifacts.tmp.notes",
        ".kedvio-write-notes",
        "receipts/.kedvio-write-1-2/a.txt",
        "cache/mine",
        "staging/mine",
        "receipts/hotel.pdf",
        "receipts/hotel.json",
        "receipts/rtk-notes.json",
        "receipts/codex_notes.json",
        "receipts/old.bak",
        "receipts/phone_backups/a.bak",
        "receipts/codex_backups/mine.bak",
        "backups/photos/a.jpg",
        "backups/taxes.backup.2024",
        "backups/committed-relationship.txt",
        "backups/setup-receipts/mine",
        "management/budget.xlsx",
        "management/plans/house.json",
        "transcripts/snapshot-of-interview.txt",
        "credentials/.tmp",
        "credentials/my-context7-notes",
        "logs/diary.txt",
        "artifacts/vase.log",
        "credentials/other",
        "bin/script",
        // Only `--purge` removes the program itself.
        "bin/kedvio",
    ];
    for file in own.iter().map(String::as_str).chain(mine) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        // Hook records are read before they are removed.
        let content = if file.contains("_hook_") { "{}" } else { "x" };
        fs::write(path, content).unwrap();
    }

    // A folder that leads to someone else's files.
    let elsewhere = temp.path().join("elsewhere/hooks/mine.sh");
    fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    fs::write(&elsewhere, "x").unwrap();
    std::os::unix::fs::symlink(temp.path().join("elsewhere"), root.join("tools/context7")).unwrap();

    let (success, text) = uninstall_with_root(&temp, temp.path(), root.to_str().unwrap());

    assert!(elsewhere.exists(), "{text}");
    assert!(success, "{text}");
    assert!(text.contains("were kept in"), "{text}");
    let left: Vec<_> = own.iter().filter(|file| root.join(file).exists()).collect();
    let lost: Vec<_> = mine
        .iter()
        .filter(|file| !root.join(file).exists())
        .collect();
    assert!(
        left.is_empty() && lost.is_empty(),
        "left {left:#?}, lost {lost:#?}"
    );
    for folder in ["runtimes", "transcripts-claude", "management/operations"] {
        assert!(!root.join(folder).exists(), "{folder} was left empty");
    }
}

#[cfg(unix)]
#[test]
fn uninstall_removes_a_folder_that_holds_only_kedvio_files() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("own");
    KedvioPaths::from_root(root.clone()).ensure_dirs().unwrap();
    // Finder adds these to any folder it shows.
    fs::write(root.join(".DS_Store"), "x").unwrap();
    fs::write(root.join("tools/.DS_Store"), "x").unwrap();
    let (success, text) = uninstall_with_root(&temp, temp.path(), root.to_str().unwrap());
    assert!(success, "{text}");
    assert!(!text.contains("were kept in"), "{text}");
    assert!(!root.exists(), "{text}");
}

#[cfg(unix)]
#[test]
fn empty_or_relative_root_never_means_the_current_folder() {
    let temp = TempDir::new().unwrap();
    let project = temp.path().join("project");
    fs::create_dir_all(project.join("tools/rtk")).unwrap();
    fs::write(project.join("tools/rtk/mine"), "x").unwrap();
    for (root, works) in [("", true), (".", false)] {
        let (success, text) = uninstall_with_root(&temp, &project, root);
        assert_eq!(success, works, "{root:?}: {text}");
        assert!(project.join("tools/rtk/mine").exists(), "{root:?}");
        assert_eq!(fs::read_dir(&project).unwrap().count(), 1, "{root:?}");
    }
}

/// RTK and MarkItDown recorded as installed, with their Claude Code hooks and hook scripts.
fn seed_hook_tools(paths: &KedvioPaths, shell: &ShellManager, claude: &ClaudeCodeAdapter) {
    let rtk = kedvio::integrations::RtkIntegration::new(paths.clone(), shell.clone());
    let markitdown = kedvio::integrations::MarkItDownIntegration::new(
        paths.clone(),
        kedvio::runtime::PythonRuntime::new(paths.clone()),
        shell.clone(),
    );
    for (hook, script) in [
        (rtk.hook_spec(), rtk.hook_script_path()),
        (markitdown.hook_spec(), markitdown.hook_script_path()),
    ] {
        fs::create_dir_all(script.parent().unwrap()).unwrap();
        fs::write(script, "").unwrap();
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
}

#[cfg(unix)]
#[test]
fn uninstall_reports_tool_hooks_it_could_not_remove_and_can_retry() {
    use std::os::unix::fs::PermissionsExt;
    for unreadable in [true, false] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let (claude, ..) = setup_client_adapters(&temp, &paths);
        seed_hook_tools(&paths, &shell, &claude);
        let folder = temp.path().join("claude_home/.claude");
        let settings = folder.join("settings.json");
        let installed = fs::read_to_string(&settings).unwrap();
        let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
        if unreadable {
            fs::write(&settings, "{ broken").unwrap();
        } else {
            mode(0o500);
        }
        let uninstall =
            || uninstall::run_with_adapters(&paths, &[&claude], &shell, false, false, true, false);

        let error = uninstall().unwrap_err().to_string();
        mode(0o700);
        for tool in ["rtk", "markitdown"] {
            assert!(error.contains(tool), "{error}");
            assert!(paths.tools.join(tool).join("hooks").exists());
            let receipt = format!("claude_code_hook_{tool}.json");
            assert!(paths.receipts.join(receipt).exists());
        }

        fs::write(&settings, installed).unwrap();
        uninstall().unwrap();
        assert!(!settings.exists(), "it held only Kedvio's hooks");
        assert!(!paths.root.exists());
    }
}

#[test]
fn uninstall_ignores_invalid_settings_that_hold_nothing_of_kedvios() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let (claude, ..) = setup_client_adapters(&temp, &paths);
    let settings = temp.path().join("claude_home/.claude/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, "{ broken").unwrap();
    uninstall::run_with_adapters(&paths, &[&claude], &shell, false, false, true, false).unwrap();
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{ broken");
}

#[test]
fn uninstall_names_edited_hooks_and_the_dry_run_is_honest_about_the_folder() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    seed_hook_tools(&paths, &ShellManager::with_targets(vec![]), &claude);
    let settings = home.join(".claude/settings.json");
    let edited = fs::read_to_string(&settings)
        .unwrap()
        .replace("\"Bash\"", "\"Bash|Task\"");
    fs::write(&settings, edited).unwrap();
    let run = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("uninstall")
            .args(args)
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &paths.root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let folder = "Remove the Kedvio folder";
    assert!(run(&["--dry-run"]).contains(folder));
    assert!(!run(&["--dry-run", "--keep-cache"]).contains(folder));

    let text = run(&["--yes"]);
    assert!(text.contains("RTK") && text.contains("kept"), "{text}");
    assert!(!text.contains("MarkItDown"), "{text}");
    let left = fs::read_to_string(&settings).unwrap();
    assert!(left.contains("rtk-bash-filter.sh") && !left.contains("markitdown"));
}

#[cfg(unix)]
#[test]
fn uninstall_keeps_what_a_linked_tools_folder_leads_to() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let theirs = temp.path().join("shared/rtk/versions/9.9.9/rtk");
    fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    fs::write(&theirs, "x").unwrap();
    let finder = temp.path().join("shared/.DS_Store");
    fs::write(&finder, "x").unwrap();
    fs::remove_dir(&paths.tools).unwrap();
    std::os::unix::fs::symlink(temp.path().join("shared"), &paths.tools).unwrap();
    let (success, text) = uninstall_with_root(&temp, temp.path(), paths.root.to_str().unwrap());
    assert!(success && theirs.exists() && finder.exists(), "{text}");
}
