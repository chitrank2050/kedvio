//! Explicit selection respects workspace safety and atomic output contracts.
#![allow(clippy::unwrap_used)]
use std::{fs, process::Command};
use tempfile::TempDir;
fn run(root: &TempDir, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("pack")
        .arg(root.path())
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn explicit_patterns_narrow_without_overriding_ignores_or_links() {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("src")).unwrap();
    fs::create_dir(root.path().join("target")).unwrap();
    for name in ["src/main.rs", "src/test.rs", "note.txt", "target/hidden.rs"] {
        fs::write(root.path().join(name), "pub fn item() {}\n").unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        root.path().join("src/main.rs"),
        root.path().join("linked.rs"),
    )
    .unwrap();
    let result = run(
        &root,
        &[
            "--format",
            "json",
            "--include",
            "*.rs",
            "--exclude",
            "src/test.rs",
        ],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let files: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert_eq!(files[0]["path"], "src/main.rs");
}
#[test]
fn invalid_selection_fails_before_replacing_destination() {
    let root = TempDir::new().unwrap();
    let destination = root.path().join("bundle");
    fs::write(&destination, "PRESERVE").unwrap();
    let result = run(
        &root,
        &[
            "--include",
            "!*.rs",
            "--output",
            destination.to_str().unwrap(),
        ],
    );
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(fs::read_to_string(destination).unwrap(), "PRESERVE");
}
#[test]
fn changed_selection_includes_tracked_worktree_edits_and_excludes_untracked() {
    let root = TempDir::new().unwrap();
    let git = |args: &[&str]| {
        let result = Command::new("git")
            .arg("-C")
            .arg(root.path())
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    };
    git(&["init", "--quiet"]);
    fs::write(root.path().join("same.rs"), "pub fn same() {}\n").unwrap();
    fs::write(root.path().join("edit.rs"), "pub fn old() {}\n").unwrap();
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--quiet",
        "-m",
        "fixture",
    ]);
    fs::write(root.path().join("edit.rs"), "pub fn new() {}\n").unwrap();
    fs::write(root.path().join("untracked.rs"), "pub fn untracked() {}\n").unwrap();
    let result = run(&root, &["--format", "json", "--changed-since", "HEAD"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let files: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert_eq!(files[0]["path"], "edit.rs");
    assert!(
        !run(&root, &["--changed-since", "--bad-ref"])
            .status
            .success()
    );
}

#[test]
fn explain_has_final_modes_but_no_source_and_preserves_destination() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("file.txt"), "CONTENT_MUST_NOT_APPEAR").unwrap();
    let destination = root.path().join("bundle");
    fs::write(&destination, "PRESERVE").unwrap();
    let result = run(
        &root,
        &["--explain", "--output", destination.to_str().unwrap()],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let manifest: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(manifest["schema"], 1);
    assert_eq!(manifest["files"][0]["mode"], "full");
    assert!(!String::from_utf8_lossy(&result.stdout).contains("CONTENT_MUST_NOT_APPEAR"));
    assert_eq!(fs::read_to_string(destination).unwrap(), "PRESERVE");
    let too_small = run(&root, &["--explain", "--max-tokens", "1"]);
    assert!(!too_small.status.success());
    assert!(too_small.stdout.is_empty());
}
