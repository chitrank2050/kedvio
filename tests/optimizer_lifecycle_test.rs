//! Comprehensive deterministic failure and lifecycle tests for the output optimizer.
//!
//! Validates that all error and edge conditions fail open without blocking tool
//! execution, emitting no replacement output, preserving user modifications, and
//! retaining ledger receipts for inspection when cleanup is incomplete.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::process::Command;

use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, HookSpec};
use kedvio::core::paths::KedvioPaths;
use kedvio::optimizer::{MAX_HOOK_PAYLOAD_BYTES, run_claude_hook};
use tempfile::TempDir;

struct TestHarness {
    _temp: TempDir,
    paths: KedvioPaths,
    client_home: PathBuf,
    adapter: ClaudeCodeAdapter,
    hook_spec: HookSpec,
}

impl TestHarness {
    fn new() -> Self {
        let temp = TempDir::new().expect("tempdir");
        let client_home = temp.path().join("home");
        fs::create_dir_all(&client_home).expect("client home");
        let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
        paths.ensure_dirs().expect("ensure dirs");
        let adapter = ClaudeCodeAdapter::new(client_home.clone(), paths.receipts.clone());
        let hook_spec = HookSpec {
            id: "kedvio-output-optimizer".into(),
            name: "Kedvio experimental output optimizer".into(),
            version: "0.1.0".into(),
            client: "claude".into(),
            matcher: "Bash".into(),
            event: "PostToolUse".into(),
            command: "kedvio optimize-hook".into(),
            timeout: Some(2),
        };
        Self {
            _temp: temp,
            paths,
            client_home,
            adapter,
            hook_spec,
        }
    }

    fn enable_optimizer(&self) {
        fs::write(&self.paths.optimizer_enabled, b"enabled\n").expect("enable marker");
    }

    fn optimizer_receipt(&self) -> PathBuf {
        self.paths
            .receipts
            .join("claude_code_hook_kedvio-output-optimizer.json")
    }

    fn settings_path(&self) -> PathBuf {
        self.client_home.join(".claude/settings.json")
    }
}

struct FailingWriter;

impl Write for FailingWriter {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "simulated broken pipe",
        ))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "simulated broken pipe",
        ))
    }
}

#[test]
fn test_disabled_by_default_emits_no_replacement() {
    let harness = TestHarness::new();
    let payload = br#"{"tool_name":"Bash","tool_response":{"stdout":"warning: test\nwarning: test\nwarning: test\n"}}"#;
    let mut output = Vec::new();
    run_claude_hook(&harness.paths, Cursor::new(payload), &mut output);
    assert!(
        output.is_empty(),
        "must emit no replacement when optimizer is disabled"
    );
}

#[test]
fn test_oversized_payload_emits_no_replacement() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    // Payload exactly MAX_HOOK_PAYLOAD_BYTES + 1
    let oversized = vec![b'a'; MAX_HOOK_PAYLOAD_BYTES + 1];
    let mut output = Vec::new();
    run_claude_hook(&harness.paths, Cursor::new(oversized), &mut output);
    assert!(
        output.is_empty(),
        "must emit no replacement for oversized payloads"
    );
}

#[test]
fn test_malformed_payloads_emit_no_replacement_and_fail_open() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    let malformed_cases: &[&[u8]] = &[
        b"",
        b"{",
        b"{\"tool_name\":",
        b"not json at all",
        br#"{"tool_name": 123}"#,
        br#"{"tool_name": "Bash", "tool_response": null}"#,
        br#"{"tool_name": "Bash", "tool_response": "not-an-object"}"#,
        br#"{"tool_name": "Bash", "tool_response": {}}"#,
        br#"{"tool_name": "Bash", "tool_response": {"stdout": null}}"#,
        br#"{"tool_name": "Bash", "tool_response": {"stdout": 42}}"#,
        br#"{"tool_name": "Bash", "tool_response": {"stdout": []}}"#,
    ];

    for (index, payload) in malformed_cases.iter().enumerate() {
        let mut output = Vec::new();
        run_claude_hook(&harness.paths, Cursor::new(payload), &mut output);
        assert!(
            output.is_empty(),
            "case {} must emit no replacement and fail open",
            index
        );
    }
}

