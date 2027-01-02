//! Tests for Codebase Memory tool integration.
//!
//! Validates native binary installation, staging isolation, atomic symlink management,
//! persistent cache preservation (`CBM_CACHE_DIR`), MCP configuration across
//! Claude Code, Claude Desktop, Codex, and OpenCode, health checks, updates,
//! and uninstallation preserving user-indexed graph data.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;

use kedvio::clients::editors::{EditorAdapter, EditorKind};
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::CodebaseMemoryIntegration;
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

/// Creates a tar archive with mock entries `(rel_path, content, is_executable)`.
fn create_test_tar(dest: &Path, entries: &[(&str, &[u8], bool)]) {
    let file = fs::File::create(dest).unwrap();
    let mut tar = tar::Builder::new(file);

    for (rel_path, content, is_executable) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_cksum();
        let mode = if *is_executable { 0o755 } else { 0o644 };
        header.set_mode(mode);
        tar.append_data(&mut header, *rel_path, *content).unwrap();
    }

    tar.finish().unwrap();
}

fn setup_env(temp: &TempDir) -> KedvioPaths {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();
    paths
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

fn mock_binary_script() -> &'static [u8] {
    b"#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n    echo \"codebase-memory-mcp 0.10.8\"\n    exit 0\nfi\necho \"codebase memory server running\"\nexit 0\n"
}

#[test]
fn codebase_memory_paths_and_mcp_entry() {
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);

    let integration = CodebaseMemoryIntegration::new(paths.clone());

    assert_eq!(integration.tool_dir(), paths.tools.join("codebase-memory"));
    assert_eq!(
        integration.version_dir(),
        paths.tools.join("codebase-memory/versions/0.10.8")
    );
    assert_eq!(
        integration.current_symlink(),
        paths.tools.join("codebase-memory/current")
    );
    assert_eq!(
        integration.binary_path(),
        paths
            .tools
            .join("codebase-memory/current/codebase-memory-mcp")
    );
    assert_eq!(integration.cache_dir(), paths.cache.join("codebase-memory"));

    let mcp = integration.mcp_entry();
    assert_eq!(
        mcp.command,
        integration.binary_path().to_string_lossy().to_string()
    );
    assert_eq!(
        mcp.env.get("CBM_CACHE_DIR").map(|s| s.as_str()),
        Some(integration.cache_dir().to_string_lossy().as_ref())
    );
}

#[tokio::test]
async fn codebase_memory_install_from_archive_and_receipt() {
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = CodebaseMemoryIntegration::new(paths.clone());

    // Create mock archive containing codebase-memory-mcp
    let archive_path = temp.path().join("codebase-memory-mcp.tar");
    create_test_tar(
        &archive_path,
        &[("codebase-memory-mcp", mock_binary_script(), true)],
    );

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    let receipt = integration
        .install_from_archive(&archive_path, &adapters)
        .unwrap();

    // Verify binary and symlink
    assert!(integration.version_dir().exists());
    assert!(
        integration
            .version_dir()
            .join("codebase-memory-mcp")
            .is_file()
    );
    assert!(integration.current_symlink().exists());
    assert!(integration.binary_path().is_file());

    // Verify persistent cache directory was created
    assert!(integration.cache_dir().is_dir());

    // Verify Claude Code MCP entry
    let claude_entry = claude.read_mcp_entry("codebase-memory").unwrap().unwrap();
    assert_eq!(
        claude_entry.command,
        integration.binary_path().to_string_lossy()
    );
    assert_eq!(
        claude_entry.env.get("CBM_CACHE_DIR"),
        Some(&integration.cache_dir().to_string_lossy().to_string())
    );

    // Verify Claude Desktop MCP entry
    let desktop_entry = desktop.read_mcp_entry("codebase-memory").unwrap().unwrap();
    assert_eq!(
        desktop_entry.command,
        integration.binary_path().to_string_lossy()
    );

    // Verify Codex MCP entry
    let codex_entry = codex.read_mcp_entry("codebase-memory").unwrap().unwrap();
    assert_eq!(
        codex_entry.command,
        integration.binary_path().to_string_lossy()
    );

    // Verify OpenCode MCP entry
    let opencode_entry = opencode.read_mcp_entry("codebase-memory").unwrap().unwrap();
    assert_eq!(
        opencode_entry.command,
        integration.binary_path().to_string_lossy()
    );

    // Verify Receipt
    assert_eq!(receipt.tool, "codebase-memory");
    assert_eq!(receipt.version, "0.10.8");
    assert_eq!(receipt.clients.len(), 4);
    assert!(receipt.paths.contains(&integration.cache_dir()));

    let loaded = Receipt::load(&paths.receipts, "codebase-memory", "0.10.8").unwrap();
    assert_eq!(loaded.tool, "codebase-memory");
    assert_eq!(loaded.clients.len(), 4);
}

