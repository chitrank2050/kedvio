//! Passive tool reports preserve client files and do not create state.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[path = "support/ponytail.rs"]
mod native_marketplace;
use std::{fs, process::Command};

#[test]
fn tools_query_is_passive() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir(&home).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", &home)
        .env("CODEX_HOME", home.join(".codex"))
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("KEDVIO_ROOT", &root)
        .args(["manage", "query", "--kind", "tools", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schema"], 1);
    assert_eq!(value["kind"], "tools");
    assert_eq!(value["root"], root.to_str().unwrap());
    assert_eq!(value["data"]["tools"].as_array().unwrap().len(), 6);
    assert!(!root.exists());
    assert_eq!(fs::read_dir(home).unwrap().count(), 0);
}

#[test]
fn tool_removal_requires_owned_receipt() {
    use kedvio::{
        core::paths::KedvioPaths,
        management::plan::{self, ManagedClient, ManagementRequest},
    };
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let result = plan::plan(
        &paths,
        &home,
        ManagementRequest::RemoveTool {
            tool_id: "context7".into(),
            clients: vec![ManagedClient::Codex],
            client_executable: None,
        },
    );
    assert!(result.is_err());
    assert!(!home.join(".codex/config.toml").exists());
}

fn owned_context7() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    kedvio::core::paths::KedvioPaths,
) {
    use kedvio::{
        catalog::schema::McpEntry,
        clients::{ClientAdapter, CodexAdapter},
        core::paths::KedvioPaths,
        state::receipt::{ClientChange, Receipt},
    };
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let version = paths.tools.join("context7/versions/4.9.15");
    fs::create_dir_all(&version).unwrap();
    fs::write(version.join("fixture"), "owned bytes").unwrap();
    std::os::unix::fs::symlink(&version, paths.tools.join("context7/current")).unwrap();
    let adapter = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let entry = McpEntry {
        command: "/fixture/node".into(),
        args: vec![
            paths
                .tools
                .join("context7/current/main.js")
                .display()
                .to_string(),
        ],
        base_args: vec![],
        env: Default::default(),
        env_var: None,
    };
    adapter.write_mcp_entry("context7", &entry).unwrap();
    let receipt = Receipt {
        schema_version: 1,
        tool: "context7".into(),
        version: "4.9.15".into(),
        checksum: "fixture".into(),
        installed_at: "2026-11-10T00:00:00Z".into(),
        paths: vec![paths.tools.join("context7")],
        clients: [(
            "codex".into(),
            ClientChange {
                entry_type: "mcp".into(),
                entry_name: "context7".into(),
                entry_content: serde_json::to_value(entry).unwrap(),
            },
        )]
        .into(),
        extra: Default::default(),
    };
    receipt.save(&paths.receipts).unwrap();

    (temp, home, paths)
}

fn removal() -> kedvio::management::plan::ManagementRequest {
    use kedvio::management::plan::{ManagedClient, ManagementRequest};
    ManagementRequest::RemoveTool {
        tool_id: "context7".into(),
        clients: vec![ManagedClient::Codex],
        client_executable: None,
    }
}

#[test]
fn tool_removal_preserves_manual_entries_and_measurements() {
    use kedvio::{
        clients::{ClientAdapter, CodexAdapter},
        management::{apply, plan},
    };
    let (_temp, home, paths) = owned_context7();
    let adapter = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let manual = kedvio::catalog::schema::McpEntry {
        command: "/manual/server".into(),
        args: vec![],
        base_args: vec![],
        env: Default::default(),
        env_var: None,
    };
    adapter.write_mcp_entry("manual-server", &manual).unwrap();
    fs::write(&paths.metrics, b"preserve measurements").unwrap();
    let preview = plan::plan(&paths, &home, removal()).unwrap();
    let result = apply::apply(&paths, &home, &preview.id).unwrap();
    assert_eq!(result.status, "completed");
    assert!(adapter.read_mcp_entry("context7").unwrap().is_none());
    assert_eq!(
        adapter.read_mcp_entry("manual-server").unwrap(),
        Some(manual)
    );
    assert_eq!(fs::read(&paths.metrics).unwrap(), b"preserve measurements");
    assert!(!paths.tools.join("context7").exists());
    assert_eq!(
        fs::read(paths.backups.join(format!(
            "tool-removal-{}/context7/versions/4.9.15/fixture",
            preview.id
        )))
        .unwrap(),
        b"owned bytes"
    );
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "completed"
    );
}

