//! Tests for forward-compatible state and receipt schema migrations and unknown field preservation.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::state::receipt::{RECEIPT_SCHEMA_VERSION, Receipt, migrate_receipt};
use kedvio::state::{STATE_SCHEMA_VERSION, StateFile, migrate_state};
use tempfile::TempDir;

#[test]
fn test_state_file_preserves_future_unknown_fields() {
    let temp = TempDir::new().unwrap();
    let state_path = temp.path().join("state.json");

    let future_state_json = serde_json::json!({
        "schema_version": STATE_SCHEMA_VERSION,
        "installed_tools": {},
        "configured_clients": {},
        "last_setup": null,
        "future_feature_toggle": true,
        "future_build_id": 9999,
        "future_nested_meta": {
            "branch": "experimental",
            "flags": ["fast_path", "enhanced_tracing"]
        }
    });

    fs::write(
        &state_path,
        serde_json::to_string_pretty(&future_state_json).unwrap(),
    )
    .unwrap();

    // Load state
    let mut state = StateFile::load(&state_path).expect("future state should load without error");
    assert_eq!(
        state
            .extra
            .get("future_feature_toggle")
            .and_then(|v| v.as_bool()),
        Some(true)
    );
    assert_eq!(
        state.extra.get("future_build_id").and_then(|v| v.as_i64()),
        Some(9999)
    );

    // Modify a known field and save
    state.last_setup = Some("2026-09-22T12:00:00Z".to_string());
    state.save(&state_path).expect("save should succeed");

    // Read raw JSON from disk and verify unknown fields were preserved
    let raw_saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&state_path).unwrap()).unwrap();
    assert_eq!(raw_saved["future_feature_toggle"], true);
    assert_eq!(raw_saved["future_build_id"], 9999);
    assert_eq!(raw_saved["future_nested_meta"]["branch"], "experimental");
    assert_eq!(raw_saved["last_setup"], "2026-09-22T12:00:00Z");
}

#[test]
fn test_receipt_preserves_future_unknown_fields() {
    let temp = TempDir::new().unwrap();
    let receipts_dir = temp.path().join("receipts");
    fs::create_dir_all(&receipts_dir).unwrap();

    let future_receipt_json = serde_json::json!({
        "schema_version": RECEIPT_SCHEMA_VERSION,
        "tool": "rtk",
        "version": "0.2.2",
        "checksum": "sha256:dummy",
        "installed_at": "2026-09-22T00:00:00Z",
        "paths": [],
        "clients": {},
        "future_binary_signature": "cosign_sig_12345",
        "future_audit_log": ["checked_at_install", "quarantine_cleared"]
    });

    let receipt_path = receipts_dir.join("rtk-0_2_2.json");
    fs::write(
        &receipt_path,
        serde_json::to_string_pretty(&future_receipt_json).unwrap(),
    )
    .unwrap();

    // Load receipt
    let mut receipt = Receipt::load(&receipts_dir, "rtk", "0.2.2")
        .expect("receipt with unknown fields should load");
    assert_eq!(
        receipt
            .extra
            .get("future_binary_signature")
            .and_then(|v| v.as_str()),
        Some("cosign_sig_12345")
    );

    // Modify and save
    receipt.checksum = "sha256:updated".to_string();
    receipt
        .save(&receipts_dir)
        .expect("receipt save should succeed");

    // Verify raw JSON retains future fields
    let raw_saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt_path).unwrap()).unwrap();
    assert_eq!(raw_saved["future_binary_signature"], "cosign_sig_12345");
    assert_eq!(
        raw_saved["future_audit_log"],
        serde_json::json!(["checked_at_install", "quarantine_cleared"])
    );
    assert_eq!(raw_saved["checksum"], "sha256:updated");
}

#[test]
fn test_state_migration_framework_validates_versions() {
    // Unsupported schema version returns error
    let unsupported_state = StateFile {
        schema_version: 0,
        installed_tools: BTreeMap::new(),
        configured_clients: BTreeMap::new(),
        last_setup: None,
        extra: BTreeMap::new(),
    };
    let err = migrate_state(unsupported_state);
    assert!(err.is_err());
    assert!(
        err.unwrap_err()
            .to_string()
            .contains("Unsupported state schema version 0")
    );

    let unsupported_receipt = Receipt {
        schema_version: 0,
        tool: "serena".to_string(),
        version: "1.7.0".to_string(),
        checksum: "sha256:test".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: Vec::new(),
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    let err_rec = migrate_receipt(unsupported_receipt);
    assert!(err_rec.is_err());
    assert!(
        err_rec
            .unwrap_err()
            .to_string()
            .contains("Unsupported receipt schema version 0")
    );
}
