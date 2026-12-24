//! `doctor`, `status` and `repair` must report what the client has, not only Kedvio's receipt.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/ponytail.rs"]
mod native_marketplace;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter};
use kedvio::commands::mcp::McpClientAdapters;
use kedvio::commands::status;
use kedvio::core::paths::KedvioPaths;
use kedvio::health::doctor::{DoctorReport, diagnose};
use kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT;
use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};
use tempfile::TempDir;

const CLAUDE_FILES: &str = ".claude/plugins/cache/ponytail/ponytail/95ba2bafcb1f";
const CODEX_FILES: &str = ".codex/plugins/cache/ponytail/ponytail/1.0.0";

/// A home where both clients have Ponytail on, and a receipt that says so.
fn installed(temp: &TempDir) -> KedvioPaths {
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().unwrap();
    let home = temp.path();
    fs::create_dir_all(home.join(CLAUDE_FILES)).unwrap();
    fs::create_dir_all(home.join(CODEX_FILES)).unwrap();
    write_claude(home, true, "true");
    write_codex(home, "[plugins.\"ponytail@ponytail\"]\nenabled = true\n");
    let change = || ClientChange {
        entry_type: "plugin".into(),
        entry_name: "ponytail".into(),
        entry_content: serde_json::json!({"source_commit": PONYTAIL_SOURCE_COMMIT}),
    };
    Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "ponytail".into(),
        version: "1.0.0".into(),
        checksum: format!("source-git:{PONYTAIL_SOURCE_COMMIT}"),
        installed_at: "2026-12-01T00:00:00Z".into(),
        paths: vec![],
        clients: BTreeMap::from([("claude".into(), change()), ("codex".into(), change())]),
        extra: BTreeMap::from([(
            "source_commit".into(),
            serde_json::json!(PONYTAIL_SOURCE_COMMIT),
        )]),
    }
    .save(&paths.receipts)
    .unwrap();
    paths
}

fn write_claude(home: &Path, listed: bool, enabled: &str) {
    let plugins = if listed {
        serde_json::json!({"ponytail@ponytail": [
            {"scope": "user", "installPath": home.join(CLAUDE_FILES)}
        ]})
    } else {
        serde_json::json!({})
    };
    fs::write(
        home.join(".claude/plugins/installed_plugins.json"),
        serde_json::json!({"version": 2, "plugins": plugins}).to_string(),
    )
    .unwrap();
    fs::write(
        home.join(".claude/settings.json"),
        format!("{{\"enabledPlugins\": {{\"ponytail@ponytail\": {enabled}}}}}"),
    )
    .unwrap();
}

fn write_codex(home: &Path, config: &str) {
    fs::write(home.join(".codex/config.toml"), config).unwrap();
}

fn doctor(temp: &TempDir, paths: &KedvioPaths) -> DoctorReport {
    let claude = ClaudeCodeAdapter::new(temp.path().into(), paths.receipts.clone());
    let codex = CodexAdapter::new(temp.path().into(), paths.receipts.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    let shell = ShellManager::with_targets(vec![temp.path().join(".zshrc")]);
    diagnose(paths, &adapters, &shell).unwrap()
}

/// Doctor's Ponytail verdict: healthy, clients where it is off, and issues as (component, repairable).
fn verdict(report: &DoctorReport) -> (bool, Vec<String>, Vec<(String, bool)>) {
    let tool = report.tools.iter().find(|t| t.id == "ponytail").unwrap();
    let issues = report
        .issues
        .iter()
        .filter(|issue| issue.tool_id == "ponytail")
        .map(|issue| (issue.component.clone(), issue.repairable))
        .collect();
    (tool.healthy, tool.disabled_clients.clone(), issues)
}

fn status_of(temp: &TempDir, paths: &KedvioPaths) -> status::ToolStatusItem {
    let adapters = McpClientAdapters::with_home(temp.path().into(), paths);
    let report = status::report(paths, &adapters).unwrap();
    report
        .tools
        .into_iter()
        .find(|tool| tool.id == "ponytail")
        .unwrap()
}

/// What the desktop app is told about Claude Code and Codex, and whether it may install.
fn app_view(temp: &TempDir, paths: &KedvioPaths) -> (Vec<String>, bool) {
    let snapshot = kedvio::management::tools::snapshot(paths, temp.path()).unwrap();
    let tool = snapshot.tools.iter().find(|t| t.id == "ponytail").unwrap();
    (
        tool.clients.iter().map(|c| c.status.clone()).collect(),
        tool.supported_actions.iter().any(|a| a == "install-tool"),
    )
}

#[test]
fn the_app_is_told_what_each_client_has() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    let seen = |claude: &str, codex: &str| vec![claude.to_string(), codex.to_string()];
    assert_eq!(
        app_view(&temp, &paths),
        (seen("configured", "configured"), false)
    );
    write_claude(temp.path(), false, "true");
    assert_eq!(
        app_view(&temp, &paths),
        (seen("not-configured", "configured"), true)
    );
    write_claude(temp.path(), true, "false");
    assert_eq!(
        app_view(&temp, &paths),
        (seen("not-configured", "configured"), true)
    );
    fs::write(temp.path().join(".codex/config.toml"), "[broken").unwrap();
    assert_eq!(
        app_view(&temp, &paths),
        (seen("not-configured", "unavailable"), true)
    );
}