#[test]
fn test_non_bash_events_emit_no_replacement() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    let non_bash_cases = [
        "Read",
        "Write",
        "Edit",
        "Glob",
        "Grep",
        "mcp__context7__query",
        "",
    ];

    for tool in non_bash_cases {
        let payload = serde_json::json!({
            "tool_name": tool,
            "tool_response": {
                "stdout": "warning: same line\nwarning: same line\nwarning: same line\n"
            }
        });
        let encoded = serde_json::to_vec(&payload).expect("json");
        let mut output = Vec::new();
        run_claude_hook(&harness.paths, Cursor::new(encoded), &mut output);
        assert!(
            output.is_empty(),
            "non-Bash tool '{}' must emit no replacement",
            tool
        );
    }
}

#[test]
fn test_unique_and_unfoldable_output_emits_no_replacement() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    let cases = [
        "unique line 1\nunique line 2\nunique line 3\n",
        "short\nshort\n", // replacement with [repeated 2 times] is longer than original
        "Downloading 50%\rDownloading 100%\nDone\n", // carriage return progress bar
    ];

    for case in cases {
        let payload = serde_json::json!({
            "tool_name": "Bash",
            "tool_response": {
                "stdout": case
            }
        });
        let encoded = serde_json::to_vec(&payload).expect("json");
        let mut output = Vec::new();
        run_claude_hook(&harness.paths, Cursor::new(encoded), &mut output);
        assert!(
            output.is_empty(),
            "unfoldable output must emit no replacement"
        );
    }
}

#[test]
fn test_write_failure_fails_open_without_panic() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_response": {
            "stdout": "warning: test line\n".repeat(20)
        }
    });
    let encoded = serde_json::to_vec(&payload).expect("json");
    let writer = FailingWriter;
    // Must complete cleanly without panic
    run_claude_hook(&harness.paths, Cursor::new(encoded), writer);
}

#[test]
fn test_lifecycle_enable_disable_clean() {
    let harness = TestHarness::new();

    // 1. Install and enable hook
    kedvio::commands::optimize::enable_with(&harness.paths, &harness.adapter, &harness.hook_spec)
        .expect("enable optimizer");

    assert!(harness.paths.optimizer_enabled.is_file());
    assert!(harness.optimizer_receipt().is_file());
    let settings_text = fs::read_to_string(harness.settings_path()).expect("read settings");
    assert!(settings_text.contains("kedvio optimize-hook"));

    // 2. Disable hook cleanly
    kedvio::commands::optimize::disable_with(&harness.paths, &harness.adapter, &harness.hook_spec)
        .expect("disable optimizer");

    assert!(!harness.paths.optimizer_enabled.exists());
    assert!(!harness.optimizer_receipt().exists());
    let settings_text = fs::read_to_string(harness.settings_path()).expect("read settings");
    assert!(!settings_text.contains("kedvio optimize-hook"));
}

