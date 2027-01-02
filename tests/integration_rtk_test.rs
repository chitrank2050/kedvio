//! Tests for RTK (Rust Token Killer) tool integration.
//!
//! Validates native binary installation, staging extraction, atomic symlink management,
//! PreToolUse hook deployment for Claude Code, managed instructions for Codex and OpenCode,
//! shell profile PATH integration, health checks, updates, and clean uninstallation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use kedvio::clients::editors::{EditorAdapter, EditorKind};
use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::rtk::{RTK_TOOL_ID, RtkIntegration};
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

/// Creates a tar archive with mock entries `(rel_path, content, is_executable)`.
fn create_test_tar(dest: &Path, entries: &[(&str, &[u8], bool)]) {
    let file = fs::File::create(dest).unwrap();
    let mut tar = tar::Builder::new(file);

    for (rel_path, content, is_executable) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(content.len() as u64);
        header.set_cksum();
        let mode = if *is_executable { 0o755 } else { 0o644 };
        header.set_mode(mode);
        tar.append_data(&mut header, *rel_path, *content).unwrap();
    }

    tar.finish().unwrap();
}

fn setup_env(temp: &TempDir) -> (KedvioPaths, ShellManager) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let shell_profile = temp.path().join(".zshrc");
    fs::write(&shell_profile, "# user zshrc\n").unwrap();
    let shell_manager = ShellManager::with_targets(vec![shell_profile]);

    (paths, shell_manager)
}

fn setup_client_adapters(
    temp: &TempDir,
    paths: &KedvioPaths,
) -> (
    ClaudeCodeAdapter,
    EditorAdapter,
    CodexAdapter,
    OpenCodeAdapter,
) {
    let claude_home = temp.path().join("claude_home");
    let desktop_home = temp.path().join("desktop_home");
    let codex_home = temp.path().join("codex_home");
    let opencode_home = temp.path().join("opencode_home");

    fs::create_dir_all(&claude_home).unwrap();
    fs::create_dir_all(&desktop_home).unwrap();
    fs::create_dir_all(&codex_home).unwrap();
    fs::create_dir_all(&opencode_home).unwrap();

    let claude = ClaudeCodeAdapter::new(claude_home, paths.receipts.clone());
    let desktop = EditorAdapter::new(
        desktop_home,
        paths.receipts.clone(),
        EditorKind::ClaudeDesktop,
    );
    let codex = CodexAdapter::new(codex_home, paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(opencode_home, paths.receipts.clone());

    (claude, desktop, codex, opencode)
}

fn mock_binary_script(version: &str) -> String {
    format!(
        r#"#!/bin/sh
if [ "$1" = "--version" ]; then
    echo "rtk {version}"
    exit 0
fi
if [ "$1" = "rewrite" ]; then
    shift
    echo "rtk compressed: $*"
    exit 0
fi
if [ "$1" = "run" ] && [ "$2" = "--" ]; then
    shift 2
    echo "rtk compressed: $*"
    exit 0
fi
echo "rtk runner"
exit 0
"#
    )
}

#[test]
fn rtk_paths_and_hook_spec() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);

    let integration = RtkIntegration::new(paths.clone(), shell_manager);

    assert_eq!(integration.tool_dir(), paths.tools.join("rtk"));
    assert_eq!(
        integration.version_dir(),
        paths.tools.join("rtk/versions/1.4.0")
    );
    assert_eq!(
        integration.current_symlink(),
        paths.tools.join("rtk/current")
    );
    assert_eq!(
        integration.binary_path(),
        paths.tools.join("rtk/current/rtk")
    );
    assert_eq!(integration.hooks_dir(), paths.tools.join("rtk/hooks"));
    assert_eq!(
        integration.hook_script_path(),
        paths.tools.join("rtk/hooks/rtk-bash-filter.sh")
    );

    let hook_spec = integration.hook_spec();
    assert_eq!(hook_spec.id, RTK_TOOL_ID);
    assert_eq!(hook_spec.client, "claude");
    assert_eq!(hook_spec.version, "1.4.0");

    let script = integration.generate_hook_script();
    assert!(script.contains("BEGIN KEDVIO MANAGED: rtk"));
    assert!(script.contains("END KEDVIO MANAGED: rtk"));
    assert!(script.contains(&integration.binary_path().to_string_lossy().to_string()));

    let instructions = integration.managed_instructions();
    assert!(instructions.contains("rtk"));
    assert!(instructions.contains("codebase-memory"));
    assert!(instructions.contains("StartLine"));
}

#[test]
fn rtk_install_from_archive_and_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let mock_bin = mock_binary_script("0.2.2");
    let archive = temp.path().join("rtk-archive.tar");
    create_test_tar(&archive, &[("rtk", mock_bin.as_bytes(), true)]);

    let integration = RtkIntegration::new(paths.clone(), shell_manager.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    let receipt = integration
        .install_from_archive(&archive, &adapters)
        .expect("RTK installation should succeed");

    assert_eq!(receipt.tool, RTK_TOOL_ID);
    assert_eq!(receipt.version, "1.4.0");

    // Verify current symlink and binary existence
    assert!(integration.current_symlink().exists());
    assert!(integration.binary_path().exists());

    // Verify hook script was deployed and marked executable
    let hook_script = integration.hook_script_path();
    assert!(hook_script.exists());
    let metadata = fs::metadata(&hook_script).unwrap();
    assert_eq!(metadata.permissions().mode() & 0o111, 0o111);

    // Verify Claude Code hook registration in settings
    let claude_settings = temp.path().join("claude_home/.claude/settings.json");
    let claude_content = fs::read_to_string(&claude_settings).unwrap();
    assert!(claude_content.contains(RTK_TOOL_ID));

    // Verify Codex managed instructions in AGENTS.md
    let codex_agents = temp.path().join("codex_home/.codex/AGENTS.md");
    let codex_content = fs::read_to_string(&codex_agents).unwrap();
    assert!(codex_content.contains("rtk"));

    // Verify OpenCode managed instructions in AGENTS.md
    let opencode_agents = temp.path().join("opencode_home/.config/opencode/AGENTS.md");
    let opencode_content = fs::read_to_string(&opencode_agents).unwrap();
    assert!(opencode_content.contains("rtk"));

    // Verify shell profile PATH addition
    let profile = &shell_manager.targets()[0];
    let profile_content = fs::read_to_string(profile).unwrap();
    assert!(profile_content.contains(&integration.current_symlink().to_string_lossy().to_string()));

    // Verify receipt file
    let loaded_receipt = Receipt::load(&paths.receipts, RTK_TOOL_ID, "1.4.0")
        .expect("receipt should be loaded successfully");
    assert_eq!(loaded_receipt.tool, RTK_TOOL_ID);
    assert_eq!(loaded_receipt.version, "1.4.0");
    assert!(loaded_receipt.clients.contains_key("claude"));
    assert!(loaded_receipt.clients.contains_key("codex"));
    assert!(loaded_receipt.clients.contains_key("opencode"));
}

