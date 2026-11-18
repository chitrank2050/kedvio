//! Reviewed release installation rejects unknown selections without replacing an existing CLI.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn release_bootstrap_rejects_unknown_selection_without_replacing_existing_cli() {
    let fixture = tempfile::tempdir().unwrap();
    let home = fixture.path().join("home");
    let root = fixture.path().join("state");
    fs::create_dir(&home).unwrap();
    fs::create_dir_all(root.join("bin")).unwrap();
    let destination = root.join("bin/kedvio");
    fs::write(&destination, b"unmanaged executable must survive").unwrap();
    for bundled in [false, true] {
        let source = Path::new(env!("CARGO_BIN_EXE_kedvio"));
        let bundle = fixture.path().join("Test.app/Contents/Helpers");
        fs::create_dir_all(&bundle).unwrap();
        let seed = bundle.join("kedvio");
        fs::copy(source, &seed).unwrap();
        let output = Command::new(if bundled { &seed } else { source })
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &root)
            .args([
                "manage",
                "plan",
                "--action",
                "install-release",
                "--selection-id",
                "00000000000000000000000000000000",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(error["error"]["code"], "invalid_plan");
        assert_eq!(
            fs::read(&destination).unwrap(),
            b"unmanaged executable must survive"
        );
        assert!(!home.join(".codex").exists());
    }
}
