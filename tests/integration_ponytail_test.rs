//! Tests for Ponytail plugin integration.
//!
//! Validates multi-step native plugin CLI execution for Claude Code and Codex,
//! diagnostic stderr capturing, graceful missing CLI handling, health checks,
//! and install receipt lifecycle.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "support/ponytail.rs"]
mod native_marketplace;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::PonytailIntegration;
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

/// Creates a mock executable script that logs all received arguments to `log_path`.
fn create_mock_cli(script_path: &Path, log_path: &Path, home: &Path) {
    let script_content = format!(
        r#"#!/bin/sh
echo "$@" >> "{log_path}"
if [ "$1" = "plugin" ] && [ "$2" = "marketplace" ] && [ "$3" = "add" ]; then
    /bin/cp -R "{template}/." "{home}"
fi
if [ "$1" = "plugin" ] && [ "$2" = "marketplace" ] && [ "$3" = "list" ]; then
    echo '{{"marketplaces":[{{"name":"ponytail","root":"{home}/.codex/.tmp/marketplaces/ponytail","marketplaceSource":{{"sourceType":"git","source":"https://github.com/DietrichGebert/ponytail.git"}}}}]}}'
fi
if [ "$1" = "plugin" ] && [ "$2" = "list" ]; then
    if [ "${{*%--json}}" != "$*" ]; then
      echo '{{"installed":[{{"pluginId":"ponytail@ponytail","version":"local","installed":true,"enabled":true}}]}}'
    else
      echo "installed plugins: ponytail@ponytail"
    fi
fi
exit 0
"#,
        log_path = log_path.display(),
        template = home.with_extension("template").display(),
        home = home.display()
    );

    fs::write(script_path, script_content).unwrap();
    fs::set_permissions(script_path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn setup_env(temp: &TempDir) -> (KedvioPaths, PathBuf, PathBuf, PathBuf, PathBuf) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let claude_log = temp.path().join("claude_log.txt");
    let codex_log = temp.path().join("codex_log.txt");

    let claude_bin = temp.path().join("mock_claude");
    let codex_bin = temp.path().join("mock_codex");

    let home = temp.path().join("native_home");
    native_marketplace::seed(&home, &paths);
    fs::rename(&home, home.with_extension("template")).unwrap();
    create_mock_cli(&claude_bin, &claude_log, &home);
    create_mock_cli(&codex_bin, &codex_log, &home);

    (paths, claude_bin, codex_bin, claude_log, codex_log)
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
fn ponytail_claude_install_and_uninstall_sequence() {
    let temp = TempDir::new().unwrap();
    let (paths, claude_bin, codex_bin, claude_log, _) = setup_env(&temp);

    let integration = PonytailIntegration::with_binaries(
        paths,
        claude_bin.to_string_lossy(),
        codex_bin.to_string_lossy(),
    )
    .with_home(temp.path().join("native_home"));

    // Run install sequence
    integration.install_claude().unwrap();

    let log_content = fs::read_to_string(&claude_log).unwrap();
    let lines: Vec<&str> = log_content.lines().collect();

    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "plugin marketplace add https://github.com/DietrichGebert/ponytail.git#v1.0.0"
    );
    assert_eq!(lines[1], "plugin install ponytail@ponytail");
    assert_eq!(lines[2], "plugin enable ponytail@ponytail");

    // Clear log and run uninstall sequence
    fs::write(&claude_log, "").unwrap();
    integration.uninstall_claude().unwrap();

    let uninstall_log = fs::read_to_string(&claude_log).unwrap();
    let uninstall_lines: Vec<&str> = uninstall_log.lines().collect();

    assert_eq!(uninstall_lines.len(), 3);
    assert_eq!(uninstall_lines[0], "plugin disable ponytail@ponytail");
    assert_eq!(uninstall_lines[1], "plugin uninstall ponytail@ponytail");
    assert_eq!(uninstall_lines[2], "plugin marketplace remove ponytail");
}

#[test]
fn ponytail_codex_install_and_uninstall_sequence() {
    let temp = TempDir::new().unwrap();
    let (paths, claude_bin, codex_bin, _, codex_log) = setup_env(&temp);

    let integration = PonytailIntegration::with_binaries(
        paths,
        claude_bin.to_string_lossy(),
        codex_bin.to_string_lossy(),
    )
    .with_home(temp.path().join("native_home"));

    // Run Codex install
    integration.install_codex().unwrap();

    let log_content = fs::read_to_string(&codex_log).unwrap();
    let lines: Vec<&str> = log_content.lines().collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[0],
        "plugin marketplace add https://github.com/DietrichGebert/ponytail.git --ref 95ba2bafcb1fcff082ea9b330c73d930090b5a9f"
    );
    assert_eq!(lines[1], "plugin marketplace list --json");
    assert_eq!(lines[2], "plugin add ponytail@ponytail");
    // Without a marketplace, Codex downloads its whole online catalogue before it answers.
    assert_eq!(lines[3], "plugin list -m ponytail --json");

    fs::write(&codex_log, "").unwrap();
    fs::remove_file(&claude_bin).unwrap();
    integration.health_check().unwrap();
    let calls = fs::read_to_string(&codex_log).unwrap();
    let lists: Vec<_> = calls
        .lines()
        .filter(|call| call.starts_with("plugin list"))
        .collect();
    assert_eq!(
        lists,
        ["plugin list -m ponytail", "plugin list -m ponytail --json"]
    );

    // Clear log and run Codex uninstall
    fs::write(&codex_log, "").unwrap();
    integration.uninstall_codex().unwrap();

    let uninstall_log = fs::read_to_string(&codex_log).unwrap();
    let uninstall_lines: Vec<&str> = uninstall_log.lines().collect();
    assert_eq!(uninstall_lines.len(), 2);
    assert_eq!(uninstall_lines[0], "plugin remove ponytail@ponytail");
    assert_eq!(uninstall_lines[1], "plugin marketplace remove ponytail");
}

