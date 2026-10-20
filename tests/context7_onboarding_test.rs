//! Context7 onboarding must preserve user configuration and independent tool instructions.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::catalog::schema::McpEntry;
use kedvio::clients::{ClientAdapter, CodexAdapter};
use std::collections::BTreeMap;
use tempfile::TempDir;

fn entry() -> McpEntry {
    McpEntry {
        command: "/managed/node".into(),
        args: vec!["/managed/context7/index.js".into()],
        base_args: vec![],
        env: BTreeMap::new(),
        env_var: None,
    }
}

#[test]
fn registration_installs_guidance_idempotently_and_uninstall_restores_user_text() {
    let temp = TempDir::new().unwrap();
    let adapter = CodexAdapter::new(temp.path().to_path_buf(), temp.path().join("receipts"));
    let agents = temp.path().join(".codex/AGENTS.md");
    std::fs::create_dir_all(agents.parent().unwrap()).unwrap();
    let original = "# My rules\nKeep this text.\n<!-- BEGIN KEDVIO MANAGED -->\nUse RTK.\n<!-- END KEDVIO MANAGED -->\n";
    std::fs::write(&agents, original).unwrap();
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    let installed = std::fs::read_to_string(&agents).unwrap();
    assert!(installed.contains("resolve-library-id"));
    assert!(installed.starts_with(original));
    let skill = temp.path().join(".agents/skills/context7-mcp/SKILL.md");
    assert!(skill.is_file());
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    assert_eq!(std::fs::read_to_string(&agents).unwrap(), installed);
    adapter.remove_mcp_entry("context7").unwrap();
    assert_eq!(std::fs::read_to_string(&agents).unwrap(), original);
    assert!(!skill.exists());
}

#[test]
fn upstream_setup_and_external_mcp_entry_are_preserved() {
    let temp = TempDir::new().unwrap();
    let adapter = CodexAdapter::new(temp.path().to_path_buf(), temp.path().join("receipts"));
    let cfg = temp.path().join(".codex/config.toml");
    let agents = temp.path().join(".codex/AGENTS.md");
    let skill = temp.path().join(".agents/skills/context7-mcp/SKILL.md");
    std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    std::fs::create_dir_all(skill.parent().unwrap()).unwrap();
    let config =
        "# custom\n[mcp_servers.context7]\ncommand=\"node\"\nargs=[\"/upstream/index.js\"]\n";
    let rules = "# custom\n<!-- context7 -->\nUse Context7 for libraries.\n<!-- /context7 -->\n";
    std::fs::write(&cfg, config).unwrap();
    std::fs::write(&agents, rules).unwrap();
    std::fs::write(&skill, "my upstream skill").unwrap();
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    assert_eq!(std::fs::read_to_string(&cfg).unwrap(), config);
    assert_eq!(std::fs::read_to_string(&agents).unwrap(), rules);
    assert_eq!(
        std::fs::read_to_string(&skill).unwrap(),
        "my upstream skill"
    );
    adapter.remove_mcp_entry("context7").unwrap();
    assert_eq!(std::fs::read_to_string(&cfg).unwrap(), config);
    assert_eq!(std::fs::read_to_string(&agents).unwrap(), rules);
    assert!(skill.is_file());
}

#[test]
fn customized_managed_skill_is_preserved_on_repeat_setup_and_removal() {
    let temp = TempDir::new().unwrap();
    let adapter = CodexAdapter::new(temp.path().to_path_buf(), temp.path().join("receipts"));
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    let skill = temp.path().join(".agents/skills/context7-mcp/SKILL.md");
    std::fs::write(&skill, "my customized guidance").unwrap();
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    adapter.remove_mcp_entry("context7").unwrap();
    assert_eq!(
        std::fs::read_to_string(skill).unwrap(),
        "my customized guidance"
    );
}

#[test]
fn missing_skill_can_be_repaired_without_rewriting_mcp_or_rtk() {
    let temp = TempDir::new().unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().unwrap();
    let adapter = CodexAdapter::new(temp.path().to_path_buf(), paths.receipts.clone());
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    let config = std::fs::read(temp.path().join(".codex/config.toml")).unwrap();
    let skill = temp.path().join(".agents/skills/context7-mcp/SKILL.md");
    std::fs::remove_file(&skill).unwrap();
    assert!(!adapter.verify_mcp_guidance("context7").unwrap());
    let action = kedvio::health::repair::RepairAction {
        tool_id: "context7".into(),
        component: "codex_guidance".into(),
        description: "restore missing guidance".into(),
    };
    let shell = kedvio::clients::shell::ShellManager::with_targets(vec![]);
    assert_eq!(
        kedvio::health::repair::apply_repairs(&paths, &[action], &[&adapter], &shell).unwrap(),
        1
    );
    assert!(adapter.verify_mcp_guidance("context7").unwrap());
    assert_eq!(
        std::fs::read(temp.path().join(".codex/config.toml")).unwrap(),
        config
    );
}

#[test]
fn invalid_guidance_aborts_before_creating_client_registration() {
    let temp = TempDir::new().unwrap();
    let adapter = CodexAdapter::new(temp.path().to_path_buf(), temp.path().join("receipts"));
    let agents = temp.path().join(".codex/AGENTS.md");
    std::fs::create_dir_all(agents.parent().unwrap()).unwrap();
    let original = "user text\n<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->\n";
    std::fs::write(&agents, original).unwrap();
    assert!(adapter.write_mcp_entry("context7", &entry()).is_err());
    assert_eq!(std::fs::read_to_string(&agents).unwrap(), original);
    assert!(!temp.path().join(".codex/config.toml").exists());
}
