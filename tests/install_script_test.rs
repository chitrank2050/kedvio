//! `scripts/install.sh` against a stand-in for GitHub.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const SCRIPT: &str = include_str!("../scripts/install.sh");
const ARCHIVE: &str = "kedvio-aarch64-apple-darwin.tar.gz";

/// A folder with a release archive in it, and a `curl` that copies from there.
fn release(checksum: impl Fn(&str) -> String) -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::create_dir_all(root.join("project")).unwrap();
    fs::write(root.join("kedvio"), "#!/bin/sh\necho hello\n").unwrap();
    let run = |command: &mut Command| {
        let output = command.current_dir(root).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    run(Command::new("tar").args(["-czf", ARCHIVE, "kedvio"]));
    let hash = hex::encode(Sha256::digest(fs::read(root.join(ARCHIVE)).unwrap()));
    fs::write(root.join(format!("{ARCHIVE}.sha256")), checksum(&hash)).unwrap();
    let curl = root.join("bin/curl");
    // Called as `curl -fsSL <address> -o <file>`.
    let copy = format!("#!/bin/sh\ncp \"{}/${{2##*/}}\" \"$4\"\n", root.display());
    fs::write(&curl, copy).unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    host(root, "Darwin", "arm64");
    temp
}

/// Pipes `script` to a shell in the `project` folder, as `curl | sh` does.
fn install(root: &Path, script: &str, folder: Option<&str>) -> Output {
    install_with_path(
        root,
        script,
        folder,
        &format!("{}/bin:/usr/bin:/bin", root.display()),
    )
}

fn install_with_path(root: &Path, script: &str, folder: Option<&str>, path: &str) -> Output {
    let mut command = Command::new("/bin/sh");
    command
        .current_dir(root.join("project"))
        .env_clear()
        .env("HOME", root.join("home"))
        .env("PATH", path)
        .env("KEDVIO_VERSION", "v9.9.9")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(folder) = folder {
        command.env("KEDVIO_INSTALL_DIR", folder);
    }
    let mut child = command.spawn().unwrap();
    // A shell that stops early closes its input.
    let _ = child.stdin.take().unwrap().write_all(script.as_bytes());
    child.wait_with_output().unwrap()
}

#[test]
fn installs_where_it_says() {
    let temp = release(|hash| format!("{hash}  {ARCHIVE}\n"));
    let root = temp.path();
    for (folder, expected) in [
        (None, "home/.local/bin/kedvio"),
        (Some("./tools"), "project/tools/kedvio"),
    ] {
        let output = install(root, SCRIPT, folder);
        assert!(output.status.success(), "{output:?}");
        assert!(root.join(expected).exists(), "{expected}: {output:?}");
    }
}

#[test]
fn accepts_older_checksum_files() {
    let temp = release(|hash| format!("{hash}  dist/{ARCHIVE}\n"));
    let output = install(temp.path(), SCRIPT, None);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn refuses_a_download_that_does_not_match() {
    for checksum in ["0".repeat(64), String::new()] {
        let temp = release(|_| checksum.clone());
        let output = install(temp.path(), SCRIPT, None);
        assert!(!output.status.success(), "{checksum:?}: {output:?}");
        assert!(!temp.path().join("home/.local/bin/kedvio").exists());
    }
}

#[test]
fn half_a_script_does_nothing() {
    let temp = release(|hash| format!("{hash}  {ARCHIVE}\n"));
    for share in 1..10 {
        let output = install(temp.path(), &SCRIPT[..SCRIPT.len() * share / 10], None);
        assert!(!output.stdout.starts_with(b"Detected"), "{output:?}");
    }
    assert!(!temp.path().join("home").exists());
}

#[test]
fn replaces_an_older_kedvio_but_not_something_else() {
    let temp = release(|hash| format!("{hash}  {ARCHIVE}\n"));
    let root = temp.path();
    let target = root.join("home/.local/bin/kedvio");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "my notes").unwrap();
    let output = install(root, SCRIPT, None);
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&target).unwrap(), "my notes");

    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    let output = install(root, SCRIPT, None);
    assert!(output.status.success(), "{output:?}");
    assert!(fs::read_to_string(&target).unwrap().contains("echo hello"));

    fs::remove_file(&target).unwrap();
    fs::create_dir(&target).unwrap();
    let output = install(root, SCRIPT, None);
    assert!(!output.status.success(), "a folder: {output:?}");
    assert!(fs::read_dir(&target).unwrap().next().is_none());
}

fn host(root: &Path, os: &str, arch: &str) {
    let uname = root.join("bin/uname");
    fs::write(
        &uname,
        format!("#!/bin/sh\ncase $1 in -s) echo {os};; -m) echo {arch};; esac\n"),
    )
    .unwrap();
    fs::set_permissions(uname, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn linux_archives() {
    for (machine, arch) in [
        ("amd64", "x86_64"),
        ("x86_64", "x86_64"),
        ("arm64", "aarch64"),
        ("aarch64", "aarch64"),
    ] {
        let archive = format!("kedvio-{arch}-unknown-linux-gnu.tar.gz");
        let temp = release(|hash| format!("{hash}  {archive}\n"));
        let root = temp.path();
        host(root, "Linux", machine);
        for suffix in ["", ".sha256"] {
            fs::rename(
                root.join(format!("{ARCHIVE}{suffix}")),
                root.join(format!("{archive}{suffix}")),
            )
            .unwrap();
        }
        let output = install(root, SCRIPT, None);
        assert!(output.status.success(), "{output:?}");
        assert!(root.join("home/.local/bin/kedvio").exists());
    }
}

#[test]
fn requires_a_checksum_program_before_download() {
    let temp = release(|_| String::new());
    let root = temp.path();
    host(root, "Linux", "amd64");
    let output = install_with_path(root, SCRIPT, None, root.join("bin").to_str().unwrap());
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("sha256sum or shasum"));
    assert!(!root.join("home").exists());
}