#[tokio::test]
async fn codebase_memory_cache_persists_across_uninstall() {
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = CodebaseMemoryIntegration::new(paths.clone());

    let archive_path = temp.path().join("codebase-memory-mcp.tar");
    create_test_tar(
        &archive_path,
        &[("codebase-memory-mcp", mock_binary_script(), true)],
    );

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    integration
        .install_from_archive(&archive_path, &adapters)
        .unwrap();

    // Create a mock indexed graph database in the cache dir
    let user_graph_file = integration.cache_dir().join("codebase_graph.db");
    fs::write(&user_graph_file, "user indexed graph data").unwrap();
    assert!(user_graph_file.is_file());

    // Perform uninstall
    integration.uninstall(&adapters).unwrap();

    // Tool files removed
    assert!(!integration.version_dir().exists());
    assert!(!integration.current_symlink().exists());

    // Client configs cleared
    assert!(claude.read_mcp_entry("codebase-memory").unwrap().is_none());
    assert!(desktop.read_mcp_entry("codebase-memory").unwrap().is_none());
    assert!(codex.read_mcp_entry("codebase-memory").unwrap().is_none());
    assert!(
        opencode
            .read_mcp_entry("codebase-memory")
            .unwrap()
            .is_none()
    );

    // Receipt removed
    assert!(Receipt::load(&paths.receipts, "codebase-memory", "0.10.8").is_err());

    // CRITICAL: Cache directory and user's graph data must be preserved!
    assert!(
        integration.cache_dir().is_dir(),
        "Cache directory must not be deleted on uninstall"
    );
    assert!(
        user_graph_file.is_file(),
        "User index database must be preserved across uninstallation"
    );
    assert_eq!(
        fs::read_to_string(&user_graph_file).unwrap(),
        "user indexed graph data"
    );
}

