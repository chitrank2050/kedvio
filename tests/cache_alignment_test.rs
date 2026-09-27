//! Tests verifying deterministic prompt cache alignment and byte-for-byte idempotency across clients.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::instructions::{
    insert_or_update_managed_instructions, read_managed_instructions, strip_managed_block,
};
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{
    ClaudeCodeAdapter, ClaudeDesktopAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter,
};
use kedvio::core::paths::KedvioPaths;
use tempfile::TempDir;

fn setup_test_env(temp: &TempDir) -> (KedvioPaths, ShellManager) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let shell_profile = temp.path().join(".zshrc");
    fs::write(&shell_profile, "# user zshrc\n").unwrap();
    let shell_manager = ShellManager::with_targets(vec![shell_profile]);

    (paths, shell_manager)
}

fn sample_entry(command_name: &str) -> McpEntry {
    McpEntry {
        command: command_name.to_string(),
        args: vec!["--flag".to_string(), "arg1".to_string()],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    }
}

#[test]
fn test_claude_code_deterministic_cache_alignment() {
    let temp = TempDir::new().unwrap();
    let (paths, _) = setup_test_env(&temp);
    let claude_home = temp.path().join("claude_home");
    fs::create_dir_all(&claude_home).unwrap();

    let claude = ClaudeCodeAdapter::new(claude_home.clone(), paths.receipts.clone());

    // Register tools in reverse alphabetical order: zebra, then mike, then alpha
    claude
        .write_mcp_entry("zebra", &sample_entry("zebra-bin"))
        .unwrap();
    claude
        .write_mcp_entry("mike", &sample_entry("mike-bin"))
        .unwrap();
    claude
        .write_mcp_entry("alpha", &sample_entry("alpha-bin"))
        .unwrap();

    let config_path = claude.managed_files().into_iter().next().unwrap();
    let first_run_bytes = fs::read(&config_path).unwrap();
    let first_run_str = String::from_utf8(first_run_bytes.clone()).unwrap();

    // Verify alphabetical ordering of keys in raw JSON
    let alpha_pos = first_run_str.find("\"alpha\"").expect("alpha found");
    let mike_pos = first_run_str.find("\"mike\"").expect("mike found");
    let zebra_pos = first_run_str.find("\"zebra\"").expect("zebra found");
    assert!(
        alpha_pos < mike_pos && mike_pos < zebra_pos,
        "MCP servers must be ordered alphabetically to preserve prompt cache"
    );

    // Re-register the same tools in a different order: alpha, zebra, mike
    claude
        .write_mcp_entry("alpha", &sample_entry("alpha-bin"))
        .unwrap();
    claude
        .write_mcp_entry("zebra", &sample_entry("zebra-bin"))
        .unwrap();
    claude
        .write_mcp_entry("mike", &sample_entry("mike-bin"))
        .unwrap();

    let second_run_bytes = fs::read(&config_path).unwrap();
    assert_eq!(
        first_run_bytes, second_run_bytes,
        "Repeated client registration must produce byte-identical configuration"
    );
}

#[test]
fn test_opencode_deterministic_cache_alignment() {
    let temp = TempDir::new().unwrap();
    let (paths, _) = setup_test_env(&temp);
    let opencode_home = temp.path().join("opencode_home");
    fs::create_dir_all(&opencode_home).unwrap();

    let opencode = OpenCodeAdapter::new(opencode_home.clone(), paths.receipts.clone());

    // Register tools out of order
    opencode
        .write_mcp_entry("omega", &sample_entry("omega-bin"))
        .unwrap();
    opencode
        .write_mcp_entry("beta", &sample_entry("beta-bin"))
        .unwrap();

    let config_path = opencode.managed_files().into_iter().next().unwrap();
    let run1_bytes = fs::read(&config_path).unwrap();
    let run1_str = String::from_utf8(run1_bytes.clone()).unwrap();

    let beta_pos = run1_str.find("\"beta\"").expect("beta found");
    let omega_pos = run1_str.find("\"omega\"").expect("omega found");
    assert!(
        beta_pos < omega_pos,
        "Keys in OpenCode mcp block must be alphabetically sorted"
    );

    // Idempotency re-registration
    opencode
        .write_mcp_entry("beta", &sample_entry("beta-bin"))
        .unwrap();
    opencode
        .write_mcp_entry("omega", &sample_entry("omega-bin"))
        .unwrap();

    let run2_bytes = fs::read(&config_path).unwrap();
    assert_eq!(
        run1_bytes, run2_bytes,
        "OpenCode config must remain byte-identical"
    );
}

