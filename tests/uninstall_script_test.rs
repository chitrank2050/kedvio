//! `scripts/uninstall.sh` removes the command only after Kedvio has cleaned up after itself.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

/// Runs the script with a stand-in home folder, so no real Kedvio is ever found.
fn uninstall(home: &Path) -> Output {
    Command::new("/bin/sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/uninstall.sh"))
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap()
}

/// A stand-in `kedvio` that notes its arguments and exits with `code`.
fn install(home: &Path, code: i32) -> std::path::PathBuf {
    let bin = home.join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    let command = bin.join("kedvio");
    let script = format!("#!/bin/sh\necho \"$@\" > \"$HOME/called\"\nexit {code}\n");
    fs::write(&command, script).unwrap();
    fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
    command
}

#[test]
fn keeps_the_command_when_clean_up_fails() {
    let home = tempfile::tempdir().unwrap();
    let command = install(home.path(), 1);
    let output = uninstall(home.path());
    assert!(!output.status.success());
    assert!(command.exists(), "needed to run the clean-up again");
    assert!(!String::from_utf8_lossy(&output.stdout).contains('✓'));
    assert!(String::from_utf8_lossy(&output.stderr).contains("kedvio uninstall"));
}

#[test]
fn removes_the_command_after_a_clean_up() {
    let home = tempfile::tempdir().unwrap();
    let command = install(home.path(), 0);
    let output = uninstall(home.path());
    assert!(output.status.success());
    assert!(!command.exists());
    let called = fs::read_to_string(home.path().join("called")).unwrap();
    assert_eq!(called.trim(), "uninstall --purge --yes");
}

#[test]
fn says_so_when_the_command_is_missing() {
    let home = tempfile::tempdir().unwrap();
    let output = uninstall(home.path());
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains('✓'));
}
