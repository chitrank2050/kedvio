//! Tests for Serena tool integration.
//!
//! Validates isolated virtual environment installation, atomic symlink management,
//! per-client `--context` configuration profiles across Claude Code, Codex, and OpenCode,
//! receipt creation with differing client arguments, health checks, updates, and
//! uninstallation respecting user modifications.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::SerenaIntegration;
use kedvio::runtime::PythonRuntime;
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

fn setup_env(temp: &TempDir) -> (KedvioPaths, PythonRuntime) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let runtime = PythonRuntime::new(paths.clone());

    // Create mock python and pip in runtime bin
    let bin_dir = runtime.runtime_dir().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();

    let python_path = runtime.python_path();
    let pip_path = runtime.pip_path();

    // Mock python script: handles -V, -m venv, and -m pip install
    let python_script = r##"#!/bin/sh
if [ "$1" = "-V" ] || [ "$1" = "--version" ]; then
    echo "Python 3.12.8"
    exit 0
fi
if [ "$1" = "-m" ] && [ "$2" = "venv" ]; then
    DEST="$3"
    mkdir -p "$DEST/bin"
    cp "$0" "$DEST/bin/python3"
    chmod +x "$DEST/bin/python3"
    cat << 'EOF' > "$DEST/bin/pip"
#!/bin/sh
echo "pip mock ok"
exit 0
EOF
    chmod +x "$DEST/bin/pip"
    exit 0
fi
if [ "$1" = "-m" ] && [ "$2" = "pip" ]; then
    VENV_DIR=$(dirname $(dirname "$0"))
    if [ "$3" = "install" ]; then
        BIN="$VENV_DIR/bin/serena"
        cat << 'EOF' > "$BIN"
#!/bin/sh
if [ "$1" = "--version" ]; then
    echo "serena 1.7.0"
    exit 0
fi
echo "serena mcp server running"
exit 0
EOF
        chmod +x "$BIN"
        exit 0
    fi
fi
exit 0
"##;

    fs::write(&python_path, python_script).unwrap();
    fs::write(&pip_path, python_script).unwrap();
    fs::set_permissions(&python_path, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&pip_path, fs::Permissions::from_mode(0o755)).unwrap();

    (paths, runtime)
}

fn setup_client_adapters(
    temp: &TempDir,
    paths: &KedvioPaths,
) -> (ClaudeCodeAdapter, CodexAdapter, OpenCodeAdapter) {
    let claude_home = temp.path().join("claude_home");
    let codex_home = temp.path().join("codex_home");
    let opencode_home = temp.path().join("opencode_home");

    fs::create_dir_all(&claude_home).unwrap();
    fs::create_dir_all(&codex_home).unwrap();
    fs::create_dir_all(&opencode_home).unwrap();

    let claude = ClaudeCodeAdapter::new(claude_home, paths.receipts.clone());
    let codex = CodexAdapter::new(codex_home, paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(opencode_home, paths.receipts.clone());

    (claude, codex, opencode)
}

#[test]
fn serena_paths_and_per_client_mcp_entry() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);

    let integration = SerenaIntegration::new(paths.clone(), runtime);

    assert_eq!(integration.tool_dir(), paths.tools.join("serena"));
    assert_eq!(
        integration.version_dir(),
        paths.tools.join("serena/versions/1.7.0")
    );
    assert_eq!(
        integration.venv_dir(),
        paths.tools.join("serena/versions/1.7.0/venv")
    );
    assert_eq!(
        integration.current_symlink(),
        paths.tools.join("serena/current")
    );
    assert_eq!(
        integration.serena_bin(),
        paths.tools.join("serena/current/venv/bin/serena")
    );

    // Context flags for different clients
    assert_eq!(integration.context_for_client("claude"), "claude-code");
    assert_eq!(integration.context_for_client("claude_code"), "claude-code");
    assert_eq!(integration.context_for_client("codex"), "codex");
    assert_eq!(integration.context_for_client("opencode"), "claude-code");

    // Claude MCP entry
    let claude_entry = integration.mcp_entry_for_client("claude");
    assert!(
        claude_entry
            .args
            .contains(&"--project-from-cwd".to_string())
    );
    assert!(claude_entry.args.contains(&"--context".to_string()));
    assert!(claude_entry.args.contains(&"claude-code".to_string()));
    assert!(
        claude_entry
            .args
            .contains(&"--open-web-dashboard".to_string())
    );
    assert!(claude_entry.args.contains(&"False".to_string()));

    // Codex MCP entry
    let codex_entry = integration.mcp_entry_for_client("codex");
    assert!(codex_entry.args.contains(&"codex".to_string()));
    assert!(!codex_entry.args.contains(&"claude-code".to_string()));

    // OpenCode MCP entry
    let opencode_entry = integration.mcp_entry_for_client("opencode");
    assert!(opencode_entry.args.contains(&"claude-code".to_string()));
}