#[test]
fn test_lifecycle_customized_hook_preserves_user_edits_and_retains_receipt() {
    let harness = TestHarness::new();

    // 1. Initial install and enable
    kedvio::commands::optimize::enable_with(&harness.paths, &harness.adapter, &harness.hook_spec)
        .expect("initial enable");

    // 2. User edits hook command in settings.json
    let mut settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(harness.settings_path()).expect("read settings"))
            .expect("parse settings");
    settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"] =
        serde_json::json!("nice kedvio optimize-hook --flag");
    fs::write(
        harness.settings_path(),
        serde_json::to_string(&settings).expect("serialize"),
    )
    .expect("write customized settings");

    // 3. Re-enabling must fail, keeping optimizer disabled and preserving edits
    let enable_again = kedvio::commands::optimize::enable_with(
        &harness.paths,
        &harness.adapter,
        &harness.hook_spec,
    );
    assert!(
        enable_again.is_err(),
        "re-enable must reject customized hook"
    );
    assert!(!harness.paths.optimizer_enabled.exists());

    // 4. Disable must report an error, clear marker, and retain receipt
    let disable_result = kedvio::commands::optimize::disable_with(
        &harness.paths,
        &harness.adapter,
        &harness.hook_spec,
    );
    assert!(
        disable_result.is_err(),
        "disabling customized hook must report incomplete cleanup"
    );

    // Marker is cleared to prevent active optimization
    assert!(!harness.paths.optimizer_enabled.exists());

    // Receipt must be retained for manual inspection
    assert!(
        harness.optimizer_receipt().is_file(),
        "receipt must be retained when live hook was customized"
    );

    // User's customized command must be preserved in settings.json
    let settings_after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(harness.settings_path()).expect("read settings"))
            .expect("parse settings");
    assert_eq!(
        settings_after["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
        "nice kedvio optimize-hook --flag"
    );
}

#[test]
fn test_lifecycle_missing_hook_entry_on_removal_is_safe() {
    let harness = TestHarness::new();

    // 1. Initial install
    harness
        .adapter
        .install_hook(&harness.hook_spec)
        .expect("install hook");

    // 2. User manually deletes settings.json
    fs::remove_file(harness.settings_path()).expect("delete settings");

    // 3. remove_hook should handle missing file/entry safely
    let result = harness.adapter.remove_hook(&harness.hook_spec);
    assert!(result.is_ok(), "removing already-missing hook must succeed");
    assert!(!harness.optimizer_receipt().exists());
}

#[test]
fn test_spawned_cli_failure_paths_do_not_block_and_exit_zero() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    let exe = env!("CARGO_BIN_EXE_kedvio");

    // Malformed JSON input via CLI
    let mut child = Command::new(exe)
        .arg("optimize-hook")
        .env("KEDVIO_ROOT", &harness.paths.root)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn kedvio optimize-hook");

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(b"not json at all\n")
            .expect("write malformed stdin");
    }

    let output = child.wait_with_output().expect("wait for child");
    assert!(
        output.status.success(),
        "optimizer hook must exit 0 on malformed input to avoid blocking tool execution"
    );
    assert!(
        output.stdout.is_empty(),
        "must emit no replacement on malformed input"
    );
}

#[test]
fn test_uninstall_clean_removes_hook_and_receipt() {
    let harness = TestHarness::new();

    // 1. Enable optimizer
    kedvio::commands::optimize::enable_with(&harness.paths, &harness.adapter, &harness.hook_spec)
        .expect("enable optimizer");

    assert!(harness.paths.optimizer_enabled.is_file());
    assert!(harness.optimizer_receipt().is_file());

    // 2. Run uninstall
    let adapters: Vec<&dyn ClientAdapter> = vec![&harness.adapter];
    let result = kedvio::commands::optimize::uninstall(&harness.paths, &adapters);
    assert!(result.is_ok(), "clean uninstall must succeed");

    assert!(!harness.paths.optimizer_enabled.exists());
    assert!(!harness.optimizer_receipt().exists());
    let settings_text = fs::read_to_string(harness.settings_path()).expect("read settings");
    assert!(!settings_text.contains("kedvio optimize-hook"));
}

