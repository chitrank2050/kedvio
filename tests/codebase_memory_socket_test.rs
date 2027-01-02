//! A crashed Codebase Memory helper can leave a socket that stops every later start.
//! `doctor` must report it and `repair` must clear it, without touching any other socket.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::codebase_memory::{DEFAULT_CODEBASE_MEMORY_VERSION, stuck_sockets};
use kedvio::state::receipt::{RECEIPT_SCHEMA_VERSION, Receipt};
use tempfile::TempDir;

/// One test at a time: a program started by one briefly holds the socket the other has open.
static ALONE: Mutex<()> = Mutex::new(());

/// The helper's folder, short enough for a socket path.
fn runtime() -> (TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("cbm")
        .tempdir_in("/tmp")
        .unwrap();
    let folder = temp
        .path()
        .join(format!("cbm-daemon-{}", rustix::process::getuid().as_raw()));
    fs::create_dir(&folder).unwrap();
    (temp, folder)
}

fn age(path: &Path) {
    let touched = Command::new("/usr/bin/touch")
        .args(["-t", "202601010000"])
        .arg(path)
        .status()
        .unwrap();
    assert!(touched.success());
}

/// A socket nobody listens on any more.
fn dead(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    drop(UnixListener::bind(&path).unwrap());
    age(&path);
    path
}

#[test]
fn only_a_dead_unidentified_old_socket_counts() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (temp, folder) = runtime();
    let none: [PathBuf; 0] = [];
    assert_eq!(stuck_sockets(temp.path()), none, "nothing there");

    let identified = dead(&folder, "cbm-a.sock");
    fs::write(folder.join("cbm-a.sock.identity"), "id").unwrap();
    assert_eq!(stuck_sockets(temp.path()), none, "the server clears this");
    fs::remove_file(identified).unwrap();

    let live = folder.join("cbm-b.sock");
    let listener = UnixListener::bind(&live).unwrap();
    age(&live);
    assert_eq!(stuck_sockets(temp.path()), none, "in use");

    // macOS refuses connections to a live socket once its queue is full.
    #[cfg(target_os = "macos")]
    {
        let mut waiting = Vec::new();
        while let Ok(client) = std::os::unix::net::UnixStream::connect(&live) {
            waiting.push(client);
            assert!(waiting.len() < 5000, "the queue never filled");
        }
        assert_eq!(stuck_sockets(temp.path()), none, "busy, not dead");
    }
    drop(listener);
    assert_eq!(stuck_sockets(temp.path()), std::slice::from_ref(&live));
    fs::remove_file(&live).unwrap();

    drop(UnixListener::bind(folder.join("cbm-c.sock")).unwrap());
    assert_eq!(stuck_sockets(temp.path()), none, "may still be starting");

    let file = folder.join("cbm-d.sock");
    fs::write(&file, "not a socket").unwrap();
    age(&file);
    dead(&folder, "other.sock");
    assert_eq!(stuck_sockets(temp.path()), none, "not the helper's socket");
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn doctor_reports_the_socket_and_repair_removes_only_it() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (temp, folder) = runtime();
    let home = temp.path().join("home");
    let paths = KedvioPaths::from_root(home.join("kedvio"));
    paths.ensure_dirs().unwrap();
    let version = DEFAULT_CODEBASE_MEMORY_VERSION;
    let tool = paths.tools.join("codebase-memory");
    fs::create_dir_all(tool.join("versions").join(version)).unwrap();
    std::os::unix::fs::symlink(tool.join("versions").join(version), tool.join("current")).unwrap();
    Receipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        tool: "codebase-memory".into(),
        version: version.into(),
        checksum: "sha256:test".into(),
        installed_at: "2026-12-01T00:00:00Z".into(),
        paths: vec![],
        clients: BTreeMap::new(),
        extra: BTreeMap::new(),
    }
    .save(&paths.receipts)
    .unwrap();
    let socket = dead(&folder, "cbm-a.sock");
    let second = dead(&folder, "cbm-b.sock");
    let lock = folder.join("cbm-a.lock");
    fs::write(&lock, "").unwrap();

    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(args)
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &paths.root)
            .env("CBM_RUNTIME_DIR", temp.path())
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let text = run(&["doctor"]);
    assert!(text.contains("crashed and left a socket"), "{text}");
    let text = run(&["repair", "--tool", "codebase-memory", "--yes"]);
    assert!(text.contains("Successfully applied 2 repair(s)."), "{text}");
    assert!(!socket.exists() && !second.exists() && lock.exists());
    let text = run(&["doctor"]);
    assert!(!text.contains("left a socket"), "{text}");
}
