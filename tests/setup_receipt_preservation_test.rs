//! Direct selected-client setup keeps earlier registrations and guidance ownership.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
#![allow(clippy::unwrap_used)]
use kedvio::{
    clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, ShellManager},
    commands::setup,
    core::paths::KedvioPaths,
    runtime::NodeRuntime,
    state::receipt::Receipt,
};
use std::{fs, os::unix::fs::PermissionsExt};

#[tokio::test]
async fn sequential_direct_setup_preserves_both_clients_and_guidance() {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let runtime = NodeRuntime::new(paths.clone());
    fs::create_dir_all(runtime.bin_dir()).unwrap();
    fs::write(runtime.node_path(), "#!/bin/sh\nif [ \"$1\" = --version ]; then printf 'v22.23.2\\n'; else printf 'fixture MCP usage\\n'; fi\n").unwrap();
    fs::write(runtime.npm_path(), "#!/bin/sh\n/bin/mkdir -p node_modules/@upstash/context7-mcp/dist\nprintf 'fixture context7 entrypoint\\n' > node_modules/@upstash/context7-mcp/dist/index.js\n").unwrap();
    for binary in [runtime.node_path(), runtime.npm_path()] {
        fs::set_permissions(binary, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let home = temp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let selection = ["context7".into()];
    setup::run_with_adapters(
        &paths,
        &[&claude],
        ShellManager::from_home(&home),
        Some("claude"),
        &selection,
        false,
        true,
        true,
        false,
    )
    .await
    .unwrap();
    let first_entry = claude.read_mcp_entry("context7").unwrap();
    let mut first = Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    first.extra.insert(
        "earlier_backup_reference".into(),
        serde_json::json!("fixture-recovery-reference"),
    );
    first.save(&paths.receipts).unwrap();
    assert!(claude.verify_mcp_guidance("context7").unwrap());
    setup::run_with_adapters(
        &paths,
        &[&codex],
        ShellManager::from_home(&home),
        Some("codex"),
        &selection,
        false,
        true,
        true,
        false,
    )
    .await
    .unwrap();
    let both = Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    assert_eq!(both.clients["claude"], first.clients["claude"]);
    assert!(both.clients.contains_key("codex"));
    assert_eq!(
        both.extra["earlier_backup_reference"],
        first.extra["earlier_backup_reference"]
    );
    assert_eq!(claude.read_mcp_entry("context7").unwrap(), first_entry);
    assert!(claude.verify_mcp_guidance("context7").unwrap());
    assert!(codex.verify_mcp_guidance("context7").unwrap());
    claude.verify_mcp_entry("context7").unwrap();
    codex.verify_mcp_entry("context7").unwrap();
}
