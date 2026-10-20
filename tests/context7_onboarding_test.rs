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

fn clients(home: &std::path::Path, receipts: &std::path::Path) -> Vec<Box<dyn ClientAdapter>> {
    vec![
        Box::new(kedvio::clients::ClaudeCodeAdapter::new(
            home.into(),
            receipts.into(),
        )),
        Box::new(CodexAdapter::new(home.into(), receipts.into())),
        Box::new(kedvio::clients::OpenCodeAdapter::new(
            home.into(),
            receipts.into(),
        )),
    ]
}

#[test]
fn client_guidance_is_independent_and_repairable_without_changing_mcp() {
    let temp = TempDir::new().unwrap();
    let receipts = temp.path().join("receipts");
    let adapters = clients(temp.path(), &receipts);
    let locations = [
        (".claude/CLAUDE.md", ".claude/skills/context7-mcp/SKILL.md"),
        (".codex/AGENTS.md", ".agents/skills/context7-mcp/SKILL.md"),
        (
            ".config/opencode/AGENTS.md",
            ".config/opencode/skills/context7-mcp/SKILL.md",
        ),
    ];
    let original =
        "# Personal rules\n<!-- BEGIN KEDVIO MANAGED -->\nKeep RTK.\n<!-- END KEDVIO MANAGED -->\n";
    for (adapter, (instructions, skill)) in adapters.iter().zip(locations) {
        let instructions = temp.path().join(instructions);
        std::fs::create_dir_all(instructions.parent().unwrap()).unwrap();
        std::fs::write(&instructions, original).unwrap();
        adapter.write_mcp_entry("context7", &entry()).unwrap();
        let installed = std::fs::read_to_string(&instructions).unwrap();
        adapter.write_mcp_entry("context7", &entry()).unwrap();
        assert_eq!(std::fs::read_to_string(&instructions).unwrap(), installed);
        assert!(adapter.verify_mcp_guidance("context7").unwrap());
        let skill = temp.path().join(skill);
        std::fs::remove_file(&skill).unwrap();
        assert!(!adapter.verify_mcp_guidance("context7").unwrap());
        adapter.sync_mcp_guidance("context7").unwrap();
        assert!(skill.is_file());
        assert_eq!(adapter.read_mcp_entry("context7").unwrap(), Some(entry()));
    }
    adapters[0].remove_mcp_entry("context7").unwrap();
    assert_eq!(
        std::fs::read_to_string(temp.path().join(locations[0].0)).unwrap(),
        original
    );
    for adapter in &adapters[1..] {
        assert!(adapter.verify_mcp_guidance("context7").unwrap());
    }
}

#[test]
fn all_clients_preserve_upstream_rules_skills_and_customized_entries() {
    let temp = TempDir::new().unwrap();
    for (adapter, (instructions, skill)) in clients(temp.path(), &temp.path().join("receipts"))
        .iter()
        .zip([
            (".claude/CLAUDE.md", ".claude/skills/context7-mcp/SKILL.md"),
            (".codex/AGENTS.md", ".agents/skills/context7-mcp/SKILL.md"),
            (
                ".config/opencode/AGENTS.md",
                ".config/opencode/skills/context7-mcp/SKILL.md",
            ),
        ])
    {
        let instructions = temp.path().join(instructions);
        let skill = temp.path().join(skill);
        std::fs::create_dir_all(skill.parent().unwrap()).unwrap();
        std::fs::create_dir_all(instructions.parent().unwrap()).unwrap();
        let rules = "<!-- context7 -->\nMy upstream guidance\n<!-- /context7 -->\n";
        std::fs::write(&instructions, rules).unwrap();
        std::fs::write(&skill, "custom skill").unwrap();
        let mut custom = entry();
        custom.command = "user-node".into();
        adapter.write_mcp_entry("context7", &custom).unwrap();
        // Drop ownership to model externally configured entries.
        std::fs::remove_file(temp.path().join(format!(
            "receipts/{}_context7.json",
            if adapter.id() == "claude" {
                "claude_code"
            } else {
                adapter.id()
            }
        )))
        .unwrap();
        adapter.write_mcp_entry("context7", &entry()).unwrap();
        adapter.remove_mcp_entry("context7").unwrap();
        assert_eq!(adapter.read_mcp_entry("context7").unwrap(), Some(custom));
        assert_eq!(std::fs::read_to_string(instructions).unwrap(), rules);
        assert_eq!(std::fs::read_to_string(skill).unwrap(), "custom skill");
    }
}

#[test]
fn malformed_markers_abort_before_mcp_registration_for_each_client() {
    let temp = TempDir::new().unwrap();
    for (adapter, instructions) in clients(temp.path(), &temp.path().join("receipts"))
        .iter()
        .zip([
            ".claude/CLAUDE.md",
            ".codex/AGENTS.md",
            ".config/opencode/AGENTS.md",
        ])
    {
        let instructions = temp.path().join(instructions);
        std::fs::create_dir_all(instructions.parent().unwrap()).unwrap();
        let original = "<!-- BEGIN KEDVIO CONTEXT7 GUIDANCE -->\nunfinished";
        std::fs::write(&instructions, original).unwrap();
        assert!(adapter.write_mcp_entry("context7", &entry()).is_err());
        assert!(adapter.read_mcp_entry("context7").unwrap().is_none());
        assert_eq!(std::fs::read_to_string(instructions).unwrap(), original);
    }
}

#[test]
fn failed_guidance_upgrade_preserves_disabled_opencode_registration() {
    use sha2::{Digest, Sha256};
    let temp = TempDir::new().unwrap();
    let receipts = temp.path().join("receipts");
    let adapter = kedvio::clients::OpenCodeAdapter::new(temp.path().into(), receipts.clone());
    adapter.write_mcp_entry("context7", &entry()).unwrap();
    adapter.set_mcp_enabled("context7", false).unwrap();
    let skill = temp
        .path()
        .join(".config/opencode/skills/context7-mcp/SKILL.md");
    let old_skill = "previous receipt-owned skill";
    std::fs::write(&skill, old_skill).unwrap();
    let receipt = receipts.join("opencode_context7_guidance.json");
    let mut owned: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
    owned["skill_hash"] = hex::encode(Sha256::digest(old_skill.as_bytes())).into();
    std::fs::write(&receipt, serde_json::to_vec(&owned).unwrap()).unwrap();
    // Force a late guidance failure after configuration was written.
    std::fs::create_dir_all(receipts.join("opencode_backups/context7_skill.md.bak")).unwrap();
    let mut replacement = entry();
    replacement.args.push("--new-launcher".into());
    assert!(adapter.write_mcp_entry("context7", &replacement).is_err());
    assert_eq!(adapter.read_mcp_entry("context7").unwrap(), Some(entry()));
    assert_eq!(adapter.is_mcp_enabled("context7").unwrap(), Some(false));
    assert_eq!(std::fs::read_to_string(skill).unwrap(), old_skill);
    adapter.verify_mcp_entry("context7").unwrap();
}