#[test]
fn tool_operation_detects_config_race_and_cancel_preserves_configuration() {
    use kedvio::management::{apply, plan};
    let (_temp, home, paths) = owned_context7();
    let preview = plan::plan(&paths, &home, removal()).unwrap();
    let config = home.join(".codex/config.toml");
    let mut changed = fs::read(&config).unwrap();
    changed.extend_from_slice(b"\n# external edit\n");
    fs::write(&config, &changed).unwrap();
    assert!(apply::apply(&paths, &home, &preview.id).is_err());
    assert_eq!(fs::read(&config).unwrap(), changed);
    let preview = plan::plan(&paths, &home, removal()).unwrap();
    assert_eq!(
        apply::cancel(&paths, &home, &preview.id).unwrap().status,
        "cancelled"
    );
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "cancelled"
    );
    assert_eq!(fs::read(&config).unwrap(), changed);
}

#[test]
fn rollback_requires_retained_owned_version_and_pins_the_target() {
    use kedvio::management::{
        apply,
        plan::{self, ManagedClient, ManagementRequest},
    };
    let (_temp, home, paths) = owned_context7();
    let request = ManagementRequest::RollbackTool {
        tool_id: "context7".into(),
        clients: vec![ManagedClient::Codex],
        client_executable: None,
    };
    assert!(plan::plan(&paths, &home, request.clone()).is_err());
    fs::create_dir(paths.tools.join("context7/versions/4.9.16")).unwrap();
    let mut newer =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    newer.version = "4.9.16".into();
    newer.save(&paths.receipts).unwrap();
    assert!(plan::plan(&paths, &home, request.clone()).is_err());
    let previous = paths.tools.join("context7/versions/4.0.5");
    fs::create_dir(&previous).unwrap();
    let mut receipt =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    receipt.version = "4.0.5".into();
    receipt.save(&paths.receipts).unwrap();
    let preview = plan::plan(&paths, &home, request.clone()).unwrap();
    assert!(
        preview
            .effects
            .iter()
            .any(|effect| effect.change.contains("4.0.5"))
    );
    fs::create_dir(paths.tools.join("context7/versions/unowned")).unwrap();
    assert!(apply::apply(&paths, &home, &preview.id).is_err());
    fs::remove_dir(paths.tools.join("context7/versions/unowned")).unwrap();
    let preview = plan::plan(&paths, &home, request).unwrap();
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "completed"
    );
    assert_eq!(
        fs::read_link(paths.tools.join("context7/current")).unwrap(),
        previous
    );
}

