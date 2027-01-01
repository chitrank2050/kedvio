//! `scripts/uninstall.sh` removes the command only after Kedvio has cleaned up after itself.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

/// Runs the script as `curl | sh` does, with a stand-in home folder, so no real Kedvio is found.
fn uninstall(home: &Path) -> Output {
    Command::new("/bin/sh")
        .stdin(
            fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/uninstall.sh")).unwrap(),
        )
        .env_clear()
        .env("HOME", home)
        .env(
            "PATH",
            format!("{}/elsewhere:/usr/bin:/bin", home.display()),
        )
        .output()
        .unwrap()
}

/// A stand-in `kedvio` that reads its input, notes its arguments and exits with `code`.
fn install(home: &Path, folder: &str, code: i32) -> std::path::PathBuf {
    let bin = home.join(folder);
    fs::create_dir_all(&bin).unwrap();
    let command = bin.join("kedvio");
    let script =
        format!("#!/bin/sh\ncat > /dev/null\necho \"$@\" > \"$HOME/called\"\nexit {code}\n");
    fs::write(&command, script).unwrap();
    fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
    command
}

#[test]
fn keeps_the_command_when_clean_up_fails() {
    let home = tempfile::tempdir().unwrap();
    let command = install(home.path(), ".local/bin", 1);
    let output = uninstall(home.path());
    assert!(!output.status.success());
    assert!(command.exists(), "needed to run the clean-up again");
    assert!(!String::from_utf8_lossy(&output.stdout).contains('✓'));
    assert!(String::from_utf8_lossy(&output.stderr).contains("kedvio uninstall"));
}

#[test]
fn removes_the_command_after_a_clean_up() {
    let home = tempfile::tempdir().unwrap();
    let command = install(home.path(), ".local/bin", 0);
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

#[test]
fn says_so_when_the_command_is_still_there() {
    let home = tempfile::tempdir().unwrap();
    let command = install(home.path(), "elsewhere", 0);
    let output = uninstall(home.path());
    assert!(command.exists());
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains(&command.display().to_string()));
}

#[test]
fn leaves_a_file_that_is_not_kedvio() {
    let home = tempfile::tempdir().unwrap();
    install(home.path(), "elsewhere", 0);
    let notes = home.path().join(".local/bin/kedvio");
    fs::create_dir_all(notes.parent().unwrap()).unwrap();
    fs::write(&notes, "my notes").unwrap();
    uninstall(home.path());
    assert_eq!(fs::read_to_string(&notes).unwrap(), "my notes");
}