#[test]
fn test_codex_deterministic_cache_alignment() {
    let temp = TempDir::new().unwrap();
    let (paths, _) = setup_test_env(&temp);
    let codex_home = temp.path().join("codex_home");
    fs::create_dir_all(&codex_home).unwrap();

    let codex = CodexAdapter::new(codex_home.clone(), paths.receipts.clone());

    // Register tools in reverse order
    codex
        .write_mcp_entry("zulu", &sample_entry("zulu-bin"))
        .unwrap();
    codex
        .write_mcp_entry("echo", &sample_entry("echo-bin"))
        .unwrap();

    let config_path = codex.managed_files().into_iter().next().unwrap();
    let run1_bytes = fs::read(&config_path).unwrap();
    let run1_str = String::from_utf8(run1_bytes.clone()).unwrap();

    let echo_pos = run1_str
        .find("[mcp_servers.echo]")
        .expect("echo section found");
    let zulu_pos = run1_str
        .find("[mcp_servers.zulu]")
        .expect("zulu section found");
    assert!(
        echo_pos < zulu_pos,
        "Codex MCP tables must be sorted alphabetically"
    );

    // Re-register in opposite order
    codex
        .write_mcp_entry("echo", &sample_entry("echo-bin"))
        .unwrap();
    codex
        .write_mcp_entry("zulu", &sample_entry("zulu-bin"))
        .unwrap();

    let run2_bytes = fs::read(&config_path).unwrap();
    assert_eq!(
        run1_bytes, run2_bytes,
        "Codex TOML config must remain byte-identical"
    );
}

#[test]
fn test_claude_desktop_deterministic_cache_alignment() {
    let temp = TempDir::new().unwrap();
    let (paths, _) = setup_test_env(&temp);
    let desktop_home = temp.path().join("desktop_home");
    fs::create_dir_all(&desktop_home).unwrap();

    let desktop = ClaudeDesktopAdapter::new(desktop_home.clone(), paths.receipts.clone());

    // Register tools out of order
    desktop
        .write_mcp_entry("tango", &sample_entry("tango-bin"))
        .unwrap();
    desktop
        .write_mcp_entry("bravo", &sample_entry("bravo-bin"))
        .unwrap();

    let config_path = desktop.managed_files().into_iter().next().unwrap();
    let run1_bytes = fs::read(&config_path).unwrap();
    let run1_str = String::from_utf8(run1_bytes.clone()).unwrap();

    let bravo_pos = run1_str.find("\"bravo\"").expect("bravo found");
    let tango_pos = run1_str.find("\"tango\"").expect("tango found");
    assert!(
        bravo_pos < tango_pos,
        "Claude Desktop keys must be sorted alphabetically"
    );

    // Idempotency re-registration
    desktop
        .write_mcp_entry("bravo", &sample_entry("bravo-bin"))
        .unwrap();
    desktop
        .write_mcp_entry("tango", &sample_entry("tango-bin"))
        .unwrap();

    let run2_bytes = fs::read(&config_path).unwrap();
    assert_eq!(
        run1_bytes, run2_bytes,
        "Claude Desktop config must remain byte-identical"
    );
}

#[test]
fn test_instruction_sequencing_idempotency_and_preservation() {
    let initial_content = "# Project Title\n\nWelcome to our repo.\n\n## Section 1\nContent.\n";
    let instructions_v1 = "Use rtk cargo test.\n";
    let instructions_v2 = "Use rtk cargo test.\nUse rtk clippy.\n";

    // Insert v1
    let res1 = insert_or_update_managed_instructions(initial_content, instructions_v1);
    assert!(
        res1.starts_with(
            "# Project Title\n\nWelcome to our repo.\n\n<!-- BEGIN KEDVIO MANAGED -->\n"
        )
    );
    assert!(res1.contains("Use rtk cargo test."));
    assert!(res1.contains("## Section 1\nContent."));

    // Insert v1 again (no change, byte-identical)
    let res1_idempotent = insert_or_update_managed_instructions(&res1, instructions_v1);
    assert_eq!(
        res1, res1_idempotent,
        "Idempotent instruction update must be byte-identical"
    );

    // Update to v2 (replaces block in-place)
    let res2 = insert_or_update_managed_instructions(&res1, instructions_v2);
    assert!(res2.contains("Use rtk clippy."));
    assert_eq!(
        read_managed_instructions(&res2).as_deref(),
        Some(instructions_v2.trim())
    );

    // Strip managed block returns to original content without trailing/leading drift
    let stripped = strip_managed_block(&res2);
    assert_eq!(stripped.trim(), initial_content.trim());
}