#[test]
fn ponytail_receipt_tracking() {
    let temp = TempDir::new().unwrap();
    let (paths, claude_bin, codex_bin, _, _) = setup_env(&temp);
    let (claude, codex, opencode) = setup_client_adapters(&temp, &paths);

    let integration = PonytailIntegration::with_binaries(
        paths.clone(),
        claude_bin.to_string_lossy(),
        codex_bin.to_string_lossy(),
    )
    .with_home(temp.path().join("native_home"));

    // Install across adapters (OpenCode lacks Capability::Plugin, Claude & Codex have it)
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    let receipt = integration.install(&adapters).unwrap();

    assert_eq!(receipt.tool, "ponytail");
    assert_eq!(receipt.version, "1.0.0");
    assert_eq!(
        receipt.extra["source_commit"],
        "95ba2bafcb1fcff082ea9b330c73d930090b5a9f"
    );
    assert_eq!(
        receipt.checksum,
        "source-git:95ba2bafcb1fcff082ea9b330c73d930090b5a9f"
    );
    assert_eq!(receipt.clients.len(), 2);
    assert!(receipt.clients.contains_key("claude"));
    assert!(receipt.clients.contains_key("codex"));
    assert_eq!(receipt.clients["claude"].entry_type, "plugin");
    assert_eq!(receipt.clients["codex"].entry_type, "plugin");

    // Verify receipt file exists
    let loaded = Receipt::load(&paths.receipts, "ponytail", "1.0.0").unwrap();
    assert_eq!(loaded.tool, "ponytail");
    assert_eq!(loaded.clients.len(), 2);

    // Uninstall
    integration.uninstall(&adapters).unwrap();

    // Verify receipt removed
    assert!(Receipt::load(&paths.receipts, "ponytail", "1.0.0").is_err());
}

#[test]
fn ponytail_stderr_diagnostics_on_failure() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    // Create a mock CLI that fails with specific stderr
    let failing_claude = temp.path().join("failing_claude");
    let failing_script = r#"#!/bin/sh
echo "fatal: marketplace rate limit exceeded; please try later" >&2
exit 1
"#;
    fs::write(&failing_claude, failing_script).unwrap();
    fs::set_permissions(&failing_claude, fs::Permissions::from_mode(0o755)).unwrap();

    let integration = PonytailIntegration::with_binaries(
        paths,
        failing_claude.to_string_lossy(),
        "codex".to_string(),
    )
    .with_home(temp.path().join("native_home"));

    let err = integration.install_claude().unwrap_err();
    let err_msg = err.to_string();

    assert!(
        err_msg.contains("marketplace rate limit exceeded"),
        "Error message must capture diagnostics from stderr: {err_msg}"
    );
}

#[test]
fn ponytail_graceful_missing_cli_handling() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let integration = PonytailIntegration::with_binaries(
        paths,
        "/nonexistent/path/to/claude",
        "/nonexistent/path/to/codex",
    )
    .with_home(temp.path().join("native_home"));

    let err = integration.install_claude().unwrap_err();
    let err_msg = err.to_string();

    assert!(
        err_msg.contains("not installed or not available on PATH"),
        "Missing binary error must be descriptive: {err_msg}"
    );
}

