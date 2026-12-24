//! Tests for Context7 tool integration.
//!
//! Validates installation, atomic symlink management, MCP configuration
//! across agent clients, install receipt generation, health checks, updates,
//! and safe uninstalls preserving user modifications.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;

use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::Context7Integration;
use kedvio::runtime::NodeRuntime;
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

fn setup_env(temp: &TempDir) -> (KedvioPaths, NodeRuntime) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let runtime = NodeRuntime::new(paths.clone());

    // Create mock node and npm binaries
    let bin_dir = runtime.bin_dir();
    fs::create_dir_all(&bin_dir).unwrap();

    let node_path = runtime.node_path();
    let npm_path = runtime.npm_path();

    let node_script = r#"#!/bin/sh
if [ "$1" = "--version" ]; then
    echo "v22.23.2"
    exit 0
fi
# When called with script and --help
echo "context7 mcp server usage"
exit 0
"#;

    let npm_script = r#"#!/bin/sh
# Mock npm install: creates dist/index.js in target dir
DEST="node_modules/@upstash/context7-mcp/dist"
mkdir -p "$DEST"
cat << 'EOF' > "$DEST/index.js"
// mock context7 mcp entrypoint
console.log("context7 initialized");
EOF
chmod +x "$DEST/index.js"
exit 0
"#;

    fs::write(&node_path, node_script).unwrap();
    fs::write(&npm_path, npm_script).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&node_path, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&npm_path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    (paths, runtime)
}

fn setup_client_adapters(temp: &TempDir, paths: &KedvioPaths) -> (ClaudeCodeAdapter, CodexAdapter) {
    let claude_dir = temp.path().join("claude_home");
    fs::create_dir_all(&claude_dir).unwrap();
    let claude = ClaudeCodeAdapter::new(claude_dir, paths.receipts.clone());

    let codex_dir = temp.path().join("codex_home");
    fs::create_dir_all(&codex_dir).unwrap();
    let codex = CodexAdapter::new(codex_dir, paths.receipts.clone());

    (claude, codex)
}

#[test]
fn test_context7_paths_and_mcp_entry() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let integration = Context7Integration::new(paths.clone(), runtime.clone());

    assert_eq!(integration.tool_dir(), paths.tools.join("context7"));
    assert_eq!(
        integration.version_dir(),
        paths.tools.join("context7/versions/4.9.15")
    );
    assert_eq!(
        integration.current_symlink(),
        paths.tools.join("context7/current")
    );

    let mcp = integration.mcp_entry();
    assert_eq!(mcp.command, runtime.node_path().to_string_lossy());
    assert_eq!(
        mcp.args,
        vec![
            format!(
                "--env-file-if-exists={}",
                kedvio::integrations::context7::auth::credential_path(&paths).display()
            ),
            integration.entrypoint_js().to_string_lossy().to_string()
        ]
    );
}

#[tokio::test]
async fn test_context7_install_creates_symlink_and_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = Context7Integration::new(paths.clone(), runtime);
    let adapters: [&dyn ClientAdapter; 2] = [&claude, &codex];

    let receipt = integration.install(&adapters).await.unwrap();

    assert_eq!(receipt.tool, "context7");
    assert_eq!(receipt.version, "4.9.15");
    assert!(receipt.clients.contains_key("claude"));
    assert!(receipt.clients.contains_key("codex"));

    // Verify current symlink exists and points to versions/4.9.15
    let current = integration.current_symlink();
    assert!(current.is_symlink() || current.exists());
    assert!(integration.entrypoint_js().is_file());

    // Verify client configurations received the MCP entry
    let claude_entry = claude.read_mcp_entry("context7").unwrap();
    assert!(claude_entry.is_some());
    let entry = claude_entry.unwrap();
    assert_eq!(entry.command, integration.mcp_entry().command);

    let codex_entry = codex.read_mcp_entry("context7").unwrap();
    assert!(codex_entry.is_some());

    // Verify saved receipt on disk
    let loaded = Receipt::load(&paths.receipts, "context7", "4.9.15");
    assert!(loaded.is_ok());
    assert_eq!(loaded.unwrap().tool, "context7");
}

#[tokio::test]
async fn test_context7_uninstall_removes_mcp_and_cleans_dirs() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = Context7Integration::new(paths.clone(), runtime);
    let adapters: [&dyn ClientAdapter; 2] = [&claude, &codex];

    integration.install(&adapters).await.unwrap();
    assert!(claude.read_mcp_entry("context7").unwrap().is_some());

    integration.uninstall(&adapters).unwrap();

    // Verify MCP entries removed
    assert!(claude.read_mcp_entry("context7").unwrap().is_none());
    assert!(codex.read_mcp_entry("context7").unwrap().is_none());

    // Verify files removed
    assert!(!integration.current_symlink().exists());
    assert!(!integration.version_dir().exists());
    assert!(Receipt::load(&paths.receipts, "context7", "4.9.15").is_err());
}

