//! Reviewed durable engine installation preserves ownership and survives app removal.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

fn invoke(exe: &Path, home: &Path, root: &Path, args: &[&str]) -> std::process::Output {
    std::process::Command::new(exe)
        .env("HOME", home)
        .env("KEDVIO_ROOT", root)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn reviewed_seed_install_survives_app_removal_and_preserves_unmanaged_binary() {
    let fixture = tempfile::tempdir().unwrap();
    let home = fixture.path().join("home");
    fs::create_dir(&home).unwrap();
    let bundle = fixture.path().join("Kedvio.app");
    let helpers = bundle.join("Contents/Helpers");
    fs::create_dir_all(&helpers).unwrap();
    let source = env!("CARGO_BIN_EXE_kedvio");
    let seed = helpers.join("kedvio");
    fs::copy(source, &seed).unwrap();
    let sha = hex::encode(Sha256::digest(fs::read(&seed).unwrap()));
    let root = fixture.path().join("durable");
    let alias = fixture.path().join("seed-alias");
    std::os::unix::fs::symlink(&seed, &alias).unwrap();
    for engine in [&seed, &alias] {
        let rejected = invoke(
            engine,
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "enable-optimizer",
                "--client",
                "codex",
                "--json",
            ],
        );
        assert!(
            !rejected.status.success(),
            "Bundled seed must only bootstrap a durable core"
        );
        assert!(!home.join(".codex/AGENTS.md").exists());
    }
    let ephemeral_root = bundle.join("state");
    let rejected = invoke(
        Path::new(source),
        &home,
        &ephemeral_root,
        &[
            "manage",
            "plan",
            "--action",
            "enable-optimizer",
            "--client",
            "codex",
            "--json",
        ],
    );
    assert!(!rejected.status.success());
    assert!(!ephemeral_root.exists());
    let wrong = invoke(
        &seed,
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "install-core",
            "--seed",
            seed.to_str().unwrap(),
            "--expected-sha256",
            &"0".repeat(64),
            "--json",
        ],
    );
    assert!(!wrong.status.success());
    assert!(!root.join("bin/kedvio").exists());

    let plan = invoke(
        &seed,
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "install-core",
            "--seed",
            seed.to_str().unwrap(),
            "--expected-sha256",
            &sha,
            "--json",
        ],
    );
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stdout)
    );
    let plan: Value = serde_json::from_slice(&plan.stdout).unwrap();
    assert!(!root.join("bin/kedvio").exists());
    let result = invoke(
        &seed,
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            plan["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["status"],
        "completed"
    );
    let installed = root.join("bin/kedvio");
    assert_eq!(
        hex::encode(Sha256::digest(fs::read(&installed).unwrap())),
        sha
    );
    let destination = home.canonicalize().unwrap().join(".local/bin/kedvio");
    let linked = invoke(
        &installed,
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "link-terminal",
            "--destination",
            destination.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        linked.status.success(),
        "{}",
        String::from_utf8_lossy(&linked.stdout)
    );
    assert!(!destination.exists());
    let link_plan: Value = serde_json::from_slice(&linked.stdout).unwrap();
    let linked = invoke(
        &installed,
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            link_plan["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        linked.status.success(),
        "{}",
        String::from_utf8_lossy(&linked.stdout)
    );
    assert_eq!(
        fs::read_link(&destination).unwrap(),
        installed.canonicalize().unwrap()
    );
    fs::remove_file(&destination).unwrap();
    fs::write(&destination, "unmanaged terminal command").unwrap();
    let conflict = invoke(
        &installed,
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "link-terminal",
            "--destination",
            destination.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(!conflict.status.success());
    assert_eq!(
        fs::read_to_string(&destination).unwrap(),
        "unmanaged terminal command"
    );
    fs::remove_dir_all(bundle).unwrap();
    let inspection = invoke(&installed, &home, &root, &["inspect", "--json"]);
    assert!(inspection.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&inspection.stdout).unwrap()["executable"],
        installed.to_str().unwrap()
    );
    let other = fixture.path().join("unmanaged");
    fs::create_dir_all(other.join("bin")).unwrap();
    fs::write(other.join("bin/kedvio"), "user binary").unwrap();
    let result = invoke(
        &installed,
        &home,
        &other,
        &[
            "manage",
            "plan",
            "--action",
            "install-core",
            "--seed",
            installed.to_str().unwrap(),
            "--expected-sha256",
            &sha,
            "--json",
        ],
    );
    assert!(!result.status.success());
    assert_eq!(
        fs::read_to_string(other.join("bin/kedvio")).unwrap(),
        "user binary"
    );
}

#[test]
fn bootstrap_rejects_changed_seed_and_ephemeral_or_linked_destinations() {
    let fixture = tempfile::tempdir().unwrap();
    let home = fixture.path().join("home");
    fs::create_dir(&home).unwrap();
    let seed = fixture.path().join("seed");
    fs::copy(env!("CARGO_BIN_EXE_kedvio"), &seed).unwrap();
    let sha = hex::encode(Sha256::digest(fs::read(&seed).unwrap()));
    let root = fixture.path().join("durable");
    let plan = invoke(
        &seed,
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "install-core",
            "--seed",
            seed.to_str().unwrap(),
            "--expected-sha256",
            &sha,
            "--json",
        ],
    );
    assert!(plan.status.success());
    let plan: Value = serde_json::from_slice(&plan.stdout).unwrap();
    fs::copy("/bin/echo", &seed).unwrap();
    let result = invoke(
        Path::new(env!("CARGO_BIN_EXE_kedvio")),
        &home,
        &root,
        &[
            "manage",
            "apply",
            "--id",
            plan["id"].as_str().unwrap(),
            "--json",
        ],
    );
    assert!(!result.status.success());
    assert!(!root.join("bin/kedvio").exists());
    let exe = Path::new(env!("CARGO_BIN_EXE_kedvio"));
    let sha = hex::encode(Sha256::digest(fs::read(exe).unwrap()));
    for root in [
        fixture.path().join("Kedvio.app/state"),
        fixture.path().join("Kedvio.APP/state"),
        fixture.path().join("staging/state"),
    ] {
        let result = invoke(
            exe,
            &home,
            &root,
            &[
                "manage",
                "plan",
                "--action",
                "install-core",
                "--seed",
                exe.to_str().unwrap(),
                "--expected-sha256",
                &sha,
                "--json",
            ],
        );
        assert!(!result.status.success());
        assert!(!root.exists());
    }
    let root = fixture.path().join("linked");
    fs::create_dir(&root).unwrap();
    let outside = fixture.path().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("bin")).unwrap();
    let result = invoke(
        exe,
        &home,
        &root,
        &[
            "manage",
            "plan",
            "--action",
            "install-core",
            "--seed",
            exe.to_str().unwrap(),
            "--expected-sha256",
            &sha,
            "--json",
        ],
    );
    assert!(!result.status.success());
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}
