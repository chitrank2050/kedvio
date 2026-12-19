//! Linked Git worktrees below the selected root are separate checkouts, not workspace content.
#![allow(clippy::unwrap_used)]
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

fn git(directory: &Path, args: &[&str]) {
    let result = Command::new("git")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("-C")
        .arg(directory)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "protocol.file.allow=always",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}
fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn repository(path: &Path, file: &str) {
    write(path, file, "pub fn item() {}\n");
    git(path, &["init", "-q"]);
    git(path, &["add", "."]);
    git(path, &["commit", "-q", "-m", "initial"]);
}
fn kedvio(args: &[&str], root: &Path) -> serde_json::Value {
    let state = TempDir::new().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("KEDVIO_ROOT", state.path())
        .args(args)
        .arg(root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}
fn paths(entries: &serde_json::Value) -> Vec<&str> {
    let mut paths: Vec<_> = entries
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    paths.sort_unstable();
    paths
}

#[test]
fn real_worktrees_are_skipped_while_submodules_and_a_selected_worktree_remain() {
    let home = TempDir::new().unwrap();
    let library = home.path().join("library");
    repository(&library, "lib.rs");
    let root = home.path().join("app");
    repository(&root, "main.rs");
    // A submodule named like a worktree directory has the most confusable Git path.
    for name in ["vendor/library", "worktrees/library"] {
        git(
            &root,
            &["submodule", "add", "-q", library.to_str().unwrap(), name],
        );
    }
    git(&root, &["commit", "-q", "-m", "submodules"]);
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "copy",
            ".claude/worktrees/copy",
        ],
    );

    let expected = [
        "main.rs",
        "vendor/library/lib.rs",
        "worktrees/library/lib.rs",
    ];
    let map = kedvio(&["map", "--json"], &root);
    assert_eq!(paths(&map["modules"]), expected);

    let packed = kedvio(&["pack", "--format", "json", "--include", "*.rs"], &root);
    assert_eq!(paths(&packed), expected);

    let explained = kedvio(&["pack", "--explain"], &root);
    assert_eq!(explained["omissions"]["counts"]["linked_worktree"], 1);
    let entry = explained["omissions"]["examples"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["reason"] == "linked_worktree")
        .unwrap();
    assert_eq!(entry["path"], ".claude/worktrees/copy");
    assert_eq!(entry["entry_type"], "directory");

    let selected = kedvio(&["map", "--json"], &root.join(".claude/worktrees/copy"));
    assert_eq!(paths(&selected["modules"]), ["main.rs"]);
}

#[test]
fn unrecognised_git_entries_keep_their_directory() {
    let root = TempDir::new().unwrap();
    write(root.path(), "main.rs", "pub fn item() {}\n");
    write(root.path(), "malformed/.git", "not a git file\n");
    write(root.path(), "malformed/a.rs", "pub fn item() {}\n");
    write(root.path(), "nested/.git/HEAD", "ref: refs/heads/main\n");
    write(root.path(), "nested/a.rs", "pub fn item() {}\n");
    write(
        root.path(),
        "oversized/.git",
        &format!("gitdir: /{}/.git/worktrees/copy\n", "a/".repeat(8192)),
    );
    write(root.path(), "oversized/a.rs", "pub fn item() {}\n");
    let mut expected = vec!["main.rs", "malformed/a.rs", "nested/a.rs", "oversized/a.rs"];
    #[cfg(unix)]
    {
        write(
            root.path(),
            "elsewhere.txt",
            "gitdir: /repo/.git/worktrees/copy\n",
        );
        write(root.path(), "symlinked/a.rs", "pub fn item() {}\n");
        std::os::unix::fs::symlink(
            root.path().join("elsewhere.txt"),
            root.path().join("symlinked/.git"),
        )
        .unwrap();
        expected.push("symlinked/a.rs");
    }
    let map = kedvio(&["map", "--json"], root.path());
    assert_eq!(paths(&map["modules"]), expected);
}