#[tokio::test]
async fn test_context7_uninstall_preserves_user_customized_entry() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = Context7Integration::new(paths.clone(), runtime);
    let adapters: [&dyn ClientAdapter; 2] = [&claude, &codex];

    integration.install(&adapters).await.unwrap();

    // Simulate user directly modifying the Claude config file
    let claude_cfg_path = temp.path().join("claude_home").join(".claude.json");
    let mut cfg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claude_cfg_path).unwrap()).unwrap();
    cfg["mcpServers"]["context7"]["args"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("--custom-user-flag"));
    fs::write(
        &claude_cfg_path,
        serde_json::to_string_pretty(&cfg).unwrap(),
    )
    .unwrap();

    integration.uninstall(&adapters).unwrap();

    // Claude entry should be preserved because it was customized!
    let preserved = claude.read_mcp_entry("context7").unwrap();
    assert!(preserved.is_some());
    assert!(
        preserved
            .unwrap()
            .args
            .contains(&"--custom-user-flag".to_string())
    );

    // Codex entry was untouched by user, so it should be cleanly removed
    assert!(codex.read_mcp_entry("context7").unwrap().is_none());
}

#[tokio::test]
async fn test_context7_update_swaps_symlink_atomically() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = Context7Integration::new(paths.clone(), runtime.clone());
    let adapters: [&dyn ClientAdapter; 2] = [&claude, &codex];

    integration.install(&adapters).await.unwrap();
    assert_eq!(
        fs::canonicalize(integration.current_symlink()).unwrap(),
        fs::canonicalize(integration.version_dir()).unwrap()
    );

    // Update to 4.1.0
    let new_receipt = Context7Integration::with_version(paths.clone(), runtime, "4.1.0")
        .install(&adapters)
        .await
        .unwrap();
    assert_eq!(new_receipt.version, "4.1.0");

    let updated_version_dir = paths.tools.join("context7/versions/4.1.0");
    assert_eq!(
        fs::canonicalize(integration.current_symlink()).unwrap(),
        fs::canonicalize(&updated_version_dir).unwrap()
    );

    assert!(Receipt::load(&paths.receipts, "context7", "4.1.0").is_ok());
}

#[test]
fn test_health_check_verifies_entrypoint() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let integration = Context7Integration::new(paths, runtime);

    // Create entrypoint file
    let entry = integration.entrypoint_js();
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, "console.log('mock context7');").unwrap();

    let result = integration.health_check();
    assert!(result.is_ok());
}

#[tokio::test]
async fn failed_registration_preserves_existing_codex_installation() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (_, codex) = setup_client_adapters(&temp, &paths);
    let integration = Context7Integration::new(paths.clone(), runtime.clone());
    integration.install(&[&codex]).await.unwrap();
    let config = temp.path().join("codex_home/.codex/config.toml");
    let skill = temp
        .path()
        .join("codex_home/.agents/skills/context7-mcp/SKILL.md");
    let before_config = fs::read(&config).unwrap();
    let before_skill = fs::read(&skill).unwrap();
    let agents = temp.path().join("codex_home/.codex/AGENTS.md");
    let mut text = fs::read_to_string(&agents).unwrap();
    text.push_str("\n<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->\n");
    fs::write(&agents, text).unwrap();
    let next = Context7Integration::with_version(paths, runtime, "4.1.0");
    assert!(next.install(&[&codex]).await.is_err());
    assert_eq!(fs::read(config).unwrap(), before_config);
    assert_eq!(fs::read(skill).unwrap(), before_skill);
    assert_eq!(
        fs::read_link(integration.current_symlink()).unwrap(),
        integration.version_dir()
    );
}

#[tokio::test]
async fn authentication_migrates_install_receipt_for_reenable_and_repair() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (_, codex) = setup_client_adapters(&temp, &paths);
    let integration = Context7Integration::new(paths.clone(), runtime);
    let mut receipt = integration.install(&[&codex]).await.unwrap();
    let mut legacy = integration.mcp_entry();
    legacy.args.remove(0);
    codex.write_mcp_entry("context7", &legacy).unwrap();
    receipt.clients.get_mut("codex").unwrap().entry_content =
        serde_json::to_value(&legacy).unwrap();
    receipt.save(&paths.receipts).unwrap();
    let key = format!("ctx7sk-{}", "synthetic".repeat(5));
    kedvio::integrations::context7::auth::configure(&paths, &codex, &key).unwrap();
    let updated = Receipt::load(&paths.receipts, "context7", &receipt.version).unwrap();
    let recorded: kedvio::catalog::schema::McpEntry =
        serde_json::from_value(updated.clients["codex"].entry_content.clone()).unwrap();
    assert_eq!(recorded, integration.mcp_entry());
    codex.remove_mcp_entry("context7").unwrap();
    codex.write_mcp_entry("context7", &recorded).unwrap();
    assert_eq!(
        codex.read_mcp_entry("context7").unwrap(),
        Some(integration.mcp_entry())
    );
    codex.verify_mcp_entry("context7").unwrap();
    assert!(kedvio::integrations::context7::auth::credential_path(&paths).exists());
}