#[test]
fn rtk_health_check_smoke_test() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let mock_bin = mock_binary_script("0.2.2").replace(
        "echo \"rtk 0.2.2\"",
        "head -c 1048576 /dev/zero >&2\necho \"rtk 0.2.2\"",
    );
    let archive = temp.path().join("rtk-archive.tar");
    create_test_tar(&archive, &[("rtk", mock_bin.as_bytes(), true)]);

    let integration = RtkIntegration::new(paths.clone(), shell_manager);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    integration
        .install_from_archive(&archive, &adapters)
        .unwrap();

    let version = integration
        .health_check()
        .expect("health check should succeed");
    assert_eq!(version, "rtk 0.2.2");
}

#[test]
fn rtk_health_check_reaps_a_timed_out_child() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let integration = RtkIntegration::new(paths, shell);
    fs::create_dir_all(integration.current_symlink()).unwrap();
    let binary = integration.binary_path();
    fs::write(&binary, "#!/bin/sh\necho $$ > \"$0.pid\"\nexec sleep 60\n").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let error = integration.health_check().unwrap_err();
    assert!(error.to_string().contains("timed out"));
    let pid = fs::read_to_string(binary.with_extension("pid")).unwrap();
    assert!(
        !Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn rtk_uninstall_cleans_up_all_artifacts() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let mock_bin = mock_binary_script("0.2.2");
    let archive = temp.path().join("rtk-archive.tar");
    create_test_tar(&archive, &[("rtk", mock_bin.as_bytes(), true)]);

    let integration = RtkIntegration::new(paths.clone(), shell_manager.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    integration
        .install_from_archive(&archive, &adapters)
        .unwrap();

    // Perform uninstall
    integration
        .uninstall(&adapters)
        .expect("uninstall should succeed");

    // Verify hook removal from Claude Code
    let claude_settings = temp.path().join("claude_home/.claude/settings.json");
    assert!(!claude_settings.exists(), "it held only the RTK hook");

    // Verify instructions removal from Codex AGENTS.md
    let codex_agents = temp.path().join("codex_home/.codex/AGENTS.md");
    if codex_agents.exists() {
        let codex_content = fs::read_to_string(&codex_agents).unwrap();
        assert!(!codex_content.contains("BEGIN KEDVIO MANAGED"));
    }

    // Verify PATH removal from shell profile
    let profile = &shell_manager.targets()[0];
    let profile_content = fs::read_to_string(profile).unwrap();
    assert!(
        !profile_content.contains(&integration.current_symlink().to_string_lossy().to_string())
    );

    // Verify directories and symlinks are removed
    assert!(!integration.current_symlink().exists());
    assert!(!integration.version_dir().exists());
    assert!(!integration.hooks_dir().exists());
    assert!(!integration.tool_dir().exists());

    // Verify receipt deletion
    assert!(Receipt::load(&paths.receipts, RTK_TOOL_ID, "0.2.2").is_err());
}

#[test]
fn rtk_installing_another_version_switches_to_it() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let mock_bin_v1 = mock_binary_script("0.2.2");
    let archive_v1 = temp.path().join("rtk-v1.tar");
    create_test_tar(&archive_v1, &[("rtk", mock_bin_v1.as_bytes(), true)]);

    let integration_v1 = RtkIntegration::new(paths.clone(), shell_manager.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    integration_v1
        .install_from_archive(&archive_v1, &adapters)
        .unwrap();
    assert_eq!(integration_v1.health_check().unwrap(), "rtk 0.2.2");

    // Prepare version 0.3.0
    let mock_bin_v2 = mock_binary_script("0.3.0");
    let archive_v2 = temp.path().join("rtk-v2.tar");
    create_test_tar(&archive_v2, &[("rtk", mock_bin_v2.as_bytes(), true)]);

    let integration_v2 = RtkIntegration::with_archive(
        paths.clone(),
        shell_manager.clone(),
        "0.3.0",
        "https://example.com/rtk-0.3.0.tar.gz",
        "sha256:dummy",
    );
    let update_receipt = integration_v2
        .install_from_archive(&archive_v2, &adapters)
        .expect("update should succeed");
    assert_eq!(update_receipt.version, "0.3.0");

    assert_eq!(integration_v2.health_check().unwrap(), "rtk 0.3.0");
    assert!(Receipt::load(&paths.receipts, RTK_TOOL_ID, "0.3.0").is_ok());

    // An update that does not run leaves the working version in use.
    let broken = temp.path().join("broken.tar");
    create_test_tar(&broken, &[("rtk", b"#!/bin/sh\nexit 1\n", true)]);
    let integration_v3 = RtkIntegration::with_archive(
        paths.clone(),
        shell_manager.clone(),
        "0.4.0",
        "https://example.com/rtk-0.4.0.tar.gz",
        "sha256:dummy",
    );
    assert!(
        integration_v3
            .install_from_archive(&broken, &adapters)
            .is_err()
    );
    assert_eq!(integration_v2.health_check().unwrap(), "rtk 0.3.0");
    assert!(!integration_v3.version_dir().exists());

    // A hook that is running keeps reading its own copy while the script is replaced.
    let mut running = fs::File::open(integration_v2.hook_script_path()).unwrap();
    fs::write(integration_v2.hook_script_path(), "old script").unwrap();
    integration_v2
        .install_from_archive(&archive_v2, &adapters)
        .unwrap();
    let mut read = String::new();
    std::io::Read::read_to_string(&mut running, &mut read).unwrap();
    assert_eq!(read, "old script");
}

fn execute_rtk_hook_with_json(
    script: &std::path::Path,
    json_payload: &serde_json::Value,
    rtk_binary: &std::path::Path,
) -> std::process::Output {
    use std::io::Write;
    let recorder_dir = TempDir::new().unwrap();
    let recorder = recorder_dir.path().join("recorder");
    let marker = recorder_dir.path().join("called");
    fs::write(&recorder, "#!/bin/bash\ntouch \"$RECORDER_MARKER\"\n").unwrap();
    fs::set_permissions(&recorder, fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = Command::new("bash")
        .env("KEDVIO_RTK_BIN", rtk_binary)
        .env("KEDVIO_METRICS_BIN", &recorder)
        .env("RECORDER_MARKER", &marker)
        .arg(script)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let payload_bytes = serde_json::to_vec(json_payload).unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(&payload_bytes)
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        !marker.exists(),
        "rewrite hook must not record command lengths"
    );
    output
}

#[test]
fn rtk_hook_script_fast_path_and_fail_open() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let mock_bin = mock_binary_script("0.2.2");
    let archive = temp.path().join("rtk-archive.tar");
    create_test_tar(&archive, &[("rtk", mock_bin.as_bytes(), true)]);

    let integration = RtkIntegration::new(paths.clone(), shell_manager);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    integration
        .install_from_archive(&archive, &adapters)
        .unwrap();

    let hook_path = integration.hook_script_path();

    // 1. Fast path: Non-bash tool exits 0 without rewrite
    let non_bash_payload = serde_json::json!({
        "tool_name": "Read",
        "tool_input": {
            "file_path": "foo.txt"
        }
    });
    let output =
        execute_rtk_hook_with_json(&hook_path, &non_bash_payload, &integration.binary_path());
    assert!(output.status.success());
    assert!(output.stdout.is_empty());

    // 2. Fast path: Empty command exits 0 immediately
    let empty_payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": {
            "command": ""
        }
    });
    let output = execute_rtk_hook_with_json(&hook_path, &empty_payload, &integration.binary_path());
    assert!(output.status.success());
    assert!(output.stdout.is_empty());

    // 3. Execution wrapper with verbose command rewrites command via hookSpecificOutput
    let verbose_payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": {
            "command": "cargo test"
        }
    });
    let output =
        execute_rtk_hook_with_json(&hook_path, &verbose_payload, &integration.binary_path());
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hookSpecificOutput"));
    let resp: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        resp["hookSpecificOutput"]["updatedInput"]["command"],
        "rtk compressed: cargo test"
    );
}