#[test]
fn test_uninstall_customized_preserves_user_edits_and_finishes() {
    let harness = TestHarness::new();

    // 1. Enable optimizer
    kedvio::commands::optimize::enable_with(&harness.paths, &harness.adapter, &harness.hook_spec)
        .expect("enable optimizer");

    // 2. User modifies the hook command
    let mut settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(harness.settings_path()).expect("read settings"))
            .expect("parse settings");
    settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"] =
        serde_json::json!("nice kedvio optimize-hook");
    fs::write(
        harness.settings_path(),
        serde_json::to_string(&settings).expect("serialize"),
    )
    .expect("write settings");

    // 3. Run uninstall
    let adapters: Vec<&dyn ClientAdapter> = vec![&harness.adapter];
    let result = kedvio::commands::optimize::uninstall(&harness.paths, &adapters);
    assert!(result.is_ok(), "an edited hook is kept, not a failure");

    // Marker is cleared and the user edit is retained
    assert!(!harness.paths.optimizer_enabled.exists());
    let settings_after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(harness.settings_path()).expect("read settings"))
            .expect("parse settings");
    assert_eq!(
        settings_after["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
        "nice kedvio optimize-hook"
    );
}

#[test]
fn test_metrics_disabled_and_enabled_paths() {
    let harness = TestHarness::new();
    harness.enable_optimizer();

    let payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_response": {
            "stdout": "warning: duplicate line\nwarning: duplicate line\nwarning: duplicate line\n",
            "stderr": "",
            "interrupted": false
        },
        "tool_input": {
            "command": "secret_internal_command --key secret123"
        }
    });
    let encoded = serde_json::to_vec(&payload).expect("json");

    // 1. Metrics disabled by default: emits replacement, no metrics file created
    let mut output = Vec::new();
    run_claude_hook(&harness.paths, Cursor::new(&encoded), &mut output);
    assert!(!output.is_empty(), "replacement must be emitted");
    let replacement: serde_json::Value =
        serde_json::from_slice(&output).expect("valid replacement JSON");
    assert!(
        replacement["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
            .as_str()
            .expect("stdout")
            .contains("[repeated 3 times]")
    );
    // Crucial safety check: command arguments / sensitive input must NEVER leak into output
    assert!(
        !serde_json::to_string(&replacement)
            .expect("str")
            .contains("secret123")
    );
    assert!(
        !harness.paths.metrics.exists(),
        "metrics ledger must not be created when recording is disabled"
    );

    // 2. Metrics enabled: verify recording flag is checked and aggregate event is persisted without leaking raw content
    kedvio::metrics::MetricsLedger::set_recording_enabled(
        &harness.paths.metrics,
        &harness.paths.metrics_lock,
        true,
    )
    .expect("enable metrics");
    assert!(
        kedvio::metrics::MetricsLedger::recording_enabled(
            &harness.paths.metrics,
            &harness.paths.metrics_lock
        )
        .expect("check metrics")
    );

    let exe = env!("CARGO_BIN_EXE_kedvio");
    let mut child = Command::new(exe)
        .arg("optimize-hook")
        .env("KEDVIO_ROOT", &harness.paths.root)
        .env("KEDVIO_METRICS_BIN", exe)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn kedvio optimize-hook");

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&encoded).expect("write hook stdin");
    }

    let result = child.wait_with_output().expect("wait for optimize-hook");
    assert!(
        result.status.success(),
        "optimize-hook must exit successfully"
    );
    assert!(
        !result.stdout.is_empty(),
        "replacement must be emitted when metrics enabled"
    );

    // Bounded poll for async metrics-record subprocess to persist the aggregate event
    let start = std::time::Instant::now();
    let mut persisted_ledger = None;
    while start.elapsed() < std::time::Duration::from_secs(3) {
        if harness.paths.metrics.exists() {
            if let Ok(ledger) = kedvio::metrics::MetricsLedger::load(&harness.paths.metrics) {
                if !ledger.events.is_empty() {
                    persisted_ledger = Some(ledger);
                    break;
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }

    let ledger = persisted_ledger.expect("metrics event must be persisted to ledger within 3s");
    assert_eq!(
        ledger.events.len(),
        1,
        "exactly one aggregate event should be recorded"
    );
    let event = &ledger.events[0];
    assert_eq!(event.source, "optimizer");
    assert_eq!(event.tool.as_deref(), Some("bash"));
    assert_eq!(event.client, "claude");
    assert_eq!(event.command_category.as_deref(), Some("shell"));
    assert!(
        event.input_bytes > event.output_bytes,
        "input bytes ({}) must exceed output bytes ({})",
        event.input_bytes,
        event.output_bytes
    );

    // Verify privacy: raw metrics file must NEVER contain command arguments, secrets, or output content
    let raw_metrics = fs::read_to_string(&harness.paths.metrics).expect("read metrics file");
    assert!(!raw_metrics.contains("secret123"));
    assert!(!raw_metrics.contains("secret_internal_command"));
    assert!(!raw_metrics.contains("warning: duplicate line"));
}

#[test]
fn test_opencode_optimizer_plugin_lifecycle() {
    let temp = TempDir::new().expect("tempdir");
    let client_home = temp.path().join("home");
    fs::create_dir_all(&client_home).expect("create client home");

    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().expect("ensure dirs");

    let adapter =
        kedvio::clients::OpenCodeAdapter::new(client_home.clone(), paths.receipts.clone());
    let addon = kedvio::commands::optimize::opencode_optimizer_plugin_addon();

    // 1. Enable OpenCode optimizer plugin
    let enable_result = kedvio::commands::optimize::enable_opencode_with(&paths, &adapter, &addon);
    assert!(
        enable_result.is_ok(),
        "enabling OpenCode optimizer must succeed"
    );
    assert!(
        paths.optimizer_enabled.is_file(),
        "optimizer_enabled marker must exist"
    );

    let plugin_file = adapter.plugin_path(&addon.id);
    assert!(
        plugin_file.is_file(),
        "optimizer plugin file must exist in ~/.config/opencode/plugins"
    );
    let content = fs::read_to_string(&plugin_file).expect("read plugin file");
    assert!(content.contains("foldRepeatedLines"));
    assert!(content.contains("tool"));

    // 2. Disable OpenCode optimizer plugin
    assert!(adapter.remove_plugin(&addon).is_ok());
    assert!(!plugin_file.exists(), "plugin file must be removed");
}

/// An update of Kedvio leaves the plugin it wrote before in place, so doctor has to notice it.
#[test]
fn doctor_notices_and_repairs_an_outdated_opencode_plugin() {
    let temp = tempfile::tempdir().expect("temp");
    let home = temp.path().join("home");
    let root = temp.path().join("state");
    fs::create_dir(&home).expect("home");
    let run = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(args)
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &root)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .expect("run");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let noticed = || run(&["doctor", "--json"]).contains("another version of Kedvio");
    run(&["optimize", "enable", "--client", "opencode"]);
    let plugin = home.join(".config/opencode/plugins/kedvio-output-optimizer.js");
    let receipt = root.join("receipts/opencode_plugin_kedvio-output-optimizer.json");
    let current = fs::read_to_string(&plugin).expect("plugin");
    assert!(!noticed(), "a current plugin is fine");

    // Bound to another executable, but the same code: not outdated.
    let write_owned = |source: &str| {
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&receipt).expect("receipt")).expect("json");
        value["plugin_ref"] = source.into();
        fs::write(&receipt, value.to_string()).expect("receipt");
        fs::write(&plugin, source).expect("plugin");
    };
    let (_, rest) = current.split_once("KEDVIO_MANAGED_BIN = ").expect("bin");
    let (_, rest) = rest.split_once('\n').expect("line");
    let (head, _) = current.split_once("KEDVIO_MANAGED_BIN = ").expect("bin");
    write_owned(&format!(
        "{head}KEDVIO_MANAGED_BIN = \"/opt/kedvio\";\n{rest}"
    ));
    assert!(!noticed(), "another executable is not another version");

    let old = current.replace("optimizeOutput", "olderOptimizeOutput");
    write_owned(&old);
    assert!(noticed());
    run(&["repair", "--tool", "optimizer", "--yes"]);
    assert!(fs::read_to_string(&plugin).expect("plugin") == current);
    assert!(!noticed());

    // Edited by hand: left alone.
    let edited = format!("{current}// mine\n");
    fs::write(&plugin, &edited).expect("edit");
    assert!(!noticed());
    run(&["repair", "--tool", "optimizer", "--yes"]);
    assert!(fs::read_to_string(&plugin).expect("plugin") == edited);
}