#[test]
fn malformed_or_linked_configuration_is_unavailable_without_reading_it() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    let secret = temp.path().join("unrelated");
    fs::write(
        &secret,
        r#"{"mcpServers":{"context7":{"command":"DO_NOT_INCLUDE_THIS","args":[]}}}"#,
    )
    .unwrap();
    std::os::unix::fs::symlink(&secret, home.join(".claude.json")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", &home)
        .env_remove("CODEX_HOME")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .args(["manage", "query", "--kind", "tools", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let context7 = value["data"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["id"] == "context7")
        .unwrap();
    assert_eq!(context7["clients"][0]["status"], "unavailable");
    assert!(
        !String::from_utf8(output.stdout)
            .unwrap()
            .contains("DO_NOT_INCLUDE_THIS")
    );
}

#[test]
fn removing_one_client_keeps_a_shared_installation_and_other_client() {
    use kedvio::{
        clients::{ClientAdapter, CodexAdapter, OpenCodeAdapter},
        management::{apply, plan},
    };
    let (_temp, home, paths) = owned_context7();
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    let entry = codex.read_mcp_entry("context7").unwrap().unwrap();
    opencode.write_mcp_entry("context7", &entry).unwrap();
    let mut receipt =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    receipt
        .clients
        .insert("opencode".into(), receipt.clients["codex"].clone());
    receipt.save(&paths.receipts).unwrap();
    let before = fs::read(home.join(".config/opencode/opencode.json")).unwrap();
    let preview = plan::plan(&paths, &home, removal()).unwrap();
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "completed"
    );
    assert_eq!(
        fs::read(home.join(".config/opencode/opencode.json")).unwrap(),
        before
    );
    assert!(paths.tools.join("context7/current").exists());
    assert!(codex.read_mcp_entry("context7").unwrap().is_none());
    assert!(opencode.read_mcp_entry("context7").unwrap().is_some());
    let receipt =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    assert_eq!(
        receipt.clients.keys().cloned().collect::<Vec<_>>(),
        ["opencode"]
    );
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn tool_update_is_pinned_at_review_and_cancel_does_not_download() {
    use kedvio::management::{
        apply,
        plan::{self, ManagedClient, ManagementRequest},
    };
    let (_temp, home, paths) = owned_context7();
    let old = paths.tools.join("context7/versions/4.0.5");
    fs::create_dir(&old).unwrap();
    let mut receipt =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    receipt.version = "4.0.5".into();
    receipt.save(&paths.receipts).unwrap();
    fs::remove_file(paths.tools.join("context7/current")).unwrap();
    std::os::unix::fs::symlink(&old, paths.tools.join("context7/current")).unwrap();
    let preview = plan::plan(
        &paths,
        &home,
        ManagementRequest::UpdateTool {
            tool_id: "context7".into(),
            clients: vec![ManagedClient::Codex],
            client_executable: None,
        },
    )
    .unwrap();
    assert!(
        preview
            .effects
            .iter()
            .any(|effect| effect.change.contains("4.9.15") && effect.network)
    );
    apply::cancel(&paths, &home, &preview.id).unwrap();
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "cancelled"
    );
    assert_eq!(
        fs::read_link(paths.tools.join("context7/current")).unwrap(),
        old
    );
    assert!(!paths.runtimes.exists());
}

#[test]
fn bulk_removal_is_explicit_and_preserves_data() {
    use kedvio::management::{
        apply,
        plan::{self, ManagedClient, ManagementRequest},
    };
    let (_temp, home, paths) = owned_context7();
    fs::write(&paths.metrics, b"independent consent and measurements").unwrap();
    assert!(
        plan::plan(
            &paths,
            &home,
            ManagementRequest::RemoveAllManaged { clients: vec![] }
        )
        .is_err()
    );
    let preview = plan::plan(
        &paths,
        &home,
        ManagementRequest::RemoveAllManaged {
            clients: vec![ManagedClient::Codex],
        },
    )
    .unwrap();
    assert!(preview.effects[0].change.contains("Keep the CLI"));
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "completed"
    );
    assert_eq!(
        fs::read(&paths.metrics).unwrap(),
        b"independent consent and measurements"
    );
    assert!(!paths.tools.join("context7").exists());
}

#[test]
fn partial_plugin_operation_retains_receipt_and_uses_only_selected_client() {
    use kedvio::{
        core::paths::KedvioPaths,
        management::{
            apply,
            plan::{self, ManagedClient, ManagementRequest},
        },
        state::receipt::{ClientChange, Receipt},
    };
    use std::os::unix::fs::PermissionsExt;
    for success in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        fs::create_dir(&home).unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        let script = temp.path().join("selected-client");
        let log = temp.path().join("invocations");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$HOME\" \"$@\" >> '{}'\nexit {}\n",
                log.display(),
                if success { 0 } else { 77 }
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        Receipt {
            schema_version: 1,
            tool: "ponytail".into(),
            version: "1.0.0".into(),
            checksum: "client-owned".into(),
            installed_at: "2026-11-10T00:00:00Z".into(),
            paths: vec![],
            clients: [(
                "codex".into(),
                ClientChange {
                    entry_type: "plugin".into(),
                    entry_name: "ponytail".into(),
                    entry_content: serde_json::json!({"marketplace_name":"ponytail"}),
                },
            )]
            .into(),
            extra: Default::default(),
        }
        .save(&paths.receipts)
        .unwrap();
        let snapshot = kedvio::management::tools::snapshot(&paths, &home).unwrap();
        let plugin = snapshot
            .tools
            .iter()
            .find(|tool| tool.id == "ponytail")
            .unwrap();
        assert!(plugin.current_version.is_none());
        assert!(plugin.retained_versions.is_empty());
        assert!(
            !plugin
                .supported_actions
                .iter()
                .any(|action| action == "update-tool")
        );
        let preview = plan::plan(
            &paths,
            &home,
            ManagementRequest::RemoveTool {
                tool_id: "ponytail".into(),
                clients: vec![ManagedClient::Codex],
                client_executable: Some(script),
            },
        )
        .unwrap();
        let result = apply::apply(&paths, &home, &preview.id).unwrap();
        let invocation = fs::read_to_string(&log).unwrap();
        assert_eq!(
            invocation.lines().next(),
            home.canonicalize().unwrap().to_str()
        );
        assert!(invocation.contains("plugin\nremove\nponytail@ponytail\n"));
        assert!(!invocation.contains("marketplace"));
        assert_eq!(result.status, if success { "completed" } else { "partial" });
        assert_eq!(
            Receipt::load(&paths.receipts, "ponytail", "1.0.0").is_ok(),
            !success
        );
    }
}