#[tokio::test]
async fn authentication_and_recovery_use_credential_launcher_for_all_clients() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let home = temp.path().join("all_clients");
    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = kedvio::clients::OpenCodeAdapter::new(home, paths.receipts.clone());
    let adapters: [&dyn ClientAdapter; 3] = [&claude, &codex, &opencode];
    let integration = Context7Integration::new(paths.clone(), runtime);
    let mut receipt = integration.install(&adapters).await.unwrap();
    for adapter in adapters {
        let mut legacy = integration.mcp_entry();
        legacy.args.remove(0);
        adapter.write_mcp_entry("context7", &legacy).unwrap();
        receipt.clients.get_mut(adapter.id()).unwrap().entry_content =
            serde_json::to_value(legacy).unwrap();
    }
    receipt.save(&paths.receipts).unwrap();
    opencode.set_mcp_enabled("context7", false).unwrap();
    for adapter in adapters {
        let key = format!("ctx7sk-{}", "synthetic".repeat(5));
        kedvio::integrations::context7::auth::configure(&paths, adapter, &key).unwrap();
        let current = Receipt::load(&paths.receipts, "context7", &receipt.version).unwrap();
        let recorded: kedvio::catalog::schema::McpEntry =
            serde_json::from_value(current.clients[adapter.id()].entry_content.clone()).unwrap();
        assert_eq!(recorded, integration.mcp_entry());
        adapter.verify_mcp_entry("context7").unwrap();
        assert_eq!(opencode.is_mcp_enabled("context7").unwrap(), Some(false));
        adapter.remove_mcp_entry("context7").unwrap();
        adapter.write_mcp_entry("context7", &recorded).unwrap();
        assert!(adapter.verify_mcp_guidance("context7").unwrap());
        assert_eq!(adapter.read_mcp_entry("context7").unwrap(), Some(recorded));
    }
    let final_receipt = Receipt::load(&paths.receipts, "context7", &receipt.version).unwrap();
    for adapter in adapters {
        let entry: kedvio::catalog::schema::McpEntry =
            serde_json::from_value(final_receipt.clients[adapter.id()].entry_content.clone())
                .unwrap();
        assert_eq!(entry, integration.mcp_entry());
    }
}

#[tokio::test]
async fn failed_authentication_preserves_previous_or_absent_credential() {
    use kedvio::integrations::context7::auth;
    for existing in [false, true] {
        let temp = TempDir::new().unwrap();
        let (paths, runtime) = setup_env(&temp);
        let (_, codex) = setup_client_adapters(&temp, &paths);
        let integration = Context7Integration::new(paths.clone(), runtime);
        integration.install(&[&codex]).await.unwrap();
        let old = format!("ctx7sk-{}", "previous".repeat(5));
        if existing {
            auth::store_key(&paths, &old).unwrap();
        }
        let credential = auth::credential_path(&paths);
        let before = fs::read(&credential).ok();
        let config = temp.path().join("codex_home/.codex/config.toml");
        let original_config = fs::read(&config).unwrap();
        let agents = temp.path().join("codex_home/.codex/AGENTS.md");
        let mut text = fs::read_to_string(&agents).unwrap();
        text.push_str("\n<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->\n");
        fs::write(&agents, text).unwrap();
        assert!(
            auth::configure(
                &paths,
                &codex,
                &format!("ctx7sk-{}", "replacement".repeat(5))
            )
            .is_err()
        );
        assert_eq!(fs::read(&credential).ok(), before);
        assert_eq!(fs::read(&config).unwrap(), original_config);
    }
}

#[tokio::test]
async fn failed_registration_on_reinstall_keeps_the_working_version() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (_, codex) = setup_client_adapters(&temp, &paths);
    let integration = Context7Integration::new(paths, runtime);
    integration.install(&[&codex]).await.unwrap();

    let agents = temp.path().join("codex_home/.codex/AGENTS.md");
    let mut text = fs::read_to_string(&agents).unwrap();
    text.push_str("\n<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->\n");
    fs::write(&agents, text).unwrap();

    assert!(integration.install(&[&codex]).await.is_err());
    assert!(integration.health_check().is_ok());
}

#[tokio::test]
async fn failed_receipt_on_reinstall_keeps_the_working_version() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let integration = Context7Integration::new(paths.clone(), runtime);
    let receipt = integration.install(&[]).await.unwrap();
    // A folder in the receipt's place makes saving it fail.
    let receipt_path = receipt.save(&paths.receipts).unwrap();
    fs::remove_file(&receipt_path).unwrap();
    fs::create_dir(&receipt_path).unwrap();

    assert!(integration.install(&[]).await.is_err());
    assert!(integration.health_check().is_ok());
}

#[tokio::test]
async fn failed_first_install_leaves_no_version_behind() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let integration = Context7Integration::new(paths.clone(), runtime);
    fs::remove_dir_all(&paths.receipts).unwrap();
    fs::write(&paths.receipts, "not a folder").unwrap();

    assert!(integration.install(&[]).await.is_err());
    assert!(!integration.version_dir().exists());
    assert!(fs::symlink_metadata(integration.current_symlink()).is_err());
}
