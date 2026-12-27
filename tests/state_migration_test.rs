//! Tests for forward-compatible receipt schema migrations and unknown field preservation.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;

use kedvio::state::receipt::{RECEIPT_SCHEMA_VERSION, Receipt, migrate_receipt};
use tempfile::TempDir;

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
fn unsupported_receipt_version_is_rejected() {
    let receipt = Receipt {
        schema_version: 0,
        tool: "serena".to_string(),
        version: "1.7.0".to_string(),
        checksum: "sha256:test".to_string(),
        installed_at: "2026-09-22T00:00:00Z".to_string(),
        paths: Vec::new(),
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    let error = migrate_receipt(receipt).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Unsupported receipt schema version 0")
    );
}