#[test]
fn rtk_hook_preserves_native_approval_for_status_three_rewrites() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let integration = RtkIntegration::new(paths, shell_manager);
    let hook = temp.path().join("rtk-hook.sh");
    fs::write(&hook, integration.generate_hook_script()).unwrap();
    let binary = temp.path().join("rtk-fixture");
    fs::write(&binary, "").unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": {
            "command": "git status",
            "description": "Check working tree"
        }
    });
    for code in [0, 1, 2, 3, 17] {
        fs::write(
            &binary,
            format!("#!/bin/sh\nprintf '%s' 'rtk git status'\nexit {code}\n"),
        )
        .unwrap();
        let output = execute_rtk_hook_with_json(&hook, &payload, &binary);
        assert!(output.status.success(), "rewrite status {code}");
        if matches!(code, 0 | 3) {
            let response: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                response["hookSpecificOutput"],
                serde_json::json!({
                    "hookEventName": "PreToolUse",
                    "updatedInput": {
                        "command": "rtk git status",
                        "description": "Check working tree"
                    }
                }),
                "rewrite status {code}"
            );
        } else {
            assert!(output.stdout.is_empty(), "rewrite status {code}");
        }
    }
}

#[test]
fn rtk_hook_fails_open_when_binary_is_unavailable_or_fails() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);
    let mock_bin = mock_binary_script("0.2.2");
    let archive = temp.path().join("rtk-archive.tar");
    create_test_tar(&archive, &[("rtk", mock_bin.as_bytes(), true)]);
    let integration = RtkIntegration::new(paths, shell_manager);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    integration
        .install_from_archive(&archive, &adapters)
        .unwrap();
    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": {
            "command": "cargo test --package private-project"
        }
    });

    let missing_binary = temp.path().join("missing-rtk");
    let output =
        execute_rtk_hook_with_json(&integration.hook_script_path(), &payload, &missing_binary);
    assert!(output.status.success());
    assert!(output.stdout.is_empty());

    let failing_binary = temp.path().join("failing-rtk");
    fs::write(&failing_binary, "#!/bin/sh\nexit 17\n").unwrap();
    fs::set_permissions(&failing_binary, fs::Permissions::from_mode(0o755)).unwrap();
    let output =
        execute_rtk_hook_with_json(&integration.hook_script_path(), &payload, &failing_binary);
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn rtk_hook_records_metrics_when_enabled() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let (claude, desktop, codex, opencode) = setup_client_adapters(&temp, &paths);

    let mock_bin = mock_binary_script("0.2.2");
    let archive = temp.path().join("rtk-archive.tar");
    create_test_tar(&archive, &[("rtk", mock_bin.as_bytes(), true)]);

    let integration = RtkIntegration::new(paths.clone(), shell_manager);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];

    integration
        .install_from_archive(&archive, &adapters)
        .unwrap();

    let hook_path = integration.hook_script_path();
    let recorder = temp.path().join("metrics-recorder");
    let log = temp.path().join("metrics-args");
    fs::write(
        &recorder,
        format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n", log.display()),
    )
    .unwrap();
    fs::set_permissions(&recorder, fs::Permissions::from_mode(0o755)).unwrap();

    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_input": {
            "command": "cargo test"
        }
    });

    // When disabled, no recording
    let mut child = Command::new("bash")
        .env("KEDVIO_RTK_BIN", integration.binary_path())
        .env("KEDVIO_METRICS_BIN", &recorder)
        .arg(&hook_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(child.stdin.as_mut().unwrap(), &payload).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(!log.exists(), "disabled metrics must not record");

    // Enable metrics
    fs::write(paths.metrics.with_extension("enabled"), b"enabled").unwrap();
    let mut child = Command::new("bash")
        .env("KEDVIO_RTK_BIN", integration.binary_path())
        .env("KEDVIO_METRICS_BIN", &recorder)
        .arg(&hook_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(child.stdin.as_mut().unwrap(), &payload).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());

    for _ in 0..300 {
        if log.exists() && fs::read_to_string(&log).is_ok_and(|contents| !contents.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let arguments = fs::read_to_string(&log).unwrap();
    assert!(arguments.contains("metrics-record --source rtk --tool rtk"));
    assert!(arguments.contains("--category cargo"));
    assert!(arguments.contains("--input-bytes 10"));
    assert!(arguments.contains("--output-bytes 26"));
}

#[test]
fn rtk_hook_categories_match_the_rust_classifier() {
    let temp = TempDir::new().unwrap();
    let (paths, shell_manager) = setup_env(&temp);
    let integration = RtkIntegration::new(paths.clone(), shell_manager);
    let hook = temp.path().join("rtk-hook.sh");
    fs::write(&hook, integration.generate_hook_script()).unwrap();
    let rewriter = temp.path().join("rtk-fixture");
    fs::write(&rewriter, "#!/bin/sh\nprintf 'rtk %s' \"$2\"\n").unwrap();
    fs::set_permissions(&rewriter, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(paths.metrics.parent().unwrap()).unwrap();
    fs::write(paths.metrics.with_extension("enabled"), b"enabled").unwrap();
    let recorder = temp.path().join("metrics-recorder");
    fs::write(
        &recorder,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$CATEGORY_LOG\"\n",
    )
    .unwrap();
    fs::set_permissions(&recorder, fs::Permissions::from_mode(0o755)).unwrap();

    for (index, command) in [
        "git status",
        "cd /repo && git log",
        "cd \"/a b\"; cd sub && cargo build",
        "RUST_LOG=debug cargo test",
        "sudo env FOO=1 /usr/bin/python3 -m pytest",
        "time swift build",
        "rg --files | head",
        "ls -la",
        "./gradlew test",
        "cd /repo | git status",
        "cdx build",
        "unknown --secret",
    ]
    .into_iter()
    .enumerate()
    {
        let log = temp.path().join(format!("categories-{index}"));
        let mut child = Command::new("bash")
            .env("KEDVIO_RTK_BIN", &rewriter)
            .env("KEDVIO_METRICS_BIN", &recorder)
            .env("CATEGORY_LOG", &log)
            .arg(&hook)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let payload = serde_json::json!({"tool_name": "Bash", "tool_input": {"command": command}});
        serde_json::to_writer(child.stdin.as_mut().unwrap(), &payload).unwrap();
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        for _ in 0..300 {
            if fs::read_to_string(&log).is_ok_and(|contents| !contents.is_empty()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let arguments = fs::read_to_string(&log).unwrap();
        let expected = kedvio::metrics::command_category(command);
        assert!(
            arguments.contains(&format!("--category {expected} ")),
            "{command}: {arguments}"
        );
    }
}

#[test]
fn wrapper_does_not_inject_a_shared_history_database() {
    let temp = TempDir::new().unwrap();
    let wrapper = temp.path().join("rtk");
    let native = temp.path().join("rtk-bin");
    fs::write(&wrapper, RtkIntegration::generate_wrapper_script()).unwrap();
    fs::write(&native, "#!/bin/sh\nprintf '%s' \"${RTK_DB_PATH-unset}\"\n").unwrap();
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
    fs::set_permissions(&native, fs::Permissions::from_mode(0o700)).unwrap();
    let output = Command::new(&wrapper)
        .arg("gain")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", temp.path().join("missing-home"))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"unset");
    #[cfg(target_os = "macos")]
    {
        let home = temp.path().join("codex-home");
        let root = home.join("Library/Application Support/Kedvio");
        fs::create_dir_all(&root).unwrap();
        let run = || {
            Command::new(&wrapper)
                .arg("git")
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("TMPDIR", temp.path())
                .env("CODEX_THREAD_ID", "fixture")
                .env("HOME", &home)
                .output()
                .unwrap()
        };
        assert_eq!(run().stdout, b"unset");
        fs::write(root.join("metrics.enabled"), "enabled\n").unwrap();
        let result = run();
        assert!(result.status.success());
        assert!(
            std::str::from_utf8(&result.stdout)
                .unwrap()
                .ends_with("/kedvio-rtk/history.db")
        );
    }
    let private = temp.path().join("explicit-private.db");
    let output = Command::new(&wrapper)
        .arg("gain")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", temp.path())
        .env("RTK_DB_PATH", &private)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, private.to_string_lossy().as_bytes());
}

#[test]
fn codex_auxiliary_guidance_preserves_custom_file_and_removes_only_owned_unchanged_file() {
    for custom in [false, true] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let home = temp.path().join("codex_home");
        let adapter = CodexAdapter::new(home.clone(), paths.receipts.clone());
        fs::create_dir_all(home.join(".codex")).unwrap();
        let rtk_md = home.join(".codex/RTK.md");
        if custom {
            fs::write(&rtk_md, "USER_KEEP").unwrap();
        }
        let mock = "#!/bin/sh\nif [ \"$1\" = init ]; then mkdir -p \"$HOME/.codex\"; echo upstream > \"$HOME/.codex/RTK.md\"; printf '\\n@%s/.codex/RTK.md\\n' \"$HOME\" >> \"$HOME/.codex/AGENTS.md\"; fi\nexit 0\n";
        let archive = temp.path().join("rtk.tar");
        create_test_tar(&archive, &[("rtk", mock.as_bytes(), true)]);
        let integration = RtkIntegration::new(paths.clone(), shell);
        let receipt = integration
            .install_from_archive(&archive, &[&adapter])
            .unwrap();
        if custom {
            assert_eq!(fs::read_to_string(&rtk_md).unwrap(), "USER_KEEP");
            assert!(
                receipt.clients["codex"]
                    .entry_content
                    .get("codex_guidance")
                    .is_none()
            );
        } else {
            let guidance = fs::read_to_string(&rtk_md).unwrap();
            assert_eq!(guidance, RtkIntegration::codex_rtk_md_content());
            assert!(guidance.contains("Filtering can drop details"));
            assert!(guidance.contains("Use `rtk proxy <cmd>` when exact output matters"));
            assert!(
                receipt.clients["codex"]
                    .entry_content
                    .get("codex_guidance")
                    .is_some()
            );
        }
        integration.uninstall(&[&adapter]).unwrap();
        if custom {
            assert_eq!(fs::read_to_string(rtk_md).unwrap(), "USER_KEEP");
        } else {
            assert!(!rtk_md.exists());
        }
    }
}

#[test]
fn codex_auxiliary_removal_preserves_modified_owned_file_and_include() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    let adapter = CodexAdapter::new(home.clone(), temp.path().join("receipts"));
    fs::create_dir_all(home.join(".codex")).unwrap();
    let rtk_md = home.join(".codex/RTK.md");
    let include = format!("@{}", rtk_md.display());
    fs::write(&rtk_md, "USER_MODIFIED").unwrap();
    fs::write(home.join(".codex/AGENTS.md"), &include).unwrap();
    let change = kedvio::state::receipt::ClientChange {
        entry_type: "instructions".into(),
        entry_name: "rtk".into(),
        entry_content: serde_json::json!({"codex_guidance":{"content":RtkIntegration::codex_rtk_md_content(),"include":include,"include_owned":true}}),
    };
    RtkIntegration::remove_owned_codex_guidance(&adapter, &change).unwrap();
    assert_eq!(fs::read_to_string(rtk_md).unwrap(), "USER_MODIFIED");
    assert_eq!(
        fs::read_to_string(home.join(".codex/AGENTS.md")).unwrap(),
        include
    );
}

#[test]
fn codex_auxiliary_removal_preserves_modified_owned_include() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    let adapter = CodexAdapter::new(home.clone(), temp.path().join("receipts"));
    fs::create_dir_all(home.join(".codex")).unwrap();
    let rtk_md = home.join(".codex/RTK.md");
    let include = format!("@{}", rtk_md.display());
    let modified = format!("{include} # USER_KEEP");
    fs::write(&rtk_md, RtkIntegration::codex_rtk_md_content()).unwrap();
    fs::write(home.join(".codex/AGENTS.md"), &modified).unwrap();
    let change = kedvio::state::receipt::ClientChange {
        entry_type: "instructions".into(),
        entry_name: "rtk".into(),
        entry_content: serde_json::json!({"codex_guidance":{"content":RtkIntegration::codex_rtk_md_content(),"include":include,"include_owned":true}}),
    };
    RtkIntegration::remove_owned_codex_guidance(&adapter, &change).unwrap();
    assert_eq!(
        fs::read_to_string(rtk_md).unwrap(),
        RtkIntegration::codex_rtk_md_content()
    );
    assert_eq!(
        fs::read_to_string(home.join(".codex/AGENTS.md")).unwrap(),
        modified
    );
}

#[test]
fn rtk_install_preserves_preexisting_configuration_in_isolated_home() {
    let home = TempDir::new().unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .env_clear()
        .env("HOME", home.path())
        .env("PATH", "/usr/bin:/bin")
        .env("KEDVIO_TEST_RTK_CONFIG_PRESERVATION", "1")
        .args([
            "--exact",
            "rtk_configuration_preservation_child",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn rtk_configuration_preservation_child() {
    if std::env::var_os("KEDVIO_TEST_RTK_CONFIG_PRESERVATION").is_none() {
        return;
    }
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap();
    let dirs = directories::BaseDirs::new().unwrap();
    let candidates: std::collections::BTreeSet<_> = [
        dirs.data_dir().join("rtk/config.toml"),
        dirs.config_dir().join("rtk/config.toml"),
        home.join("Library/Application Support/rtk/config.toml"),
        home.join(".config/rtk/config.toml"),
    ]
    .into();
    let original = "# USER_KEEP\npassthrough_max_chars = 2000\n";
    for path in &candidates {
        assert!(path.starts_with(&home));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, original).unwrap();
    }
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let archive = temp.path().join("rtk.tar");
    create_test_tar(&archive, &[("rtk", b"#!/bin/sh\nexit 0\n", true)]);
    RtkIntegration::new(paths, shell)
        .install_from_archive(&archive, &[])
        .unwrap();
    for path in candidates {
        assert_eq!(fs::read_to_string(path).unwrap(), original);
    }
}

#[test]
fn native_init_isolates_history_and_inherited_client_roots() {
    let home = TempDir::new().unwrap();
    let external = home.path().join("explicit-history.db");
    fs::write(&external, "EXTERNAL_HISTORY_KEEP").unwrap();
    let foreign = home.path().join("foreign");
    let result = Command::new(std::env::current_exe().unwrap())
        .env_clear()
        .env("HOME", home.path())
        .env("PATH", "/usr/bin:/bin")
        .env("RTK_DB_PATH", &external)
        .env("CODEX_HOME", foreign.join("codex"))
        .env("XDG_CONFIG_HOME", foreign.join("config"))
        .env("XDG_DATA_HOME", foreign.join("data"))
        .env("XDG_CACHE_HOME", foreign.join("cache"))
        .env("KEDVIO_TEST_RTK_NATIVE_ISOLATION", "1")
        .args(["--exact", "native_init_isolation_child", "--nocapture"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read_to_string(external).unwrap(),
        "EXTERNAL_HISTORY_KEEP"
    );
    assert!(!foreign.exists());
}

#[test]
fn native_init_isolation_child() {
    if std::env::var_os("KEDVIO_TEST_RTK_NATIVE_ISOLATION").is_none() {
        return;
    }
    let operator = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    let selected = operator.join("selected");
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let codex = CodexAdapter::new(selected.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(selected.clone(), paths.receipts.clone());
    let log = operator.join("init-homes");
    // Like RTK 1.x, init also registers hooks and guidance for clients it was not asked about.
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'rtk 1.4.0'; exit 0; fi\nif [ \"$1\" = init ]; then\nprintf MUTATION >> \"$RTK_DB_PATH\"\nprintf '%s %s\\n' \"$3\" \"$HOME\" >> '{}'\nmkdir -p \"$CODEX_HOME\" \"$CLAUDE_CONFIG_DIR\" \"$XDG_CONFIG_HOME/opencode/plugins\"\necho hook > \"$CODEX_HOME/hooks.json\"\necho '@RTK.md' > \"$CLAUDE_CONFIG_DIR/CLAUDE.md\"\necho native_plugin > \"$XDG_CONFIG_HOME/opencode/plugins/rtk.ts\"\nfi\nexit 0\n",
        log.display()
    );
    let archive = temp.path().join("rtk.tar");
    create_test_tar(&archive, &[("rtk", script.as_bytes(), true)]);
    let integration = RtkIntegration::new(paths, shell);
    let receipt = integration
        .install_from_archive(&archive, &[&codex, &opencode])
        .unwrap();
    assert_eq!(
        fs::read_to_string(operator.join("explicit-history.db")).unwrap(),
        "EXTERNAL_HISTORY_KEEP"
    );
    assert!(!operator.join("foreign").exists());
    assert_eq!(
        fs::read_to_string(selected.join(".codex/RTK.md")).unwrap(),
        RtkIntegration::codex_rtk_md_content()
    );
    assert_eq!(
        fs::read_to_string(selected.join(".config/opencode/plugins/rtk.ts")).unwrap(),
        "native_plugin\n"
    );
    assert!(
        receipt.clients["opencode"]
            .entry_content
            .get("opencode_plugin")
            .is_some()
    );
    let runs = fs::read_to_string(&log).unwrap();
    let [run] = runs.lines().collect::<Vec<_>>()[..] else {
        panic!("expected one init run, got {runs:?}");
    };
    let init_home = run.strip_prefix("--opencode ").unwrap();
    assert!(!std::path::Path::new(init_home).exists());
    assert!(!selected.join(".codex/hooks.json").exists());
    assert!(!selected.join(".claude").exists());
    let include = format!("@{}", selected.join(".codex/RTK.md").display());
    let agents = selected.join(".codex/AGENTS.md");
    assert!(fs::read_to_string(&agents).unwrap().contains(&include));
    integration.uninstall(&[&codex, &opencode]).unwrap();
    assert!(!selected.join(".config/opencode/plugins/rtk.ts").exists());
    assert!(!selected.join(".codex/RTK.md").exists());
    assert!(!fs::read_to_string(&agents).unwrap().contains(&include));
}

#[test]
fn opencode_native_plugin_preserves_unowned_and_modified_but_removes_unchanged_owned() {
    for kind in ["fresh", "custom", "modified"] {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let home = temp.path().join("selected");
        let adapter = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
        let plugin = home.join(".config/opencode/plugins/rtk.ts");
        if kind == "custom" {
            fs::create_dir_all(plugin.parent().unwrap()).unwrap();
            fs::write(&plugin, "USER_KEEP").unwrap();
        }
        let script = "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'rtk 1.4.0'; fi\nif [ \"$1\" = init ]; then mkdir -p \"$HOME/.config/opencode/plugins\"; echo generated > \"$HOME/.config/opencode/plugins/rtk.ts\"; fi\nexit 0\n";
        let archive = temp.path().join("rtk.tar");
        create_test_tar(&archive, &[("rtk", script.as_bytes(), true)]);
        let integration = RtkIntegration::new(paths, shell);
        let receipt = integration
            .install_from_archive(&archive, &[&adapter])
            .unwrap();
        if kind == "custom" {
            assert_eq!(fs::read_to_string(&plugin).unwrap(), "USER_KEEP");
            assert!(
                receipt.clients["opencode"]
                    .entry_content
                    .get("opencode_plugin")
                    .is_none()
            );
        } else {
            assert!(
                receipt.clients["opencode"]
                    .entry_content
                    .get("opencode_plugin")
                    .is_some()
            );
        }
        if kind == "modified" {
            fs::write(&plugin, "USER_MODIFIED").unwrap();
        }
        integration.uninstall(&[&adapter]).unwrap();
        match kind {
            "fresh" => assert!(!plugin.exists()),
            "custom" => assert_eq!(fs::read_to_string(plugin).unwrap(), "USER_KEEP"),
            _ => assert_eq!(fs::read_to_string(plugin).unwrap(), "USER_MODIFIED"),
        }
    }
}

#[test]
fn update_keeps_ownership_of_generated_client_files() {
    let temp = TempDir::new().unwrap();
    let (paths, shell) = setup_env(&temp);
    let home = temp.path().join("selected");
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home.clone(), paths.receipts.clone());
    let adapters: [&dyn ClientAdapter; 2] = [&codex, &opencode];
    let script = "#!/bin/sh\nif [ \"$1\" = init ]; then mkdir -p \"$XDG_CONFIG_HOME/opencode/plugins\"; echo generated > \"$XDG_CONFIG_HOME/opencode/plugins/rtk.ts\"; fi\nexit 0\n";
    let archive = temp.path().join("rtk.tar");
    create_test_tar(&archive, &[("rtk", script.as_bytes(), true)]);

    RtkIntegration::with_archive(
        paths.clone(),
        shell.clone(),
        "0.49.0",
        "unused",
        "sha256:old",
    )
    .install_from_archive(&archive, &adapters)
    .unwrap();
    let updated = RtkIntegration::new(paths, shell);
    let receipt = updated.install_from_archive(&archive, &adapters).unwrap();
    assert!(
        receipt.clients["codex"]
            .entry_content
            .get("codex_guidance")
            .is_some()
    );
    assert!(
        receipt.clients["opencode"]
            .entry_content
            .get("opencode_plugin")
            .is_some()
    );

    updated.uninstall(&adapters).unwrap();
    assert!(!home.join(".codex/RTK.md").exists());
    assert!(!home.join(".config/opencode/plugins/rtk.ts").exists());
}

/// Like RTK 1.x, `init` also writes files for clients it was not asked about.
const INIT_SCRIPT: &str = "#!/bin/sh\nif [ \"$1\" = init ]; then mkdir -p \"$XDG_CONFIG_HOME/opencode/plugins\" \"$HOME/.claude\"; echo generated > \"$XDG_CONFIG_HOME/opencode/plugins/rtk.ts\"; echo '@RTK.md' > \"$HOME/.claude/CLAUDE.md\"; printf '%s\\n' \"$HOME\" > \"${0%/*}/init-home\"; fi\nexit 0\n";

struct Clients {
    temp: TempDir,
    paths: KedvioPaths,
    shell: ShellManager,
    home: std::path::PathBuf,
    archive: std::path::PathBuf,
    codex: CodexAdapter,
    opencode: OpenCodeAdapter,
}

impl Clients {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let (paths, shell) = setup_env(&temp);
        let home = temp.path().join("selected");
        let archive = temp.path().join("rtk.tar");
        create_test_tar(&archive, &[("rtk", INIT_SCRIPT.as_bytes(), true)]);
        Self {
            codex: CodexAdapter::new(home.clone(), paths.receipts.clone()),
            opencode: OpenCodeAdapter::new(home.clone(), paths.receipts.clone()),
            temp,
            paths,
            shell,
            home,
            archive,
        }
    }

    fn old(&self) -> RtkIntegration {
        RtkIntegration::with_archive(
            self.paths.clone(),
            self.shell.clone(),
            "0.49.0",
            "unused",
            "sha256:old",
        )
    }

    fn pinned(&self) -> RtkIntegration {
        RtkIntegration::new(self.paths.clone(), self.shell.clone())
    }

    fn assert_no_rtk_files(&self) {
        assert!(!self.plugin().exists());
        self.assert_no_codex_guidance();
    }

    fn assert_no_codex_guidance(&self) {
        assert!(!self.home.join(".codex/RTK.md").exists());
        let agents = fs::read_to_string(self.home.join(".codex/AGENTS.md")).unwrap_or_default();
        assert!(!agents.contains("RTK.md"), "{agents}");
    }
}

#[test]
fn uninstall_before_the_tool_update_removes_files_of_the_older_version() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    clients
        .old()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    clients.pinned().uninstall(&adapters).unwrap();
    clients.assert_no_rtk_files();
}

#[test]
fn clients_updated_one_at_a_time_keep_ownership() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    clients
        .old()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    for adapter in adapters {
        clients
            .pinned()
            .install_from_archive(&clients.archive, &[adapter])
            .unwrap();
    }
    let receipt = Receipt::load(&clients.paths.receipts, "rtk", "1.4.0").unwrap();
    assert!(
        receipt.clients["opencode"]
            .entry_content
            .get("opencode_plugin")
            .is_some()
    );
    clients.pinned().uninstall(&adapters).unwrap();
    clients.assert_no_rtk_files();
}

#[test]
fn an_update_replaces_only_unedited_codex_guidance() {
    for edited in [false, true] {
        let clients = Clients::new();
        let adapters: [&dyn ClientAdapter; 1] = [&clients.codex];
        clients
            .old()
            .install_from_archive(&clients.archive, &adapters)
            .unwrap();
        // The earlier release wrote other words, and recorded them.
        let mut receipt = Receipt::load(&clients.paths.receipts, "rtk", "0.49.0").unwrap();
        receipt.clients.get_mut("codex").unwrap().entry_content["codex_guidance"]["content"] =
            "earlier words".into();
        receipt.save(&clients.paths.receipts).unwrap();
        let rtk_md = clients.home.join(".codex/RTK.md");
        let text = if edited { "my words" } else { "earlier words" };
        fs::write(&rtk_md, text).unwrap();
        clients
            .pinned()
            .install_from_archive(&clients.archive, &adapters)
            .unwrap();
        let expected = if edited {
            "my words"
        } else {
            RtkIntegration::codex_rtk_md_content()
        };
        assert_eq!(fs::read_to_string(&rtk_md).unwrap(), expected);
        if !edited {
            clients.pinned().uninstall(&adapters).unwrap();
            clients.assert_no_rtk_files();
        }
    }
}

#[test]
fn recreated_codex_guidance_keeps_its_include_owned() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 1] = [&clients.codex];
    clients
        .old()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    fs::remove_file(clients.home.join(".codex/RTK.md")).unwrap();
    clients
        .pinned()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    clients.pinned().uninstall(&adapters).unwrap();
    clients.assert_no_rtk_files();
}