#[test]
fn retained_receipts_preserve_legacy_shared_client_ownership() {
    use kedvio::{
        clients::{ClientAdapter, CodexAdapter, OpenCodeAdapter},
        management::{
            apply,
            plan::{self, ManagedClient, ManagementRequest},
        },
    };
    let (_temp, home, paths) = owned_context7();
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    let entry = codex.read_mcp_entry("context7").unwrap().unwrap();
    opencode.write_mcp_entry("context7", &entry).unwrap();
    fs::create_dir(paths.tools.join("context7/versions/4.0.5")).unwrap();
    let mut older =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    older.version = "4.0.5".into();
    let older_change = older.clients.remove("codex").unwrap();
    older.clients.insert("opencode".into(), older_change);
    older.save(&paths.receipts).unwrap();
    let tools = kedvio::management::tools::snapshot(&paths, &home).unwrap();
    let tool = tools
        .tools
        .iter()
        .find(|tool| tool.id == "context7")
        .unwrap();
    assert_eq!(
        tool.clients
            .iter()
            .find(|client| client.client == "opencode")
            .unwrap()
            .status,
        "configured"
    );
    assert!(
        plan::plan(
            &paths,
            &home,
            ManagementRequest::RollbackTool {
                tool_id: "context7".into(),
                clients: vec![ManagedClient::Codex],
                client_executable: None
            }
        )
        .is_err()
    );
    let preview = plan::plan(
        &paths,
        &home,
        ManagementRequest::RemoveTool {
            tool_id: "context7".into(),
            clients: vec![ManagedClient::Opencode],
            client_executable: None,
        },
    )
    .unwrap();
    assert_eq!(
        apply::apply(&paths, &home, &preview.id).unwrap().status,
        "completed"
    );
    assert!(codex.read_mcp_entry("context7").unwrap().is_some());
    assert!(opencode.read_mcp_entry("context7").unwrap().is_none());
    assert!(paths.tools.join("context7/current").exists());
}

