//! Public inspection contracts for the CLI and optional native companion.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kedvio::core::paths::KedvioPaths;
use kedvio::management::inspect::inspect;

#[test]
fn inspection_is_read_only_and_has_no_fabricated_activity() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    std::fs::create_dir(&home).unwrap();
    let report = inspect(&KedvioPaths::from_root(root.clone()), &home).unwrap();
    assert_eq!(report.schema, 1);
    assert!(!root.exists());
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
    assert_eq!(report.integrations.len(), 3);
    let json = serde_json::to_value(report).unwrap();
    for item in json["integrations"].as_array().unwrap() {
        assert!(item["activity"].is_null());
        assert_eq!(item["status"], "not_configured");
    }
    assert_eq!(json["consent"]["ordinary"], "not_enabled");
}

#[test]
fn verified_guidance_is_independent_of_consent_and_drift_does_not_leak_content() {
    use kedvio::clients::CodexAdapter;
    use kedvio::commands::optimize::enable_codex_with;
    use kedvio::management::models::ConfigurationStatus;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    enable_codex_with(
        &paths,
        &CodexAdapter::new(home.clone(), paths.receipts.clone()),
    )
    .unwrap();
    let report = inspect(&paths, &home).unwrap();
    let codex = report
        .integrations
        .iter()
        .find(|i| i.client == "codex")
        .unwrap();
    assert_eq!(codex.status, ConfigurationStatus::Configured);
    assert_eq!(report.consent.ordinary, "not_enabled");
    assert!(codex.activity.is_none());
    std::fs::write(
        home.join(".codex/AGENTS.md"),
        "<!-- BEGIN KEDVIO MANAGED -->\nprivate-fixture-secret\n<!-- END KEDVIO MANAGED -->",
    )
    .unwrap();
    let report = inspect(&paths, &home).unwrap();
    assert_eq!(report.integrations[1].status, ConfigurationStatus::Drifted);
    assert!(
        !serde_json::to_string(&report)
            .unwrap()
            .contains("private-fixture-secret")
    );
}

#[test]
fn receipt_without_registration_is_drifted_and_errors_are_independent() {
    use kedvio::clients::{ClaudeCodeAdapter, OpenCodeAdapter};
    use kedvio::commands::optimize::{
        enable_opencode_with, enable_with, opencode_optimizer_plugin_addon_for,
        optimizer_hook_spec_for,
    };
    use kedvio::management::models::ConfigurationStatus;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let hook = optimizer_hook_spec_for(&paths).unwrap();
    enable_with(
        &paths,
        &ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone()),
        &hook,
    )
    .unwrap();
    enable_opencode_with(
        &paths,
        &OpenCodeAdapter::new(home.clone(), paths.receipts.clone()),
        &opencode_optimizer_plugin_addon_for(&paths).unwrap(),
    )
    .unwrap();
    let report = inspect(&paths, &home).unwrap();
    assert_eq!(
        report.integrations[0].status,
        ConfigurationStatus::Configured
    );
    assert_eq!(
        report.integrations[2].status,
        ConfigurationStatus::Configured
    );
    std::fs::write(
        home.join(".claude/settings.json"),
        "{bad synthetic secret-fixture}",
    )
    .unwrap();
    let report = inspect(&paths, &home).unwrap();
    assert_eq!(
        report.integrations[0].status,
        ConfigurationStatus::Unavailable
    );
    assert_eq!(
        report.integrations[2].status,
        ConfigurationStatus::Configured
    );
    assert!(
        !serde_json::to_string(&report)
            .unwrap()
            .contains("secret-fixture")
    );
    std::fs::remove_file(home.join(".claude/settings.json")).unwrap();
    std::fs::remove_file(home.join(".config/opencode/plugins/kedvio-output-optimizer.js")).unwrap();
    let report = inspect(&paths, &home).unwrap();
    assert_eq!(report.integrations[0].status, ConfigurationStatus::Drifted);
    assert_eq!(report.integrations[2].status, ConfigurationStatus::Drifted);
}

#[test]
fn inspection_cli_and_consent_preserve_independent_unknown_states() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(paths.root.join("transcripts-claude")).unwrap();
    std::fs::write(paths.metrics.with_extension("enabled"), "enabled\n").unwrap();
    std::fs::write(
        paths.root.join("transcripts-claude/snapshot.json"),
        r#"{"schema":999,"enabled":true}"#,
    )
    .unwrap();
    let report = inspect(&paths, &home).unwrap();
    assert_eq!(report.consent.ordinary, "enabled");
    assert_eq!(report.consent.claude, "unavailable");
    assert_eq!(report.consent.codex, "not_enabled");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["inspect", "--json"])
        .env("HOME", &home)
        .env("KEDVIO_ROOT", &paths.root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema"], 1);
    assert_eq!(report["root"], paths.root.to_string_lossy().as_ref());
    assert_eq!(
        report["management_schema"],
        if cfg!(unix) {
            serde_json::json!(1)
        } else {
            serde_json::Value::Null
        }
    );
    assert_eq!(report["consent"]["ordinary"], "enabled");
}

#[cfg(unix)]
#[test]
fn linked_or_oversized_configuration_is_unavailable_not_read() {
    use kedvio::management::models::ConfigurationStatus;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let foreign = temp.path().join("foreign");
    std::fs::create_dir(&foreign).unwrap();
    std::fs::write(foreign.join("AGENTS.md"), "private fixture").unwrap();
    std::os::unix::fs::symlink(&foreign, home.join(".codex")).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    assert_eq!(
        inspect(&paths, &home).unwrap().integrations[1].status,
        ConfigurationStatus::Unavailable
    );
    std::fs::remove_file(home.join(".codex")).unwrap();
    std::fs::create_dir(home.join(".codex")).unwrap();
    let f = std::fs::File::create(home.join(".codex/AGENTS.md")).unwrap();
    f.set_len(2 * 1024 * 1024 + 1).unwrap();
    assert_eq!(
        inspect(&paths, &home).unwrap().integrations[1].status,
        ConfigurationStatus::Unavailable
    );
    assert!(!paths.root.exists());
}

#[test]
fn human_optimizer_status_does_not_claim_activity_from_receipt_presence() {
    let temp = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["optimize", "status"])
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Configuration is not proof of activity"));
    assert!(!text.contains("inactive"));
    assert!(!temp.path().join("state").exists());
}

#[test]
fn fresh_cli_inspection_creates_no_state_directories() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("absent-state");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["inspect", "--json"])
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", &root)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!root.exists());
}
