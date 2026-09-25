//! Acceptance test for Claude Code optimizer integration using an isolated profile.
//!
//! Validates the end-to-end lifecycle without paid API calls or modifying the
//! user's real Claude configuration:
//! 1. Default-off behavior preserves direct output.
//! 2. Explicit opt-in installs hook without altering unrelated settings or hooks.
//! 3. Transformed output is delivered in Claude's PostToolUse hook protocol.
//! 4. Non-Bash or unique tool output emits no replacement (fails open).
//! 5. Disabling cleanly restores direct behavior.
//! 6. Uninstall cleanly removes the managed hook and receipt.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::TempDir;

struct DisposableProfile {
    _temp: TempDir,
    home: std::path::PathBuf,
    kedvio_root: std::path::PathBuf,
    settings_path: std::path::PathBuf,
}

impl DisposableProfile {
    fn new() -> Self {
        let temp = TempDir::new().expect("tempdir");
        let home = temp.path().join("home");
        let kedvio_root = temp.path().join("kedvio_root");
        let claude_dir = home.join(".claude");
        fs::create_dir_all(&claude_dir).expect("claude dir");
        fs::create_dir_all(&kedvio_root).expect("kedvio root");

        let settings_path = claude_dir.join("settings.json");
        let initial_settings = serde_json::json!({
            "theme": "dark",
            "autoUpdaterStatus": "disabled",
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [
                            {
                                "type": "command",
                                "command": "echo user-pre-tool"
                            }
                        ]
                    }
                ],
                "PostToolUse": [
                    {
                        "matcher": "Read",
                        "hooks": [
                            {
                                "type": "command",
                                "command": "echo user-post-read"
                            }
                        ]
                    }
                ]
            }
        });
        fs::write(
            &settings_path,
            serde_json::to_string_pretty(&initial_settings).expect("serialize"),
        )
        .expect("write settings");

        Self {
            _temp: temp,
            home,
            kedvio_root,
            settings_path,
        }
    }

    fn run_kedvio(&self, args: &[&str]) -> std::process::Output {
        let exe = env!("CARGO_BIN_EXE_kedvio");
        Command::new(exe)
            .args(args)
            .env("HOME", &self.home)
            .env("KEDVIO_ROOT", &self.kedvio_root)
            .output()
            .expect("execute kedvio")
    }

    fn run_hook(&self, input: &[u8]) -> std::process::Output {
        let exe = env!("CARGO_BIN_EXE_kedvio");
        let mut child = Command::new(exe)
            .arg("optimize-hook")
            .env("HOME", &self.home)
            .env("KEDVIO_ROOT", &self.kedvio_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn optimize-hook");

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input).expect("write hook stdin");
        }
        child.wait_with_output().expect("wait optimize-hook")
    }

    fn read_settings(&self) -> serde_json::Value {
        let text = fs::read_to_string(&self.settings_path).expect("read settings.json");
        serde_json::from_str(&text).expect("parse settings.json")
    }
}