#[tokio::test]
async fn codebase_memory_uninstall_preserves_user_edits() {
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = CodebaseMemoryIntegration::new(paths.clone());

    let archive_path = temp.path().join("codebase-memory-mcp.tar");
    create_test_tar(
        &archive_path,
        &[("codebase-memory-mcp", mock_binary_script(), true)],
    );

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    integration
        .install_from_archive(&archive_path, &adapters)
        .unwrap();

    // User customizes Claude Code MCP entry
    let claude_cfg_path = temp.path().join("claude_home/.claude.json");
    let mut claude_cfg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claude_cfg_path).unwrap()).unwrap();
    claude_cfg["mcpServers"]["codebase-memory"]["args"] =
        serde_json::json!(["--custom-indexing-threads", "8"]);
    fs::write(
        &claude_cfg_path,
        serde_json::to_string_pretty(&claude_cfg).unwrap(),
    )
    .unwrap();

    // Perform uninstall
    integration.uninstall(&adapters).unwrap();

    // Claude Code customized entry is preserved
    let preserved = claude.read_mcp_entry("codebase-memory").unwrap();
    assert!(
        preserved.is_some(),
        "User-customized entry must be preserved"
    );
    assert_eq!(
        preserved.unwrap().args,
        vec!["--custom-indexing-threads", "8"]
    );

    // Unmodified entries are removed
    assert!(desktop.read_mcp_entry("codebase-memory").unwrap().is_none());
    assert!(codex.read_mcp_entry("codebase-memory").unwrap().is_none());
    assert!(
        opencode
            .read_mcp_entry("codebase-memory")
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn codebase_memory_update_atomic_symlink_preserves_cache() {
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = CodebaseMemoryIntegration::new(paths.clone());

    let archive_path = temp.path().join("codebase-memory-mcp.tar");
    create_test_tar(
        &archive_path,
        &[("codebase-memory-mcp", mock_binary_script(), true)],
    );

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    integration
        .install_from_archive(&archive_path, &adapters)
        .unwrap();

    // Create user cache data
    let user_cache = integration.cache_dir().join("data.idx");
    fs::write(&user_cache, "index version 1").unwrap();

    // Create update integration for 0.11.0
    let v2_integration = CodebaseMemoryIntegration::with_source(
        paths.clone(),
        "0.11.0",
        "https://example.com/mock.tar.gz",
        "sha256:dummy",
    );

    let v2_binary_script = b"#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then\n    echo \"codebase-memory-mcp 0.11.0\"\n    exit 0\nfi\nexit 0\n";
    let v2_archive = temp.path().join("codebase-memory-0.11.0.tar");
    create_test_tar(
        &v2_archive,
        &[("codebase-memory-mcp", v2_binary_script, true)],
    );

    let v2_receipt = v2_integration
        .install_from_archive(&v2_archive, &adapters)
        .unwrap();

    assert_eq!(v2_receipt.version, "0.11.0");

    let v2_dir = paths.tools.join("codebase-memory/versions/0.11.0");
    assert_eq!(
        fs::read_link(v2_integration.current_symlink()).unwrap(),
        v2_dir
    );

    // Cache is preserved during update
    assert!(user_cache.is_file());
    assert_eq!(fs::read_to_string(&user_cache).unwrap(), "index version 1");

    // An update that does not run leaves the working version in use.
    let broken = temp.path().join("broken.tar");
    create_test_tar(
        &broken,
        &[("codebase-memory-mcp", b"#!/bin/sh\nexit 1\n", true)],
    );
    let v3_integration = CodebaseMemoryIntegration::with_source(
        paths.clone(),
        "0.12.0",
        "https://example.com/mock.tar.gz",
        "sha256:dummy",
    );
    assert!(
        v3_integration
            .install_from_archive(&broken, &adapters)
            .is_err()
    );
    assert_eq!(
        fs::read_link(v2_integration.current_symlink()).unwrap(),
        v2_dir
    );
    assert!(!v3_integration.version_dir().exists());
}

#[tokio::test]
async fn codebase_memory_health_check() {
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = CodebaseMemoryIntegration::new(paths.clone());

    let archive_path = temp.path().join("codebase-memory-mcp.tar");
    create_test_tar(
        &archive_path,
        &[("codebase-memory-mcp", mock_binary_script(), true)],
    );

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    integration
        .install_from_archive(&archive_path, &adapters)
        .unwrap();

    let health = integration.health_check();
    assert!(health.is_ok());
    assert!(health.unwrap().contains("Codebase Memory responsive"));

    // Missing installation returns error
    let uninstalled_paths = KedvioPaths::from_root(temp.path().join("uninstalled_root"));
    let uninstalled_integration = CodebaseMemoryIntegration::new(uninstalled_paths);
    assert!(uninstalled_integration.health_check().is_err());
}

#[test]
fn keeping_switched_off_clients_leaves_them_off_and_records_the_new_entry() {
    use kedvio::integrations::SwitchedOff;
    let temp = TempDir::new().unwrap();
    let paths = setup_env(&temp);
    let (claude, _, codex, opencode) = setup_client_adapters(&temp, &paths);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    let archive = temp.path().join("codebase-memory-mcp.tar");
    create_test_tar(
        &archive,
        &[("codebase-memory-mcp", mock_binary_script(), true)],
    );
    let version = |version: &str| {
        CodebaseMemoryIntegration::with_source(paths.clone(), version, "unused", "unused")
    };
    version("0.10.7")
        .install_from_archive(&archive, &adapters)
        .unwrap();
    claude.disable_mcp_entry("codebase-memory").unwrap();
    opencode.set_mcp_enabled("codebase-memory", false).unwrap();
    let config = temp.path().join("claude_home/.claude.json");
    let before = fs::read(&config).unwrap();

    let updated = version("0.10.8").with_switched_off(SwitchedOff::Keep);
    let receipt = updated.install_from_archive(&archive, &adapters).unwrap();

    assert_eq!(fs::read(&config).unwrap(), before);
    assert!(claude.is_mcp_disabled("codebase-memory").unwrap());
    assert!(opencode.mcp_switched_off("codebase-memory").unwrap());
    assert!(!codex.mcp_switched_off("codebase-memory").unwrap());
    assert_eq!(
        receipt.clients["claude"].entry_content,
        serde_json::to_value(updated.mcp_entry()).unwrap()
    );

    version("0.10.8")
        .install_from_archive(&archive, &adapters)
        .unwrap();
    assert!(!claude.is_mcp_disabled("codebase-memory").unwrap());
    assert!(claude.read_mcp_entry("codebase-memory").unwrap().is_some());
}