#[tokio::test]
async fn serena_install_creates_venv_and_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = SerenaIntegration::new(paths.clone(), runtime);

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    let receipt = integration.install(&adapters).await.unwrap();

    // Verify venv and symlink
    assert!(integration.version_dir().exists());
    assert!(integration.venv_dir().join("bin/serena").is_file());
    assert!(integration.current_symlink().exists());
    assert!(integration.serena_bin().is_file());

    // Verify Claude MCP entry in ~/.claude.json
    let claude_entry = claude.read_mcp_entry("serena").unwrap().unwrap();
    assert_eq!(
        claude_entry.command,
        integration.serena_bin().to_string_lossy()
    );
    assert!(claude_entry.args.contains(&"claude-code".to_string()));

    // Verify Codex MCP entry in ~/.codex/config.toml
    let codex_entry = codex.read_mcp_entry("serena").unwrap().unwrap();
    assert_eq!(
        codex_entry.command,
        integration.serena_bin().to_string_lossy()
    );
    assert!(codex_entry.args.contains(&"codex".to_string()));

    // Verify OpenCode MCP entry in ~/.config/opencode/opencode.json
    let opencode_entry = opencode.read_mcp_entry("serena").unwrap().unwrap();
    assert_eq!(
        opencode_entry.command,
        integration.serena_bin().to_string_lossy()
    );
    assert!(opencode_entry.args.contains(&"claude-code".to_string()));

    // Verify Receipt records differing client arguments
    assert_eq!(receipt.tool, "serena");
    assert_eq!(receipt.version, "1.7.0");
    assert_eq!(receipt.clients.len(), 3);

    let claude_receipt_content = &receipt.clients["claude"].entry_content;
    let codex_receipt_content = &receipt.clients["codex"].entry_content;
    assert_ne!(
        claude_receipt_content["args"], codex_receipt_content["args"],
        "Per-client args must differ between Claude and Codex"
    );

    // Verify receipt saved on disk
    let loaded = Receipt::load(&paths.receipts, "serena", "1.7.0").unwrap();
    assert_eq!(loaded.tool, "serena");
    assert_eq!(loaded.version, "1.7.0");
    assert_eq!(loaded.clients.len(), 3);
}

#[tokio::test]
async fn serena_uninstall_removes_matching_and_cleans_up() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = SerenaIntegration::new(paths.clone(), runtime);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    integration.install(&adapters).await.unwrap();

    // Verify installed
    assert!(claude.read_mcp_entry("serena").unwrap().is_some());
    assert!(codex.read_mcp_entry("serena").unwrap().is_some());
    assert!(opencode.read_mcp_entry("serena").unwrap().is_some());

    // Perform uninstall
    integration.uninstall(&adapters).unwrap();

    // Verify MCP entries removed
    assert!(claude.read_mcp_entry("serena").unwrap().is_none());
    assert!(codex.read_mcp_entry("serena").unwrap().is_none());
    assert!(opencode.read_mcp_entry("serena").unwrap().is_none());

    // Verify version dir and symlinks removed
    assert!(!integration.version_dir().exists());
    assert!(!integration.current_symlink().exists());

    // Verify receipt removed
    assert!(Receipt::load(&paths.receipts, "serena", "1.7.0").is_err());
}