/// Repair waits for an answer, and the plugin can be edited or turned off in the meantime.
#[test]
fn repair_leaves_an_opencode_plugin_that_changed_since_the_plan() {
    use kedvio::health::repair::{RepairAction, apply_repairs};
    let temp = tempfile::tempdir().expect("temp");
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    paths.ensure_dirs().expect("dirs");
    let adapter =
        kedvio::clients::OpenCodeAdapter::new(temp.path().join("home"), paths.receipts.clone());
    let shell = kedvio::clients::shell::ShellManager::from_paths(&paths).expect("shell");
    let plugin = adapter.plugin_path("kedvio-output-optimizer");
    let mut old = kedvio::commands::optimize::opencode_optimizer_plugin_addon();
    old.plugin_ref = Some("// an older version\n".into());
    let action = RepairAction {
        tool_id: "optimizer".into(),
        component: "opencode_plugin".into(),
        description: String::new(),
    };
    let repair = || {
        let actions = std::slice::from_ref(&action);
        apply_repairs(&paths, actions, &[&adapter], &shell).expect("repair")
    };
    adapter.install_plugin(&old).expect("install");
    fs::write(&paths.optimizer_enabled, b"enabled\n").expect("enable");

    fs::write(&plugin, "// an older version\n// MY EDIT\n").expect("edit");
    assert_eq!(repair(), 0);
    assert!(
        fs::read_to_string(&plugin)
            .expect("plugin")
            .contains("MY EDIT")
    );

    adapter.install_plugin(&old).expect("install");
    fs::remove_file(&paths.optimizer_enabled).expect("disable");
    assert_eq!(repair(), 0);

    fs::write(&paths.optimizer_enabled, b"enabled\n").expect("enable");
    assert_eq!(repair(), 1);
    assert!(
        !fs::read_to_string(&plugin)
            .expect("plugin")
            .contains("an older version")
    );
    let kept = fs::read_dir(&paths.backups).expect("backups").any(|entry| {
        fs::read_to_string(entry.expect("entry").path())
            .is_ok_and(|text| text == "// an older version\n")
    });
    assert!(kept, "the replaced plugin is backed up");
}

