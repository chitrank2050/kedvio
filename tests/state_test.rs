//! Tests for state file, lock, receipt, and backup behavior.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;

use kedvio::state::StateFile;
use kedvio::state::backup::BackupManager;
use kedvio::state::lock::StateLock;
use kedvio::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

fn temp_root(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("kedvio-state-test-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    abort_on_err(std::fs::create_dir_all(&dir));
    dir
}

fn io_ok<T>(res: Result<T, std::io::Error>, _what: &str) -> T {
    match res {
        Ok(v) => v,
        Err(_e) => std::process::abort(), // tests must not use panic!
    }
}

fn abort_on_err<T>(res: Result<T, std::io::Error>) -> T {
    match res {
        Ok(v) => v,
        Err(_e) => std::process::abort(), // tests must not use panic!
    }
}

fn abort_on_opt<T>(opt: Option<T>) -> T {
    match opt {
        Some(v) => v,
        None => std::process::abort(), // tests must not use panic!
    }
}

#[test]
fn state_file_roundtrip_with_schema_version() {
    let root = temp_root("roundtrip");
    let state_path = root.join("state.json");

    let mut state = StateFile::default_with_schema();
    state
        .installed_tools
        .insert("tool-a".into(), serde_json::json!({ "version": "1.0.0" }));
    state
        .configured_clients
        .insert("claude".into(), serde_json::json!({ "entries": 2 }));
    state.last_setup = Some("2026-09-18T00:00:00Z".into());
    io_ok(state.save(&state_path), "save");

    let loaded = io_ok(StateFile::load(&state_path), "load");
    assert_eq!(loaded.schema_version, 1);
    assert_eq!(
        loaded.installed_tools.get("tool-a"),
        Some(&serde_json::json!({ "version": "1.0.0" }))
    );
    assert!(loaded.last_setup.is_some());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn state_file_missing_returns_fresh_state() {
    let root = temp_root("missing");
    let state_path = root.join("state.json");

    let loaded = io_ok(StateFile::load(&state_path), "load missing");
    assert_eq!(loaded.schema_version, 1);
    assert!(loaded.installed_tools.is_empty());

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn state_file_corrupt_is_rejected() {
    let root = temp_root("corrupt");
    let state_path = root.join("state.json");
    abort_on_err(std::fs::write(&state_path, "{not-json"));

    let res = StateFile::load(&state_path);
    match res {
        Ok(_) => std::process::abort(), // tests must not use panic!
        Err(e) => assert_eq!(e.kind(), ErrorKind::InvalidData),
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lock_exclusive_single_process() {
    let root = temp_root("lock");
    let lock_path = root.join("lock");

    let mut lock1 = io_ok(StateLock::acquire(&lock_path), "acquire 1");
    assert_eq!(lock1.path(), &lock_path);

    // Second concurrent acquire in same process must fail.
    let res = StateLock::acquire(&lock_path);
    match res {
        Err(e) => assert_eq!(e.kind(), ErrorKind::WouldBlock),
        Ok(_) => std::process::abort(), // tests must not use panic!
    }

    io_ok(lock1.release(), "release");
    let lock2 = io_ok(StateLock::acquire(&lock_path), "re-acquire");
    drop(lock2);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn receipt_save_load_roundtrip() {
    let root = temp_root("receipt");
    let receipts_dir = root.join("receipts");

    let mut receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "ctx7".into(),
        version: "1.2.3".into(),
        checksum: "sha256:ab".into(),
        installed_at: "2026-09-18T00:00:00Z".into(),
        paths: vec![PathBuf::from("tools/ctx7")],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    receipt.clients.insert(
        "claude".into(),
        ClientChange {
            entry_type: "mcp".into(),
            entry_name: "ctx7".into(),
            entry_content: serde_json::json!({ "command": "npx" }),
        },
    );

    let saved = io_ok(receipt.save(&receipts_dir), "save receipt");
    assert!(saved.exists());

    let loaded = io_ok(
        Receipt::load(&receipts_dir, "ctx7", "1.2.3"),
        "load receipt",
    );
    assert_eq!(loaded.tool, "ctx7");
    assert_eq!(loaded.version, "1.2.3");
    assert_eq!(loaded.checksum, "sha256:ab");
    let change = expect_entry(loaded.clients.get("claude"));
    assert_eq!(change.entry_name, "ctx7");

    let _ = std::fs::remove_dir_all(&root);
}

fn expect_entry(v: Option<&ClientChange>) -> &ClientChange {
    match v {
        Some(c) => c,
        None => std::process::abort(), // tests must not use panic!
    }
}

#[test]
fn receipt_remove_idempotent() {
    let root = temp_root("receipt-remove");
    let receipts_dir = root.join("receipts");

    let receipt = Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "t".into(),
        version: "0.1.0".into(),
        checksum: "sha256:x".into(),
        installed_at: "2026-09-18T00:00:00Z".into(),
        paths: vec![],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    io_ok(receipt.save(&receipts_dir), "save");
    io_ok(Receipt::remove(&receipts_dir, "t", "0.1.0"), "remove");
    assert!(Receipt::load(&receipts_dir, "t", "0.1.0").is_err());
    // Removing again is a no-op, not an error.
    io_ok(Receipt::remove(&receipts_dir, "t", "0.1.0"), "re-remove");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn backup_then_restore_roundtrip() {
    let root = temp_root("backup");
    let backups_dir = root.join("backups");
    let original = root.join("config.json");
    abort_on_err(std::fs::write(&original, b"original"));

    let mgr = BackupManager::new(backups_dir.clone());
    let backup_opt = io_ok(mgr.backup(&original), "backup");
    assert!(backup_opt.is_some());
    let backup_path = abort_on_opt(backup_opt);

    // Modify the original, then restore.
    abort_on_err(std::fs::write(&original, b"modified"));
    io_ok(mgr.restore(&backup_path, &original), "restore");
    assert_eq!(abort_on_err(std::fs::read(&original)), b"original");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn backup_missing_file_is_noop() {
    let root = temp_root("backup-missing");
    let mgr = BackupManager::new(root.join("backups"));
    let ghost = root.join("nope.json");

    let path = io_ok(mgr.backup(&ghost), "backup missing");
    assert!(path.is_none());

    let _ = std::fs::remove_dir_all(&root);
}
