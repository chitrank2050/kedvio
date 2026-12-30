//! Tests for client detection and adapter trait shape.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::process::Command as ProcessCommand;

#[cfg(unix)]
use tempfile::TempDir;

use kedvio::clients::{
    Capability, ClientAdapter, DetectedClient, HookSpec, PluginAddon, detect_all_clients,
};

/// `detect_all_clients` always returns a well-formed list: unique ids, non-empty names.
#[test]
fn detect_all_clients_returns_well_formed_results() {
    let clients = detect_all_clients().expect("detection should not fail");

    // Every detected client must have a unique id and a non-empty display name.
    let ids: std::collections::HashSet<_> = clients.iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), clients.len(), "client ids must be unique");

    for c in &clients {
        assert!(!c.name.is_empty(), "client name must be non-empty");
        assert!(
            !c.capabilities.is_empty(),
            "client must have >= 1 capability"
        );
    }
}

#[cfg(unix)]
#[test]
fn clients_command_detects_versions_from_isolated_fake_client_binaries() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    let bin_dir = temp.path().join("bin");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();

    for (name, version) in [
        ("claude", "Claude Code 2.1.267"),
        ("codex", "codex-cli 0.155.1"),
        ("opencode", "opencode 1.18.31"),
    ] {
        let binary = bin_dir.join(name);
        fs::write(
            &binary,
            format!("#!/bin/sh\n[ \"$1\" = --version ] && printf '%s\\n' '{version}'\n"),
        )
        .unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let output = ProcessCommand::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("clients")
        .env("HOME", &home)
        .env("PATH", &bin_dir)
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Claude Code  2.1.267"), "{stdout}");
    assert!(stdout.contains("Codex        0.155.1"), "{stdout}");
    assert!(stdout.contains("OpenCode     1.18.31"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_client_that_never_answers_does_not_hold_up_the_others() {
    let temp = TempDir::new().unwrap();
    for (name, body) in [
        ("claude", "/bin/sleep 60 & wait"),
        ("codex", "echo codex-cli 0.155.1"),
        ("opencode", "echo opencode 1.18.31"),
    ] {
        let binary = temp.path().join(name);
        fs::write(&binary, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let started = std::time::Instant::now();
    let output = ProcessCommand::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("clients")
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .env("PATH", temp.path())
        .output()
        .unwrap();
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Claude Code  version unknown"), "{stdout}");
    assert!(stdout.contains("Codex        0.155.1"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn a_client_that_leaves_a_program_running_still_shows_its_version() {
    let temp = TempDir::new().unwrap();
    for name in ["claude", "codex", "opencode"] {
        let binary = temp.path().join(name);
        fs::write(&binary, "#!/bin/sh\necho 2.1.267\n/bin/sleep 60 &\n").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let started = std::time::Instant::now();
    let output = ProcessCommand::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("clients")
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .env("PATH", temp.path())
        .output()
        .unwrap();
    // Well under the 60 seconds that program runs; macOS checks new programs on their first start.
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.matches("2.1.267").count(), 3, "{stdout}");
}

/// Each known client id, if detected, reports a non-empty version.
#[test]
fn detected_clients_report_versions() {
    let clients = detect_all_clients().expect("detection should not fail");
    for c in &clients {
        assert!(
            !c.version.is_empty(),
            "client {} must report a version",
            c.id
        );
    }
}

/// `Capability` implements `Display` with a stable lowercase string.
#[test]
fn capability_display_is_stable() {
    assert_eq!(Capability::Mcp.to_string(), "mcp");
    assert_eq!(Capability::Plugin.to_string(), "plugin");
    assert_eq!(Capability::Hook.to_string(), "hook");
    assert_eq!(Capability::Instructions.to_string(), "instructions");
}

/// The adapter types are constructible and carry the documented fields.
#[test]
fn addon_and_hook_spec_are_constructible() {
    let addon = PluginAddon {
        id: "test-addon".to_string(),
        name: "Test Addon".to_string(),
        version: "1.0.0".to_string(),
        client: "claude".to_string(),
        marketplace: Some("owner/marketplace".to_string()),
        plugin_ref: Some("test-addon@1.0.0".to_string()),
    };
    assert_eq!(addon.id, "test-addon");
    assert_eq!(addon.marketplace(), Some("owner/marketplace"));
    assert_eq!(addon.plugin_ref(), Some("test-addon@1.0.0"));

    let hook = HookSpec {
        id: "test-hook".to_string(),
        name: "Test Hook".to_string(),
        version: "0.1.0".to_string(),
        client: "codex".to_string(),
        matcher: "Bash".into(),
        event: "PreToolUse".into(),
        timeout: None,
        command: "test-hook".into(),
    };
    assert_eq!(hook.client, "codex");

    // `DetectedClient` is also directly constructible for tests/mocks.
    let detected = DetectedClient {
        id: "claude",
        name: "Claude Code",
        version: "9.9.9".to_string(),
        capabilities: vec![Capability::Mcp],
    };
    assert_eq!(detected.version, "9.9.9");

    // The trait is object-safe enough to be nameable in bounds (smoke check).
    let _ = std::any::type_name::<dyn ClientAdapter>();
}
