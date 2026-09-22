//! Tests for client detection and adapter trait shape.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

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