#[test]
fn ponytail_health_check() {
    let temp = TempDir::new().unwrap();
    let (paths, claude_bin, codex_bin, _, _) = setup_env(&temp);

    let integration = PonytailIntegration::with_binaries(
        paths,
        claude_bin.to_string_lossy(),
        codex_bin.to_string_lossy(),
    )
    .with_home(temp.path().join("native_home"));

    integration.install_claude().unwrap();
    let health = integration.health_check();
    assert!(health.is_ok());
    assert!(health.unwrap().contains("Ponytail active in Claude Code"));
}

#[test]
fn claude_enable_accepts_only_the_target_plugins_already_enabled_diagnostic() {
    for (diagnostic, succeeds) in [
        (
            "✘ Failed to enable plugin \"ponytail@ponytail\": Plugin \"ponytail@ponytail\" is already enabled",
            true,
        ),
        ("Plugin \"different@plugin\" is already enabled", false),
        ("Permission denied", false),
        ("Plugin \"ponytail@ponytail\" is already enabled", true),
    ] {
        let temp = TempDir::new().unwrap();
        let (paths, claude_bin, codex_bin, _, _) = setup_env(&temp);
        native_marketplace::seed(&temp.path().join("native_home"), &paths);
        fs::write(&claude_bin, format!("#!/bin/sh\nif [ \"$2\" = enable ]; then\n echo '{diagnostic}' >&2\n exit 1\nfi\nexit 0\n")).unwrap();
        let integration = PonytailIntegration::with_binaries(
            paths,
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        )
        .with_home(temp.path().join("native_home"));
        assert_eq!(
            integration.install_claude().is_ok(),
            succeeds,
            "{diagnostic}"
        );
    }
}

#[test]
fn native_plugin_hang_is_bounded_and_cancelled_without_claiming_success() {
    use std::time::{Duration, Instant};
    for cancel in [false, true] {
        let temp = TempDir::new().unwrap();
        let (paths, cli, _, _, _) = setup_env(&temp);
        fs::write(&cli, "#!/bin/sh\nsleep 20\n").unwrap();
        let began = Instant::now();
        let integration =
            PonytailIntegration::with_binaries(paths, cli.to_string_lossy(), cli.to_string_lossy())
                .with_home(temp.path().join("native_home"))
                .with_execution_limits(
                    if cancel {
                        Duration::from_secs(10)
                    } else {
                        Duration::from_millis(150)
                    },
                    move || cancel && began.elapsed() >= Duration::from_millis(150),
                );
        let error = integration.install_codex().unwrap_err().to_string();
        assert!(
            error.contains("stopped") && error.contains("partial"),
            "{error}"
        );
        assert!(began.elapsed() < Duration::from_secs(3));
    }
}

#[test]
fn wrong_cached_marketplace_revision_stops_before_plugin_install() {
    for client in ["claude", "codex"] {
        let temp = TempDir::new().unwrap();
        let (paths, claude_bin, codex_bin, claude_log, codex_log) = setup_env(&temp);
        let home = temp.path().join("native_home");
        let checkout = if client == "claude" {
            home.join(".claude/plugins/marketplaces/ponytail")
        } else {
            home.join(".codex/.tmp/marketplaces/ponytail")
        };
        fs::create_dir_all(&checkout).unwrap();
        native_marketplace::git(&checkout, &["init", "-q"], None);
        fs::write(
            checkout.join(".git/HEAD"),
            "1111111111111111111111111111111111111111\n",
        )
        .unwrap();
        let integration = PonytailIntegration::with_binaries(
            paths.clone(),
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        )
        .with_home(home);
        let result = if client == "claude" {
            integration.install_claude()
        } else {
            integration.install_codex()
        };
        assert!(
            result.is_err(),
            "wrong existing checkout was accepted for {client}"
        );
        let log = fs::read_to_string(if client == "claude" {
            claude_log
        } else {
            codex_log
        })
        .unwrap_or_default();
        assert!(!log.contains("plugin install"));
        assert!(!log.contains("plugin add"));
        assert!(!paths.receipts.join("ponytail-1_0_0.json").exists());
    }
}