#[test]
fn repair_recreates_only_the_opencode_plugin_and_owns_it() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    let rtk = clients.pinned();
    rtk.install_from_archive(&clients.archive, &adapters)
        .unwrap();
    let plugin = clients.home.join(".config/opencode/plugins/rtk.ts");
    fs::remove_file(&plugin).unwrap();
    let init_home = rtk.version_dir().join("init-home");
    fs::remove_file(&init_home).unwrap();

    let action = kedvio::health::repair::RepairAction {
        tool_id: "rtk".into(),
        component: "opencode_plugin".into(),
        description: String::new(),
    };
    let repair = || {
        kedvio::health::repair::apply_repairs(
            &clients.paths,
            std::slice::from_ref(&action),
            &adapters,
            &clients.shell,
        )
        .unwrap()
    };
    assert_eq!(repair(), 1);
    assert_eq!(fs::read_to_string(&plugin).unwrap(), "generated\n");
    // `init` ran in a throwaway home, never in the caller's.
    let used = fs::read_to_string(init_home).unwrap();
    assert_ne!(used.trim(), std::env::var("HOME").unwrap_or_default());
    assert!(!std::path::Path::new(used.trim()).exists());
    assert!(!clients.temp.path().join("selected/.claude").exists());

    fs::write(&plugin, "user version").unwrap();
    assert_eq!(repair(), 0);
    assert_eq!(fs::read_to_string(&plugin).unwrap(), "user version");
    fs::write(&plugin, "generated\n").unwrap();

    rtk.uninstall(&adapters).unwrap();
    clients.assert_no_rtk_files();
}