/// Replaces the hooks in settings with one the user wrote, on the event Kedvio's hook used.
fn leave_only_a_user_hook(harness: &TestHarness) -> String {
    let settings = r#"{"hooks":{"PostToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"my-own-hook"}]}]}}"#;
    fs::write(harness.settings_path(), settings).unwrap();
    settings.into()
}

#[test]
fn a_removed_hook_is_put_back_beside_the_users_own() {
    use kedvio::clients::shell::ShellManager;
    use kedvio::health::{doctor::diagnose, repair};
    let harness = TestHarness::new();
    let (paths, adapter) = (&harness.paths, &harness.adapter);
    kedvio::commands::optimize::enable_with(paths, adapter, &harness.hook_spec).unwrap();
    leave_only_a_user_hook(&harness);

    let adapters: Vec<&dyn ClientAdapter> = vec![adapter];
    let shell = ShellManager::with_targets(vec![]);
    let planned = repair::plan_repairs(&diagnose(paths, &adapters, &shell).unwrap());
    let planned = repair::scope_repairs(planned, Some("optimizer"));
    assert_eq!(planned.len(), 1);
    let fixed = repair::apply_repairs(paths, &planned, &adapters, &shell).unwrap();

    let settings = fs::read_to_string(harness.settings_path()).unwrap();
    assert!(settings.contains("optimize-hook"), "{settings}");
    assert!(settings.contains("my-own-hook"), "{settings}");
    assert_eq!(fixed, 1);
    let after = diagnose(paths, &adapters, &shell).unwrap();
    assert!(
        after
            .issues
            .iter()
            .all(|issue| issue.tool_id != "optimizer")
    );
}