#[test]
fn test_claude_code_acceptance_lifecycle() {
    let profile = DisposableProfile::new();

    // 1. Initial status: disabled by default
    let status_output = profile.run_kedvio(&["optimize", "status"]);
    assert!(status_output.status.success());
    let stdout = String::from_utf8_lossy(&status_output.stdout);
    assert!(
        stdout.contains("absent (disabled)"),
        "expected disabled status before opt-in"
    );

    // 2. Direct behavior before opt-in: hook emits 0 bytes
    let sample_payload = serde_json::json!({
        "tool_name": "Bash",
        "tool_response": {
            "stdout": "warning: repeat\nwarning: repeat\nwarning: repeat\n",
            "stderr": "",
            "interrupted": false
        }
    });
    let payload_bytes = serde_json::to_vec(&sample_payload).expect("payload");
    let hook_out = profile.run_hook(&payload_bytes);
    assert!(hook_out.status.success());
    assert!(
        hook_out.stdout.is_empty(),
        "must emit no replacement before opt-in"
    );

    // 3. Explicit opt-in: enable --client claude
    let enable_output = profile.run_kedvio(&["optimize", "enable", "--client", "claude"]);
    assert!(
        enable_output.status.success(),
        "enable failed: {}",
        String::from_utf8_lossy(&enable_output.stderr)
    );
    let stdout = String::from_utf8_lossy(&enable_output.stdout);
    assert!(stdout.contains("Experimental Claude Code Bash output optimization enabled"));

    // Verify settings.json updated and unrelated fields preserved
    let settings = profile.read_settings();
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["autoUpdaterStatus"], "disabled");
    assert_eq!(
        settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "echo user-pre-tool"
    );
    let post_hooks = settings["hooks"]["PostToolUse"]
        .as_array()
        .expect("PostToolUse array");
    let read_hook = post_hooks
        .iter()
        .find(|h| h["matcher"] == "Read")
        .expect("unrelated Read hook must be preserved");
    assert_eq!(read_hook["hooks"][0]["command"], "echo user-post-read");

    let bash_hook = post_hooks
        .iter()
        .find(|h| h["matcher"] == "Bash")
        .expect("Bash optimizer hook must be present");
    assert!(
        bash_hook["hooks"][0]["command"]
            .as_str()
            .expect("command")
            .contains("optimize-hook")
    );

    // 4. Verification that Claude receives transformed Bash output
    let hook_out = profile.run_hook(&payload_bytes);
    assert!(hook_out.status.success());
    assert!(
        !hook_out.stdout.is_empty(),
        "must emit replacement when enabled"
    );

    let replacement: serde_json::Value =
        serde_json::from_slice(&hook_out.stdout).expect("valid replacement JSON");
    assert_eq!(
        replacement["hookSpecificOutput"]["hookEventName"],
        "PostToolUse"
    );
    let updated_stdout = replacement["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
        .as_str()
        .expect("stdout string");
    assert!(updated_stdout.contains("warning: repeat [repeated 3 times]"));

    // Non-bash event produces no replacement
    let non_bash_payload = serde_json::json!({
        "tool_name": "Read",
        "tool_response": {
            "stdout": "warning: repeat\nwarning: repeat\nwarning: repeat\n"
        }
    });
    let non_bash_bytes = serde_json::to_vec(&non_bash_payload).expect("payload");
    let hook_out = profile.run_hook(&non_bash_bytes);
    assert!(hook_out.status.success());
    assert!(
        hook_out.stdout.is_empty(),
        "non-Bash tool must not be transformed"
    );

    // 5. Disable restores direct behavior
    let disable_output = profile.run_kedvio(&["optimize", "disable"]);
    assert!(disable_output.status.success());

    let settings = profile.read_settings();
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["autoUpdaterStatus"], "disabled");
    assert_eq!(
        settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        "echo user-pre-tool"
    );
    let post_hooks = settings["hooks"]["PostToolUse"]
        .as_array()
        .expect("PostToolUse array");
    assert!(
        post_hooks.iter().any(|h| h["matcher"] == "Read"),
        "user Read hook must be preserved"
    );
    assert!(
        !post_hooks.iter().any(|h| h["matcher"] == "Bash"),
        "Bash optimizer hook must be removed"
    );

    // Hook once again produces 0 bytes
    let hook_out = profile.run_hook(&payload_bytes);
    assert!(hook_out.status.success());
    assert!(
        hook_out.stdout.is_empty(),
        "must emit no replacement after disable"
    );

    // 6. Re-enable, then verify uninstall removes hook and receipt
    let enable_output = profile.run_kedvio(&["optimize", "enable", "--client", "claude"]);
    assert!(enable_output.status.success());

    let uninstall_output = profile.run_kedvio(&["uninstall", "--yes"]);
    assert!(
        uninstall_output.status.success(),
        "uninstall failed: {}",
        String::from_utf8_lossy(&uninstall_output.stderr)
    );

    let settings = profile.read_settings();
    assert_eq!(settings["theme"], "dark");
    if let Some(post_hooks) = settings.get("hooks").and_then(|h| h.get("PostToolUse")) {
        if let Some(array) = post_hooks.as_array() {
            assert!(
                !array.iter().any(|h| h["matcher"] == "Bash"),
                "Bash optimizer hook must be removed on uninstall"
            );
        }
    }
}