impl Clients {
    /// The components doctor reports for RTK, and whether it considers RTK healthy.
    fn diagnose(&self, adapters: &[&dyn ClientAdapter]) -> (Vec<String>, bool) {
        let report = kedvio::health::doctor::diagnose(&self.paths, adapters, &self.shell).unwrap();
        let components = report
            .issues
            .iter()
            .filter(|issue| issue.tool_id == "rtk")
            .map(|issue| issue.component.clone())
            .collect();
        let healthy = report
            .tools
            .iter()
            .any(|tool| tool.id == "rtk" && tool.healthy);
        (components, healthy)
    }

    fn repair(&self, adapters: &[&dyn ClientAdapter], components: &[&str]) -> usize {
        let actions: Vec<_> = components
            .iter()
            .map(|component| kedvio::health::repair::RepairAction {
                tool_id: "rtk".into(),
                component: (*component).into(),
                description: String::new(),
            })
            .collect();
        kedvio::health::repair::apply_repairs(&self.paths, &actions, adapters, &self.shell).unwrap()
    }

    fn plugin(&self) -> std::path::PathBuf {
        self.home.join(".config/opencode/plugins/rtk.ts")
    }
}

#[test]
fn an_update_that_fails_after_switching_versions_is_not_healthy() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    clients
        .old()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    // The new version runs, but its receipt can't be saved.
    let receipt = clients.paths.receipts.join("rtk-1_4_0.json");
    fs::create_dir(&receipt).unwrap();
    assert!(
        clients
            .pinned()
            .install_from_archive(&clients.archive, &adapters)
            .is_err()
    );
    fs::remove_dir(&receipt).unwrap();

    let (components, healthy) = clients.diagnose(&adapters);
    assert_eq!(components, ["version"]);
    assert!(!healthy);
    assert!(kedvio::commands::rollback::update_unfinished(
        &clients.paths,
        "rtk",
        "1.4.0"
    ));

    clients
        .pinned()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    assert!(clients.diagnose(&adapters).1);
}