#[test]
fn moved_tag_is_rejected_after_native_add_before_plugin_install() {
    for client in ["claude", "codex"] {
        let temp = TempDir::new().unwrap();
        let (paths, claude_bin, codex_bin, claude_log, codex_log) = setup_env(&temp);
        let home = temp.path().join("native_home");
        let relative = if client == "claude" {
            ".claude/plugins/marketplaces/ponytail"
        } else {
            ".codex/.tmp/marketplaces/ponytail"
        };
        fs::write(
            home.with_extension("template")
                .join(relative)
                .join(".git/HEAD"),
            "1111111111111111111111111111111111111111\n",
        )
        .unwrap();
        let integration = PonytailIntegration::with_binaries(
            paths.clone(),
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        )
        .with_home(home);
        let error = if client == "claude" {
            integration.install_claude()
        } else {
            integration.install_codex()
        }
        .unwrap_err();
        assert!(error.to_string().contains("approved v1.0.0 commit"));
        let log = fs::read_to_string(if client == "claude" {
            claude_log
        } else {
            codex_log
        })
        .unwrap();
        assert!(log.contains("marketplace add"));
        assert!(!log.contains("plugin install"));
        assert!(!log.contains("plugin add"));
        assert!(!paths.receipts.join("ponytail-1_0_0.json").exists());
    }
}

#[test]
fn custom_marketplace_is_preserved_and_never_installed_as_catalogue_source() {
    for client in ["claude", "codex"] {
        let temp = TempDir::new().unwrap();
        let (paths, claude_bin, codex_bin, claude_log, codex_log) = setup_env(&temp);
        let home = temp.path().join("native_home");
        native_marketplace::seed(&home, &paths);
        let metadata = home.join(if client == "claude" {
            ".claude/plugins/known_marketplaces.json"
        } else {
            ".codex/config.toml"
        });
        let original = fs::read_to_string(&metadata).unwrap().replace(
            "https://github.com/DietrichGebert/ponytail.git",
            "https://example.invalid/custom.git",
        );
        fs::write(&metadata, &original).unwrap();
        let integration = PonytailIntegration::with_binaries(
            paths,
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        )
        .with_home(home);
        assert!(
            if client == "claude" {
                integration.install_claude()
            } else {
                integration.install_codex()
            }
            .is_err()
        );
        assert_eq!(fs::read_to_string(metadata).unwrap(), original);
        assert!(
            !if client == "claude" {
                claude_log
            } else {
                codex_log
            }
            .exists()
        );
    }
}

#[test]
fn stale_installed_cache_never_receives_a_pinned_receipt() {
    for client in ["claude", "codex"] {
        let temp = TempDir::new().unwrap();
        let (paths, claude_bin, codex_bin, claude_log, _) = setup_env(&temp);
        let home = temp.path().join("native_home");
        native_marketplace::seed(&home, &paths);
        let stale = if client == "claude" {
            let metadata = home.join(".claude/plugins/installed_plugins.json");
            let original = fs::read_to_string(&metadata).unwrap();
            fs::write(
                &metadata,
                original.replace(
                    "95ba2bafcb1fcff082ea9b330c73d930090b5a9f",
                    "1111111111111111111111111111111111111111",
                ),
            )
            .unwrap();
            metadata
        } else {
            let head = home.join(".codex/plugins/cache/ponytail/ponytail/local/.git/HEAD");
            fs::write(&head, "1111111111111111111111111111111111111111\n").unwrap();
            head
        };
        let before = fs::read(&stale).unwrap();
        let integration = PonytailIntegration::with_binaries(
            paths.clone(),
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        )
        .with_home(home.clone());
        let adapter: Box<dyn ClientAdapter> = if client == "claude" {
            Box::new(ClaudeCodeAdapter::new(home, paths.receipts.clone()))
        } else {
            Box::new(CodexAdapter::new(home, paths.receipts.clone()))
        };
        assert!(integration.install(&[adapter.as_ref()]).is_err());
        assert_eq!(fs::read(stale).unwrap(), before);
        assert!(!paths.receipts.join("ponytail-1_0_0.json").exists());
        if client == "claude" {
            assert!(
                !fs::read_to_string(claude_log)
                    .unwrap()
                    .contains("plugin enable")
            );
        }
    }
}