#[test]
fn repair_does_not_count_a_hook_the_user_edited() {
    use kedvio::clients::shell::ShellManager;
    use kedvio::health::repair::{RepairAction, apply_repairs};
    let harness = TestHarness::new();
    let (paths, adapter) = (&harness.paths, &harness.adapter);
    kedvio::commands::optimize::enable_with(paths, adapter, &harness.hook_spec).unwrap();
    let edited = fs::read_to_string(harness.settings_path())
        .unwrap()
        .replace("\"Bash\"", "\"Bash|Task\"");
    fs::write(harness.settings_path(), &edited).unwrap();

    // The edit happened after the repair was planned.
    let action = RepairAction {
        tool_id: "optimizer".into(),
        component: "claude_hook".into(),
        description: String::new(),
    };
    let shell = ShellManager::with_targets(vec![]);
    let fixed = apply_repairs(paths, &[action], &[adapter], &shell).unwrap();

    assert_eq!(fixed, 0);
    assert_eq!(fs::read_to_string(harness.settings_path()).unwrap(), edited);
}

#[test]
fn uninstall_finishes_when_the_hook_is_already_gone() {
    let harness = TestHarness::new();
    kedvio::commands::optimize::enable_with(&harness.paths, &harness.adapter, &harness.hook_spec)
        .unwrap();
    let settings = leave_only_a_user_hook(&harness);

    kedvio::commands::optimize::uninstall(&harness.paths, &[&harness.adapter]).unwrap();

    assert!(!harness.optimizer_receipt().exists());
    assert_eq!(
        fs::read_to_string(harness.settings_path()).unwrap(),
        settings
    );
}

#[test]
fn a_users_own_hook_with_the_same_time_limit_is_not_ours() {
    use kedvio::clients::HookState;
    let harness = TestHarness::new();
    harness.adapter.install_hook(&harness.hook_spec).unwrap();
    let own = r#"{"hooks":{"PostToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"mine","timeout":2}]}]}}"#;
    fs::write(harness.settings_path(), own).unwrap();
    assert_eq!(
        harness.adapter.hook_state(&harness.hook_spec).unwrap(),
        HookState::Missing
    );
}

/// What `optimize enable` writes for each client, and one edit a user could make to it.
const WRITTEN: [(&str, &str, &str, &str); 3] = [
    (
        "claude",
        ".claude/settings.json",
        "env KEDVIO_ROOT",
        "nice env KEDVIO_ROOT",
    ),
    (
        "opencode",
        ".config/opencode/plugins/kedvio-output-optimizer.js",
        "function optimizeOutput",
        "// mine\nfunction optimizeOutput",
    ),
    ("codex", ".codex/AGENTS.md", "150 lines", "300 lines"),
];

/// Runs the built program in a throwaway home with no client programs on `PATH`.
fn kedvio_in(home: &std::path::Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(args)
        .env("HOME", home)
        .env("KEDVIO_ROOT", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&text).into(),
    )
}