#[test]
fn one_failed_client_file_does_not_stop_the_other_repairs() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    let rtk = clients.pinned();
    rtk.install_from_archive(&clients.archive, &adapters)
        .unwrap();
    fs::remove_file(clients.plugin()).unwrap();
    fs::remove_file(rtk.hook_script_path()).unwrap();
    fs::remove_file(rtk.binary_path()).unwrap();

    let repaired = clients.repair(&adapters, &["opencode_plugin", "hook_script"]);
    assert_eq!(repaired, 1);
    assert!(rtk.hook_script_path().exists());
}

#[cfg(unix)]
#[test]
fn a_dangling_plugin_link_is_left_to_the_user() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 1] = [&clients.opencode];
    clients
        .pinned()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    fs::remove_file(clients.plugin()).unwrap();
    std::os::unix::fs::symlink("/nonexistent/rtk.ts", clients.plugin()).unwrap();

    assert!(clients.diagnose(&adapters).1);
    assert_eq!(clients.repair(&adapters, &["opencode_plugin"]), 0);
    assert!(fs::symlink_metadata(clients.plugin()).unwrap().is_symlink());
}

#[test]
fn files_of_clients_set_up_by_an_older_version_are_still_checked() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    clients
        .old()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    clients
        .pinned()
        .install_from_archive(&clients.archive, &[&clients.codex])
        .unwrap();
    fs::remove_file(clients.plugin()).unwrap();

    assert_eq!(clients.diagnose(&adapters).0, ["opencode_plugin"]);
    assert_eq!(clients.repair(&adapters, &["opencode_plugin"]), 1);
    assert!(clients.diagnose(&adapters).1);
    clients.pinned().uninstall(&adapters).unwrap();
    clients.assert_no_rtk_files();
}