#[tokio::test]
async fn serena_uninstall_preserves_user_customized_entry() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = SerenaIntegration::new(paths.clone(), runtime);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    integration.install(&adapters).await.unwrap();

    // User customizes Claude entry in ~/.claude.json
    let claude_cfg_path = temp.path().join("claude_home/.claude.json");
    let mut claude_cfg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claude_cfg_path).unwrap()).unwrap();
    claude_cfg["mcpServers"]["serena"]["args"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("--user-custom-flag"));
    fs::write(
        &claude_cfg_path,
        serde_json::to_string_pretty(&claude_cfg).unwrap(),
    )
    .unwrap();

    // Perform uninstall
    integration.uninstall(&adapters).unwrap();

    // Claude entry should be PRESERVED because user customized it
    let preserved = claude.read_mcp_entry("serena").unwrap();
    assert!(
        preserved.is_some(),
        "User-customized entry must be preserved"
    );
    assert!(
        preserved
            .unwrap()
            .args
            .contains(&"--user-custom-flag".to_string())
    );

    // Codex entry was unmodified, so it should be removed
    assert!(codex.read_mcp_entry("serena").unwrap().is_none());
}

#[tokio::test]
async fn serena_update_swaps_symlink_atomically() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = SerenaIntegration::new(paths.clone(), runtime);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    integration.install(&adapters).await.unwrap();

    assert_eq!(
        fs::read_link(integration.current_symlink()).unwrap(),
        integration.version_dir()
    );

    // Update to 1.8.0
    let receipt_v2 = integration.update("1.8.0", &adapters).await.unwrap();
    assert_eq!(receipt_v2.version, "1.8.0");

    let v2_dir = paths.tools.join("serena/versions/1.8.0");
    assert_eq!(
        fs::read_link(integration.current_symlink()).unwrap(),
        v2_dir
    );

    // Old receipt removed, new receipt exists
    assert!(Receipt::load(&paths.receipts, "serena", "1.7.0").is_err());
    assert!(Receipt::load(&paths.receipts, "serena", "1.8.0").is_ok());
}

#[tokio::test]
async fn serena_health_check() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (claude, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = SerenaIntegration::new(paths.clone(), runtime.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    integration.install(&adapters).await.unwrap();

    let health = integration.health_check();
    assert!(health.is_ok());
    // Missing installation returns error
    let uninstalled_paths = KedvioPaths::from_root(temp.path().join("uninstalled_root"));
    let uninstalled_integration = SerenaIntegration::new(uninstalled_paths, runtime);
    assert!(uninstalled_integration.health_check().is_err());
}

#[tokio::test]
async fn failed_registration_on_reinstall_keeps_the_working_version() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let (_, codex, _) = setup_client_adapters(&temp, &paths);
    let integration = SerenaIntegration::new(paths, runtime);
    integration.install(&[&codex]).await.unwrap();

    // The entry can still be read, but not written.
    let codex_dir = temp.path().join("codex_home/.codex");
    fs::set_permissions(&codex_dir, fs::Permissions::from_mode(0o555)).unwrap();
    let result = integration.install(&[&codex]).await;
    fs::set_permissions(&codex_dir, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(result.is_err());
    assert!(integration.health_check().is_ok());
}

#[tokio::test]
async fn failed_receipt_on_reinstall_keeps_the_working_version() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime) = setup_env(&temp);
    let integration = SerenaIntegration::new(paths.clone(), runtime);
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
    let integration = SerenaIntegration::new(paths.clone(), runtime);
    fs::remove_dir_all(&paths.receipts).unwrap();
    fs::write(&paths.receipts, "not a folder").unwrap();

    assert!(integration.install(&[]).await.is_err());
    assert!(!integration.version_dir().exists());
    assert!(fs::symlink_metadata(integration.current_symlink()).is_err());
}