fn optimizer_issues(home: &std::path::Path) -> Vec<(String, bool)> {
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["doctor", "--json"])
        .env("HOME", home)
        .env("KEDVIO_ROOT", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    report["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|issue| issue["tool_id"] == "optimizer")
        .map(|issue| {
            (
                issue["kind"].as_str().unwrap().to_string(),
                issue["repairable"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[test]
fn doctor_mentions_edited_optimizer_content_as_advice() {
    for (client, file, from, to) in WRITTEN {
        let home = TempDir::new().unwrap();
        assert!(kedvio_in(home.path(), &["optimize", "enable", "--client", client]).0);
        assert_eq!(optimizer_issues(home.path()), [], "{client}");
        let path = home.path().join(file);
        let edited = fs::read_to_string(&path).unwrap().replace(from, to);
        fs::write(&path, &edited).unwrap();

        let advice = [("UserModified".to_string(), false)];
        assert_eq!(optimizer_issues(home.path()), advice, "{client}");
        let (_, text) = kedvio_in(home.path(), &["doctor"]);
        let (issues, advisories) = text.split_once("Advisories:").expect(&text);
        assert!(advisories.contains("You changed this"), "{text}");
        assert!(!issues.contains("You changed this"), "{text}");
        // Turning the optimizer off keeps the edit, and doctor still doesn't call it a fault.
        let (off, text) = kedvio_in(home.path(), &["optimize", "disable"]);
        assert!(!off, "{client}: {text}");
        assert_eq!(fs::read_to_string(&path).unwrap(), edited, "{client}");
        assert_eq!(optimizer_issues(home.path()), advice, "{client}");
    }
}

#[test]
fn uninstall_keeps_and_names_edited_optimizer_content() {
    for (client, file, from, to) in WRITTEN {
        let home = TempDir::new().unwrap();
        assert!(kedvio_in(home.path(), &["optimize", "enable", "--client", client]).0);
        let path = home.path().join(file);
        let edited = fs::read_to_string(&path).unwrap().replace(from, to);
        fs::write(&path, &edited).unwrap();

        let (finished, text) = kedvio_in(home.path(), &["uninstall", "--yes"]);

        assert!(finished, "{client}: {text}");
        assert!(text.contains("kept"), "{client}: {text}");
        assert_eq!(fs::read_to_string(&path).unwrap(), edited, "{client}");
        assert!(!home.path().join("state").exists(), "{client}");
    }
}

#[test]
fn uninstall_keeps_codex_guidance_with_a_missing_end_marker() {
    let home = TempDir::new().unwrap();
    assert!(kedvio_in(home.path(), &["optimize", "enable", "--client", "codex"]).0);
    let path = home.path().join(".codex/AGENTS.md");
    let whole = fs::read_to_string(&path).unwrap();
    for marker in [
        "<!-- END KEDVIO TOOL optimizer -->",
        "<!-- END KEDVIO MANAGED -->",
    ] {
        let edited = whole.replace(marker, "");
        fs::write(&path, &edited).unwrap();
        let (finished, text) = kedvio_in(home.path(), &["uninstall", "--yes"]);
        assert!(finished && text.contains("kept"), "{text}");
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    }
}

#[test]
fn disabling_an_optimizer_that_is_already_gone_succeeds() {
    for (client, file, _, _) in WRITTEN {
        let home = TempDir::new().unwrap();
        assert!(kedvio_in(home.path(), &["optimize", "enable", "--client", client]).0);
        let path = home.path().join(file);
        let own = (client == "claude").then_some(
            r#"{"hooks":{"PostToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"mine"}]}]}}"#,
        );
        match own {
            Some(own) => fs::write(&path, own).unwrap(),
            None => fs::remove_file(&path).unwrap(),
        }

        let (off, text) = kedvio_in(home.path(), &["optimize", "disable", "--client", client]);

        assert!(off, "{client}: {text}");
        let state = home.path().join("state");
        assert!(!state.join("optimizer.enabled").exists(), "{client}");
        assert_eq!(optimizer_issues(home.path()), [], "{client}");
        if let Some(own) = own {
            assert_eq!(fs::read_to_string(&path).unwrap(), own);
        }
        // It can be turned on again without a repair.
        let (on, text) = kedvio_in(home.path(), &["optimize", "enable", "--client", client]);
        assert!(on, "{client}: {text}");
    }
}
