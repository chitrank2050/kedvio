//! Public management workflows preserve unrelated clients and user changes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kedvio::clients::{CodexAdapter, OpenCodeAdapter};
use kedvio::commands::optimize::{
    enable_codex_with, enable_opencode_with, opencode_optimizer_plugin_addon_for,
};
use kedvio::core::paths::KedvioPaths;
use kedvio::management::{inspect::inspect, models::ConfigurationStatus};

#[test]
fn disable_selected_client_preserves_other_mechanisms() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    enable_codex_with(
        &paths,
        &CodexAdapter::new(home.clone(), paths.receipts.clone()),
    )
    .unwrap();
    let opencode = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    enable_opencode_with(
        &paths,
        &opencode,
        &opencode_optimizer_plugin_addon_for(&paths).unwrap(),
    )
    .unwrap();
    let before = std::fs::read(opencode.plugin_path("kedvio-output-optimizer")).unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["optimize", "disable", "--client", "codex"])
        .env("HOME", &home)
        .env("KEDVIO_ROOT", &paths.root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = inspect(&paths, &home).unwrap();
    assert_eq!(
        report.integrations[1].status,
        ConfigurationStatus::NotConfigured
    );
    assert_eq!(
        report.integrations[2].status,
        ConfigurationStatus::Configured
    );
    assert_eq!(report.integrations[2].enabled, Some(true));
    assert_eq!(
        std::fs::read(opencode.plugin_path("kedvio-output-optimizer")).unwrap(),
        before
    );
}

#[test]
fn scoped_disable_preserves_customized_guidance_and_other_enablement() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    enable_codex_with(
        &paths,
        &CodexAdapter::new(home.clone(), paths.receipts.clone()),
    )
    .unwrap();
    let custom = "before\n<!-- BEGIN KEDVIO MANAGED -->\nuser edited guidance\n<!-- END KEDVIO MANAGED -->\nafter\n";
    std::fs::write(home.join(".codex/AGENTS.md"), custom).unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["optimize", "disable", "--client", "codex"])
        .env("HOME", &home)
        .env("KEDVIO_ROOT", &paths.root)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(
        std::fs::read_to_string(home.join(".codex/AGENTS.md")).unwrap(),
        custom
    );
    assert!(paths.optimizer_enabled.exists());
}

#[test]
fn last_scoped_disable_removes_gate_and_global_disable_remains_available() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    enable_codex_with(
        &paths,
        &CodexAdapter::new(home.clone(), paths.receipts.clone()),
    )
    .unwrap();
    for args in [
        ["optimize", "disable", "--client", "codex"].as_slice(),
        ["optimize", "disable"].as_slice(),
    ] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(args)
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &paths.root)
            .output()
            .unwrap();
        assert!(result.status.success());
        assert!(!paths.optimizer_enabled.exists());
    }
}

#[test]
fn cli_registrations_bind_the_selected_engine_and_custom_root() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let root = temp.path().join("state with 'quote'");
    let binary = env!("CARGO_BIN_EXE_kedvio");
    for client in ["claude", "opencode"] {
        let result = std::process::Command::new(binary)
            .args(["optimize", "enable", "--client", client])
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let settings: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join(".claude/settings.json")).unwrap())
            .unwrap();
    let command = settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.starts_with("env KEDVIO_ROOT="));
    assert!(command.contains(binary));
    use std::io::Write;
    use std::process::Stdio;
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", command])
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin")
        .env("KEDVIO_ROOT", temp.path().join("wrong-root"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let payload=serde_json::to_vec(&serde_json::json!({"tool_name":"Bash","tool_response":{"stdout":"warning: repeated synthetic line\n".repeat(500),"stderr":"","interrupted":false}})).unwrap();
    child.stdin.take().unwrap().write_all(&payload).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(!output.stdout.is_empty());
    assert!(
        std::fs::read_dir(root.join("artifacts"))
            .unwrap()
            .next()
            .is_some()
    );
    assert!(!temp.path().join("wrong-root").exists());
    let plugin =
        std::fs::read_to_string(home.join(".config/opencode/plugins/kedvio-output-optimizer.js"))
            .unwrap();
    assert!(plugin.contains(&format!(
        "const KEDVIO_MANAGED_ROOT = {};",
        serde_json::to_string(&root).unwrap()
    )));
    assert!(plugin.contains(&format!(
        "const KEDVIO_MANAGED_BIN = {};",
        serde_json::to_string(binary).unwrap()
    )));
}

#[test]
fn codex_optimizer_adopts_legacy_guidance_once_and_keeps_user_text() {
    use kedvio::clients::ClientAdapter;
    use kedvio::commands::optimize::CODEX_OPTIMIZER_INSTRUCTIONS;

    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let adapter = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let file = home.join(".codex/AGENTS.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "# Local guidance\n\nKeep my notes.\n").unwrap();
    adapter
        .write_tool_instructions("rtk", "RTK fixture")
        .unwrap();
    adapter
        .write_tool_instructions("markitdown", "MarkItDown fixture")
        .unwrap();
    let without_optimizer = std::fs::read_to_string(&file).unwrap();
    // Older releases wrote the optimizer guidance loose in the managed block.
    std::fs::write(&file, "# Local guidance\n\nKeep my notes.\n").unwrap();
    adapter
        .write_managed_instructions(CODEX_OPTIMIZER_INSTRUCTIONS)
        .unwrap();
    adapter
        .write_tool_instructions("rtk", "RTK fixture")
        .unwrap();
    adapter
        .write_tool_instructions("markitdown", "MarkItDown fixture")
        .unwrap();

    let run = |action| {
        std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(["optimize", action, "--client", "codex"])
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &paths.root)
            .output()
            .unwrap()
    };
    assert_eq!(
        inspect(&paths, &home).unwrap().integrations[1].status,
        ConfigurationStatus::Configured
    );
    let enabled = run("enable");
    assert!(enabled.status.success(), "{:?}", enabled);
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.contains("BEGIN KEDVIO TOOL optimizer"));
    assert_eq!(after.matches(CODEX_OPTIMIZER_INSTRUCTIONS).count(), 1);
    assert!(after.contains("RTK fixture") && after.contains("MarkItDown fixture"));
    assert!(run("enable").status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), after);

    let customized = after.replace(
        &format!("<!-- BEGIN KEDVIO TOOL optimizer -->\n{CODEX_OPTIMIZER_INSTRUCTIONS}"),
        "<!-- BEGIN KEDVIO TOOL optimizer -->\nMy custom optimizer guidance",
    );
    assert_ne!(customized, after);
    std::fs::write(&file, &customized).unwrap();
    assert!(!run("disable").status.success());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), customized);

    std::fs::write(&file, &after).unwrap();
    let disabled = run("disable");
    assert!(disabled.status.success(), "{:?}", disabled);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), without_optimizer);
}