#[test]
fn shared_receipt_does_not_qualify_an_untouched_clients_old_plugin() {
    let temp = TempDir::new().unwrap();
    let (paths, claude_bin, codex_bin, _, _) = setup_env(&temp);
    let home = temp.path().join("native_home");
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let integration = PonytailIntegration::with_binaries(
        paths.clone(),
        claude_bin.to_string_lossy(),
        codex_bin.to_string_lossy(),
    )
    .with_home(home);
    let mut receipt = integration.install(&[&codex]).unwrap();
    receipt.clients.insert(
        "claude".into(),
        kedvio::state::receipt::ClientChange {
            entry_type: "plugin".into(),
            entry_name: "ponytail".into(),
            entry_content: serde_json::json!({"marketplace":"DietrichGebert/ponytail"}),
        },
    );
    receipt.save(&paths.receipts).unwrap();
    let repaired = integration.install(&[&codex]).unwrap();
    assert_eq!(repaired.clients["claude"], receipt.clients["claude"]);
    assert!(!kedvio::integrations::ponytail::receipt_source_is_pinned(
        &repaired,
        Some("claude")
    ));
    let selection = ["ponytail".into()];
    let codex_plan =
        kedvio::commands::plan::build_plan_for_tools(&paths, Some(&[]), Some("codex"), &selection)
            .unwrap();
    assert!(codex_plan.is_empty());
    let claude_plan =
        kedvio::commands::plan::build_plan_for_tools(&paths, Some(&[]), Some("claude"), &selection)
            .unwrap();
    assert_eq!(claude_plan.tool_steps.len(), 1);
    let receipt_path = paths.receipts.join("ponytail-1_0_0.json");
    let before = fs::read(&receipt_path).unwrap();
    fs::write(
        temp.path()
            .join("native_home/.codex/plugins/cache/ponytail/ponytail/local/.git/HEAD"),
        "1111111111111111111111111111111111111111\n",
    )
    .unwrap();
    assert!(integration.install(&[&codex]).is_err());
    assert_eq!(fs::read(receipt_path).unwrap(), before);
}

#[test]
fn unchanged_commit_does_not_qualify_dirty_source_or_copied_cache() {
    for (client, relative) in [
        ("claude", ".claude/plugins/marketplaces/ponytail"),
        ("codex", ".codex/.tmp/marketplaces/ponytail"),
        (
            "claude",
            ".claude/plugins/cache/ponytail/ponytail/95ba2bafcb1f",
        ),
        ("codex", ".codex/plugins/cache/ponytail/ponytail/local"),
    ] {
        for mutation in ["tracked", "extra", "ignored"] {
            let temp = TempDir::new().unwrap();
            let (paths, claude_bin, codex_bin, claude_log, codex_log) = setup_env(&temp);
            let home = temp.path().join("native_home");
            native_marketplace::seed(&home, &paths);
            let payload = home.join(relative);
            let changed = payload.join(match mutation {
                "tracked" => "hooks/ponytail-activate.js",
                "ignored" => "ignored-payload.js",
                _ => "extra-payload.js",
            });
            fs::write(&changed, "modified executable payload\n").unwrap();
            let before = fs::read(&changed).unwrap();
            let integration = PonytailIntegration::with_binaries(
                paths.clone(),
                claude_bin.to_string_lossy(),
                codex_bin.to_string_lossy(),
            )
            .with_home(home);
            let result = if client == "claude" {
                integration.install_claude()
            } else {
                integration.install_codex()
            };
            assert!(
                result.is_err(),
                "{client} {relative} {mutation} was accepted at unchanged HEAD"
            );
            assert_eq!(fs::read(changed).unwrap(), before);
            let log = fs::read_to_string(if client == "claude" {
                claude_log
            } else {
                codex_log
            })
            .unwrap_or_default();
            assert!(
                !log.contains("plugin install") && !log.contains("plugin add"),
                "modified existing payload reached native install: {client} {relative}"
            );
            if client == "claude" {
                assert!(!log.contains("plugin enable"));
            }
            assert!(!paths.receipts.join("ponytail-1_0_0.json").exists());
        }
    }
}

#[test]
fn files_claude_left_after_a_removal_do_not_block_reinstalling() {
    for (stamp, succeeds) in [("1797664138532", true), ("not a timestamp", false)] {
        let temp = TempDir::new().unwrap();
        let (paths, claude_bin, codex_bin, claude_log, _) = setup_env(&temp);
        let home = temp.path().join("native_home");
        // Claude unregisters the plugin and its marketplace, but keeps the copied files.
        let left = home.join(".claude/plugins/cache/ponytail/ponytail/95ba2bafcb1f");
        fs::create_dir_all(left.parent().unwrap()).unwrap();
        let copied = std::process::Command::new("/bin/cp")
            .arg("-R")
            .arg(
                home.with_extension("template")
                    .join(".claude/plugins/cache/ponytail/ponytail/95ba2bafcb1f"),
            )
            .arg(&left)
            .status()
            .unwrap();
        assert!(copied.success());
        fs::write(left.join(".orphaned_at"), stamp).unwrap();

        let result = PonytailIntegration::with_binaries(
            paths,
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        )
        .with_home(home)
        .install_claude();

        assert_eq!(result.is_ok(), succeeds, "{stamp}: {result:?}");
        let log = fs::read_to_string(&claude_log).unwrap();
        assert_eq!(log.contains("plugin install"), succeeds, "{stamp}: {log}");
    }
}