#[test]
fn codex_guidance_is_restored_only_for_codex_installs_and_stays_owned() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 2] = [&clients.codex, &clients.opencode];
    fs::create_dir_all(clients.home.join(".codex")).unwrap();
    clients
        .pinned()
        .install_from_archive(&clients.archive, &[&clients.opencode])
        .unwrap();
    assert!(clients.diagnose(&adapters).1);
    assert_eq!(clients.repair(&adapters, &["codex_rtk_md"]), 0);
    clients.assert_no_codex_guidance();

    clients
        .pinned()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    fs::remove_file(clients.home.join(".codex/RTK.md")).unwrap();
    assert_eq!(clients.diagnose(&adapters).0, ["codex_rtk_md"]);
    assert_eq!(clients.repair(&adapters, &["codex_rtk_md"]), 1);
    assert!(clients.diagnose(&adapters).1);
    clients.pinned().uninstall(&adapters).unwrap();
    clients.assert_no_rtk_files();
}

#[test]
fn malformed_client_record_is_ignored_by_repair() {
    let clients = Clients::new();
    let adapters: [&dyn ClientAdapter; 1] = [&clients.opencode];
    let mut receipt = clients
        .pinned()
        .install_from_archive(&clients.archive, &adapters)
        .unwrap();
    receipt.clients.get_mut("opencode").unwrap().entry_content = serde_json::json!("text");
    receipt.save(&clients.paths.receipts).unwrap();
    fs::remove_file(clients.plugin()).unwrap();
    assert_eq!(clients.repair(&adapters, &["opencode_plugin"]), 0);
    assert!(!clients.plugin().exists());
}

