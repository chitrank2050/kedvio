//! Tests for Ponytail plugin integration.
//!
//! Validates multi-step native plugin CLI execution for Claude Code and Codex,
//! diagnostic stderr capturing, graceful missing CLI handling, health checks,
//! and install receipt lifecycle.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::PonytailIntegration;
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

/// Creates a mock executable script that logs all received arguments to `log_path`.
fn create_mock_cli(script_path: &Path, log_path: &Path) {
    let script_content = format!(
        r#"#!/bin/sh
echo "$@" >> "{log_path}"
if [ "$1" = "plugin" ] && [ "$2" = "list" ]; then
    echo "installed plugins: ponytail@ponytail"
fi
exit 0
"#,
        log_path = log_path.display()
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

    create_mock_cli(&claude_bin, &claude_log);
    create_mock_cli(&codex_bin, &codex_log);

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
    );

    // Run install sequence
    integration.install_claude().unwrap();

    let log_content = fs::read_to_string(&claude_log).unwrap();
    let lines: Vec<&str> = log_content.lines().collect();

    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "plugin marketplace add DietrichGebert/ponytail");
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
    );

    // Run Codex install
    integration.install_codex().unwrap();

    let log_content = fs::read_to_string(&codex_log).unwrap();
    let lines: Vec<&str> = log_content.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "plugin marketplace add DietrichGebert/ponytail");
    assert_eq!(lines[1], "plugin add ponytail@ponytail");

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
    );

    // Install across adapters (OpenCode lacks Capability::Plugin, Claude & Codex have it)
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    let receipt = integration.install(&adapters).unwrap();

    assert_eq!(receipt.tool, "ponytail");
    assert_eq!(receipt.version, "1.0.0");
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
    );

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
    );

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
    );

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
        fs::write(&claude_bin, format!("#!/bin/sh\nif [ \"$2\" = enable ]; then\n echo '{diagnostic}' >&2\n exit 1\nfi\nexit 0\n")).unwrap();
        let integration = PonytailIntegration::with_binaries(
            paths,
            claude_bin.to_string_lossy(),
            codex_bin.to_string_lossy(),
        );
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