#[test]
fn tool_cli_lifecycle_uses_reviewed_ids() {
    let (_temp, home, paths) = owned_context7();
    let executable = std::env::var_os("KEDVIO_TEST_CLI")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_kedvio").into());
    let run = |args: &[&str]| {
        let output = Command::new(&executable)
            .env("HOME", &home)
            .env("CODEX_HOME", home.join(".codex"))
            .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
            .env("KEDVIO_ROOT", &paths.root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let preview = run(&[
        "manage",
        "plan",
        "--action",
        "remove-tool",
        "--tool-id",
        "context7",
        "--managed-client",
        "codex",
        "--json",
    ]);
    assert_eq!(preview["request"]["tool_id"], "context7");
    let id = preview["id"].as_str().unwrap();
    assert!(home.join(".codex/config.toml").exists());
    assert_eq!(
        run(&["manage", "apply", "--id", id, "--json"])["status"],
        "completed"
    );
    assert_eq!(
        run(&["manage", "apply", "--id", id, "--json"])["status"],
        "completed"
    );
    assert!(!paths.tools.join("context7").exists());
}

#[test]
fn selected_native_tool_install_uses_only_the_reviewed_client_command() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = tempfile::tempdir().unwrap();
    let home = temporary.path().join("home");
    fs::create_dir(&home).unwrap();
    let root = temporary.path().join("state");
    native_marketplace::seed(
        &home,
        &kedvio::core::paths::KedvioPaths::from_root(root.clone()),
    );
    let script = temporary.path().join("client");
    let log = temporary.path().join("calls");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$HOME\" \"$@\" >> '{}'\nif [ \"$2\" = marketplace ] && [ \"$3\" = list ]; then\n echo '{{\"marketplaces\":[{{\"name\":\"ponytail\",\"root\":\"{}/.codex/.tmp/marketplaces/ponytail\",\"marketplaceSource\":{{\"sourceType\":\"git\",\"source\":\"https://github.com/DietrichGebert/ponytail.git\"}}}}]}}'\nfi\nif [ \"$2\" = list ]; then\n echo '{{\"installed\":[{{\"pluginId\":\"ponytail@ponytail\",\"version\":\"local\",\"installed\":true,\"enabled\":true}}]}}'\nfi\n",
            log.display(), home.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let executable = std::env::var_os("KEDVIO_TEST_CLI")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_kedvio").into());
    let run = |args: &[&str]| {
        let output = Command::new(&executable)
            .env("HOME", &home)
            .env("CODEX_HOME", home.join(".codex"))
            .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
            .env("KEDVIO_ROOT", &root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let preview = run(&[
        "manage",
        "plan",
        "--action",
        "install-tool",
        "--tool-id",
        "ponytail",
        "--managed-client",
        "codex",
        "--client-executable",
        script.to_str().unwrap(),
        "--json",
    ]);
    assert!(!log.exists());
    assert_eq!(
        run(&[
            "manage",
            "apply",
            "--id",
            preview["id"].as_str().unwrap(),
            "--json"
        ])["status"],
        "completed"
    );
    let invocations = fs::read_to_string(log).unwrap();
    assert!(invocations.contains("plugin\nadd\nponytail@ponytail\n"));
    let receipt =
        kedvio::state::receipt::Receipt::load(&root.join("receipts"), "ponytail", "1.0.0").unwrap();
    assert_eq!(
        receipt.clients.keys().cloned().collect::<Vec<_>>(),
        ["codex"]
    );
    assert!(!home.join(".claude.json").exists());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn completed_client_setup_still_reconciles_context7_guidance() {
    use kedvio::clients::{ClientAdapter, CodexAdapter};
    let (_temporary, home, paths) = owned_context7();
    let base =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    for entry in kedvio::catalog::load_catalog().unwrap().tools.values() {
        if entry.id == "context7" {
            continue;
        }
        let mut receipt = base.clone();
        receipt.tool = entry.id.clone();
        receipt.version = entry.version.clone();
        receipt.paths.clear();
        receipt.extra.insert(
            "source_commit".into(),
            serde_json::json!(kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT),
        );
        if entry.id == "ponytail" {
            for change in receipt.clients.values_mut() {
                change.entry_content["source_commit"] =
                    serde_json::json!(kedvio::integrations::ponytail::PONYTAIL_SOURCE_COMMIT);
            }
        }
        receipt.save(&paths.receipts).unwrap();
    }
    let program = paths
        .tools
        .join("context7/versions/4.9.15")
        .join(kedvio::integrations::context7::CONTEXT7_ENTRYPOINT_REL);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(program, "").unwrap();
    let adapter = CodexAdapter::new(home.clone(), paths.receipts.clone());
    fs::remove_file(home.join(".agents/skills/context7-mcp/SKILL.md")).unwrap();
    assert!(!adapter.verify_mcp_guidance("context7").unwrap());
    let executable = std::env::var_os("KEDVIO_TEST_CLI")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_kedvio").into());
    let run = |args: &[&str]| {
        let output = Command::new(&executable)
            .env("HOME", &home)
            .env("CODEX_HOME", home.join(".codex"))
            .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
            .env("KEDVIO_ROOT", &paths.root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let preview = run(&[
        "manage",
        "plan",
        "--action",
        "setup-client",
        "--preset",
        "recommended",
        "--client",
        "codex",
        "--json",
    ]);
    assert_eq!(
        run(&[
            "manage",
            "apply",
            "--id",
            preview["id"].as_str().unwrap(),
            "--json"
        ])["status"],
        "completed"
    );
    assert!(adapter.verify_mcp_guidance("context7").unwrap());
}

#[test]
fn removing_instruction_tool_keeps_other_tool_and_custom_text() {
    use kedvio::{
        clients::{ClientAdapter, CodexAdapter},
        core::paths::KedvioPaths,
        management::{
            apply,
            plan::{self, ManagedClient, ManagementRequest},
        },
        state::receipt::{ClientChange, Receipt},
    };
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let adapter = CodexAdapter::new(home.clone(), paths.receipts.clone());
    adapter.write_managed_instructions("USER_KEEP").unwrap();
    for (tool, version, body) in [
        ("markitdown", "0.1.10", "document conversion"),
        ("rtk", "1.4.0", "token compression"),
    ] {
        let version_dir = paths.tools.join(tool).join("versions").join(version);
        fs::create_dir_all(&version_dir).unwrap();
        fs::write(version_dir.join("fixture"), "owned bytes").unwrap();
        std::os::unix::fs::symlink(&version_dir, paths.tools.join(tool).join("current")).unwrap();
        adapter.write_tool_instructions(tool, body).unwrap();
        Receipt {
            schema_version: 1,
            tool: tool.into(),
            version: version.into(),
            checksum: "fixture".into(),
            installed_at: "2026-11-13T00:00:00Z".into(),
            paths: vec![paths.tools.join(tool)],
            clients: [(
                "codex".into(),
                ClientChange {
                    entry_type: "instructions".into(),
                    entry_name: tool.into(),
                    entry_content: serde_json::json!({"instructions":body}),
                },
            )]
            .into(),
            extra: Default::default(),
        }
        .save(&paths.receipts)
        .unwrap();
    }
    let preview = plan::plan(
        &paths,
        &home,
        ManagementRequest::RemoveTool {
            tool_id: "markitdown".into(),
            clients: vec![ManagedClient::Codex],
            client_executable: None,
        },
    )
    .unwrap();
    let outcome = apply::apply(&paths, &home, &preview.id).unwrap();
    assert_eq!(outcome.status, "completed");
    let body = adapter.read_managed_instructions().unwrap();
    assert!(body.contains("USER_KEEP"));
    assert!(body.contains("token compression"));
    assert!(!body.contains("document conversion"));
    assert!(Receipt::load(&paths.receipts, "rtk", "1.4.0").is_ok());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn update_all_reports_pins_and_skips_config_changed_after_review() {
    use kedvio::management::{
        apply,
        plan::{self, ManagementRequest},
    };
    let (_temp, home, paths) = owned_context7();
    let old = paths.tools.join("context7/versions/4.0.5");
    fs::create_dir(&old).unwrap();
    let mut receipt =
        kedvio::state::receipt::Receipt::load(&paths.receipts, "context7", "4.9.15").unwrap();
    receipt.version = "4.0.5".into();
    receipt.save(&paths.receipts).unwrap();
    fs::remove_file(paths.tools.join("context7/current")).unwrap();
    std::os::unix::fs::symlink(&old, paths.tools.join("context7/current")).unwrap();

    let preview = plan::plan(&paths, &home, ManagementRequest::UpdateAll).unwrap();
    let row = preview
        .tools
        .iter()
        .find(|row| row.tool_id == "context7")
        .unwrap();
    assert_eq!(row.status, "ready", "{:?}", row.reason);
    assert_eq!(row.current_version.as_deref(), Some("4.0.5"));
    assert_eq!(row.target_version, "4.9.15");
    assert!(
        preview
            .tools
            .iter()
            .filter(|row| row.tool_id != "context7")
            .all(|row| row.status == "skipped")
    );
    let config = home.join(".codex/config.toml");
    let changed = format!("{}\n# local edit\n", fs::read_to_string(&config).unwrap());
    fs::write(&config, &changed).unwrap();

    let result = apply::apply(&paths, &home, &preview.id).unwrap();
    assert_eq!(result.status, "completed");
    assert!(result.committed.is_empty());
    let row = result
        .tools
        .iter()
        .find(|row| row.tool_id == "context7")
        .unwrap();
    assert_eq!(row.status, "skipped");
    assert!(
        row.reason
            .as_deref()
            .is_some_and(|reason| reason.contains("changed after review"))
    );
    assert_eq!(fs::read_to_string(config).unwrap(), changed);
    assert_eq!(
        fs::read_link(paths.tools.join("context7/current")).unwrap(),
        old
    );
    assert!(!paths.runtimes.exists());
    assert_eq!(
        apply::operation(&paths, &home, &preview.id)
            .unwrap()
            .tools
            .len(),
        preview.tools.len()
    );
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn update_all_is_no_op_at_the_catalogue_pin() {
    use kedvio::management::{
        apply,
        plan::{self, ManagementRequest},
    };
    let (_temp, home, paths) = owned_context7();
    let preview = plan::plan(&paths, &home, ManagementRequest::UpdateAll).unwrap();
    assert!(preview.effects.is_empty());
    assert!(preview.tools.iter().all(|row| row.status == "skipped"));
    let result = apply::apply(&paths, &home, &preview.id).unwrap();
    assert_eq!(result.status, "completed");
    assert_eq!(result.tools.len(), preview.tools.len());
    assert!(result.committed.is_empty());
    assert!(!paths.runtimes.exists());
}