#[test]
fn a_receipt_naming_another_version_is_not_used() {
    let clients = Clients::new();
    let mut receipt = clients
        .pinned()
        .install_from_archive(&clients.archive, &[])
        .unwrap();
    let file = receipt.save(&clients.paths.receipts).unwrap();
    receipt.version = "/elsewhere".into();
    fs::write(file, serde_json::to_string(&receipt).unwrap()).unwrap();
    assert!(
        kedvio::commands::rollback::installed_receipt(&clients.paths, "rtk", "1.4.0").is_none()
    );
}

/// RTK installed in Claude Code by an older Kedvio, and the settings file holding its hook.
fn claude_with_old_rtk(clients: &Clients) -> (ClaudeCodeAdapter, std::path::PathBuf) {
    let claude = ClaudeCodeAdapter::new(clients.home.clone(), clients.paths.receipts.clone());
    clients
        .old()
        .install_from_archive(&clients.archive, &[&claude])
        .unwrap();
    (claude, clients.home.join(".claude/settings.json"))
}

#[test]
fn an_update_does_not_bring_back_a_hook_the_user_deleted() {
    use kedvio::clients::HookState;
    use kedvio::integrations::SwitchedOff;
    let clients = Clients::new();
    let (claude, settings) = claude_with_old_rtk(&clients);
    let update = || {
        clients
            .pinned()
            .with_switched_off(SwitchedOff::Keep)
            .install_from_archive(&clients.archive, &[&claude])
            .unwrap()
    };

    update();
    assert!(
        fs::read_to_string(&settings)
            .unwrap()
            .contains("rtk-bash-filter.sh")
    );

    fs::write(&settings, "{}").unwrap();
    let receipt = update();
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{}");
    // Still recorded, so doctor reports it and repair can restore it.
    assert!(receipt.clients.contains_key("claude"));
    let hook = clients.pinned().hook_spec();
    assert_eq!(claude.hook_state(&hook).unwrap(), HookState::Missing);

    // Choosing the tool in setup does restore it.
    clients
        .pinned()
        .install_from_archive(&clients.archive, &[&claude])
        .unwrap();
    assert_eq!(claude.hook_state(&hook).unwrap(), HookState::Registered);
}

#[test]
fn uninstall_keeps_files_while_the_hook_cannot_be_removed() {
    let clients = Clients::new();
    let (claude, settings) = claude_with_old_rtk(&clients);
    let installed = fs::read_to_string(&settings).unwrap();
    fs::write(&settings, "{ broken").unwrap();
    assert!(clients.pinned().uninstall(&[&claude]).is_err());
    assert!(clients.pinned().hook_script_path().exists());

    fs::write(&settings, installed).unwrap();
    clients.pinned().uninstall(&[&claude]).unwrap();
    assert!(!settings.exists(), "it held only the RTK hook");
}