#[test]
fn a_loaded_plugin_is_healthy() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    assert_eq!(verdict(&doctor(&temp, &paths)), (true, vec![], vec![]));
    let status = status_of(&temp, &paths);
    assert_eq!(status.status, "ok");
    assert_eq!(status.configured_clients, ["claude", "codex"]);
}

#[test]
fn a_plugin_the_client_no_longer_has_is_reported() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    write_claude(temp.path(), false, "true");
    write_codex(temp.path(), "");
    assert_eq!(
        verdict(&doctor(&temp, &paths)),
        (
            false,
            vec![],
            vec![
                ("claude_plugin".into(), true),
                ("codex_plugin".into(), true)
            ]
        )
    );
    let status = status_of(&temp, &paths);
    assert_eq!(status.status, "degraded");
    assert_eq!(status.unregistered_clients, ["claude", "codex"]);
}

#[test]
fn a_listed_plugin_without_its_files_is_reported() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    fs::remove_dir_all(temp.path().join(CLAUDE_FILES)).unwrap();
    fs::remove_dir_all(temp.path().join(CODEX_FILES)).unwrap();
    let (healthy, _, issues) = verdict(&doctor(&temp, &paths));
    assert!(!healthy);
    assert_eq!(issues.len(), 2, "{issues:?}");
}

#[test]
fn a_plugin_switched_off_in_the_client_is_off_not_broken() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    write_claude(temp.path(), true, "false");
    write_codex(
        temp.path(),
        "[plugins.\"ponytail@ponytail\"]\nenabled = false\n",
    );
    assert_eq!(
        verdict(&doctor(&temp, &paths)),
        (true, vec!["claude".into(), "codex".into()], vec![])
    );
    let status = status_of(&temp, &paths);
    assert_eq!(status.status, "disabled");
    assert_eq!(status.disabled_clients, ["claude", "codex"]);
}

#[test]
fn unreadable_plugin_files_are_not_called_healthy_or_repaired() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    fs::write(
        temp.path().join(".claude/plugins/installed_plugins.json"),
        "{broken",
    )
    .unwrap();
    assert_eq!(
        verdict(&doctor(&temp, &paths)),
        (false, vec![], vec![("claude_plugin".into(), false)])
    );
    assert_eq!(status_of(&temp, &paths).unreadable_clients, ["claude"]);
}

#[test]
fn repair_puts_a_removed_plugin_back_through_the_client() {
    let temp = TempDir::new().unwrap();
    let paths = installed(&temp);
    let home = temp.path();
    let template = home.join("template");
    native_marketplace::seed(&template, &paths);
    // The seeded lists name the template's folders; the copies must name this home's.
    for list in ["installed_plugins.json", "known_marketplaces.json"] {
        let list = template.join(".claude/plugins").join(list);
        let text = fs::read_to_string(&list).unwrap();
        let moved = text.replace(template.to_str().unwrap(), home.to_str().unwrap());
        fs::write(&list, moved).unwrap();
    }
    fs::remove_dir_all(home.join(".claude")).unwrap();
    fs::create_dir_all(home.join(".claude")).unwrap();
    let bin = home.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = home.join("claude.log");
    // Stands in for Claude Code: adding the marketplace copies its files, enabling switches it on.
    fs::write(
        bin.join("claude"),
        format!(
            r#"#!/bin/sh
echo "$@" >> "{log}"
case "$2 $3" in
"marketplace add") /bin/cp -R "{template}/.claude/." "{home}/.claude" ;;
"enable ponytail@ponytail") echo '{{"enabledPlugins":{{"ponytail@ponytail":true}}}}' > "{home}/.claude/settings.json" ;;
esac
"#,
            log = log.display(),
            template = template.display(),
            home = home.display()
        ),
    )
    .unwrap();
    fs::set_permissions(bin.join("claude"), fs::Permissions::from_mode(0o755)).unwrap();

    let repair = |confirmation: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(["repair", "--tool", "ponytail"])
            .args(confirmation)
            .env("HOME", home)
            .env("KEDVIO_ROOT", &paths.root)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap()
    };
    let unanswered = repair(&[]);
    assert!(!unanswered.status.success(), "{unanswered:?}");
    assert!(String::from_utf8_lossy(&unanswered.stderr).contains("--yes"));
    assert!(!home.join(".claude/settings.json").exists());

    let output = repair(&["--yes"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("Successfully applied 1 repair(s)."),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let calls = fs::read_to_string(&log).unwrap();
    assert!(
        calls.contains("plugin install ponytail@ponytail"),
        "{calls}"
    );
    assert_eq!(verdict(&doctor(&temp, &paths)), (true, vec![], vec![]));
}
