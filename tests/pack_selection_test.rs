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
    let explained = run(&root, &["--explain", "--changed-since", "HEAD"]);
    assert!(explained.status.success());
    let manifest: serde_json::Value = serde_json::from_slice(&explained.stdout).unwrap();
    assert_eq!(manifest["omissions"]["counts"]["not_changed"], 2);
    assert_eq!(manifest["omissions"]["counts"]["git_metadata"], 1);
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
    assert_eq!(manifest["omissions"]["counts"]["output_destination"], 1);
    assert!(!String::from_utf8_lossy(&result.stdout).contains("CONTENT_MUST_NOT_APPEAR"));
    assert_eq!(fs::read_to_string(destination).unwrap(), "PRESERVE");
    let too_small = run(&root, &["--explain", "--max-tokens", "1"]);
    assert!(!too_small.status.success());
    assert!(too_small.stdout.is_empty());
}

#[test]
fn explain_reports_opaque_boundaries_and_content_omissions() {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("target")).unwrap();
    fs::write(root.path().join("target/UNREAD_SECRET.rs"), "PRIVATE_BODY").unwrap();
    fs::write(root.path().join(".gitignore"), "ignored/\n").unwrap();
    fs::create_dir(root.path().join("ignored")).unwrap();
    fs::write(root.path().join("ignored/UNREAD_SECRET.rs"), "PRIVATE_BODY").unwrap();
    fs::write(root.path().join("keep.rs"), "pub fn keep() {}\n").unwrap();
    fs::write(root.path().join("exclude.rs"), "PRIVATE_BODY").unwrap();
    fs::write(root.path().join("note.txt"), "PRIVATE_BODY").unwrap();
    fs::write(root.path().join("image.png"), "PRIVATE_BODY").unwrap();
    fs::write(root.path().join("nul.rs"), b"private\0body").unwrap();
    fs::write(root.path().join("invalid.rs"), [255, 254]).unwrap();
    fs::write(root.path().join("large.rs"), "x".repeat(101)).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("missing/UNREAD_SECRET", root.path().join("link.rs")).unwrap();
    let result = run(
        &root,
        &[
            "--explain",
            "--include",
            "*.rs",
            "--include",
            "*.png",
            "--exclude",
            "exclude.rs",
            "--max-file-size",
            "100",
        ],
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let manifest: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let counts = &manifest["omissions"]["counts"];
    for reason in [
        "default_ignore",
        "workspace_ignore",
        "excluded",
        "binary_extension",
        "binary_content",
        "invalid_utf8",
        "max_file_size",
    ] {
        assert_eq!(counts[reason], 1, "{reason}: {manifest}");
    }
    assert_eq!(counts["not_included"], 2);
    #[cfg(unix)]
    assert_eq!(counts["symlink"], 1);
    let examples = manifest["omissions"]["examples"].as_array().unwrap();
    let ignored = examples
        .iter()
        .find(|record| record["path"] == "ignored")
        .unwrap();
    assert_eq!(ignored["entry_type"], "directory");
    assert_eq!(manifest["omissions"]["descendants_enumerated"], false);
    let text = String::from_utf8_lossy(&result.stdout);
    assert!(!text.contains("UNREAD_SECRET"));
    assert!(!text.contains("PRIVATE_BODY"));
    assert!(
        manifest["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|record| record["path"] == "large.rs" && record["mode"] == "skipped")
    );
}

#[test]
fn explain_bounds_examples_and_redacts_omitted_paths() {
    let root = TempDir::new().unwrap();
    for index in 0..110 {
        fs::write(root.path().join(format!("{index:03}.png")), "PRIVATE_BODY").unwrap();
    }
    let secret = format!("sk-{}", "a".repeat(48));
    fs::write(
        root.path().join(format!("000.{secret}.png")),
        "PRIVATE_BODY",
    )
    .unwrap();
    let result = run(&root, &["--explain"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let manifest: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(manifest["omissions"]["counts"]["binary_extension"], 111);
    assert_eq!(
        manifest["omissions"]["examples"].as_array().unwrap().len(),
        100
    );
    assert_eq!(manifest["omissions"]["examples_truncated"], true);
    let text = String::from_utf8_lossy(&result.stdout);
    assert!(!text.contains(&secret));
    assert!(text.contains("REDACTED"));
    let repeated = run(&root, &["--explain"]);
    assert_eq!(result.stdout, repeated.stdout);
}

#[test]
fn explain_caps_utf8_paths_and_keeps_explicit_redaction_opt_out() {
    let root = TempDir::new().unwrap();
    let mut directory = root.path().to_path_buf();
    for _ in 0..8 {
        directory.push("é".repeat(40));
        fs::create_dir(&directory).unwrap();
    }
    fs::write(directory.join("last.png"), "PRIVATE_BODY").unwrap();
    let result = run(&root, &["--explain"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let manifest: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let entry = &manifest["omissions"]["examples"][0];
    assert!(entry["path"].as_str().unwrap().len() <= 512);
    assert_eq!(entry["path_truncated"], true);
    let secret = format!("sk-{}", "a".repeat(48));
    fs::write(root.path().join(format!("{secret}.png")), "PRIVATE_BODY").unwrap();
    let result = run(&root, &["--explain", "--no-redact"]);
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stdout).contains(&secret));
}

#[test]
fn explain_selects_same_capped_examples_after_reverse_insertion_order() {
    let forward = TempDir::new().unwrap();
    let reverse = TempDir::new().unwrap();
    for index in 0..121 {
        fs::write(forward.path().join(format!("{index:03}.png")), "opaque").unwrap();
        fs::write(
            reverse.path().join(format!("{:03}.png", 120 - index)),
            "opaque",
        )
        .unwrap();
    }
    let first = run(&forward, &["--explain"]);
    let second = run(&reverse, &["--explain"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert_eq!(first.stdout, second.stdout);
    let manifest: serde_json::Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(manifest["omissions"]["counts"]["binary_extension"], 121);
    assert_eq!(manifest["omissions"]["examples_truncated"], true);
    let actual: Vec<_> = manifest["omissions"]["examples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect();
    let expected: Vec<_> = (0..100).map(|index| format!("{index:03}.png")).collect();
    assert_eq!(actual, expected);
}

/// `git diff` hashes edited files through the repository's own clean filter, and asks each
/// submodule for its status. Neither may run a program that the repository names.
#[cfg(unix)]
#[test]
fn changed_selection_never_runs_a_repository_filter() {
    use std::os::unix::fs::PermissionsExt;
    for (driver, key) in [("x", "clean"), ("x", "process"), ("a=b.c", "clean")] {
        let root = TempDir::new().unwrap();
        let marker = root.path().join("ran");
        let git = |directory: &std::path::Path, args: &[&str]| {
            let result = Command::new("git")
                .arg("-C")
                .arg(directory)
                .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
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
        let program = root.path().join("filter.sh");
        fs::write(
            &program,
            format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display()),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let nested = root.path().join("nested");
        fs::create_dir(&nested).unwrap();
        for directory in [nested.as_path(), root.path()] {
            git(directory, &["init", "-q"]);
            fs::write(directory.join("a.rs"), "fn a() {}\n").unwrap();
            fs::write(
                directory.join(".gitattributes"),
                format!("*.rs filter={driver}\n"),
            )
            .unwrap();
            git(directory, &["add", "a.rs", ".gitattributes"]);
        }
        git(&nested, &["commit", "-qm", "one"]);
        git(root.path(), &["add", "nested"]);
        git(root.path(), &["commit", "-qm", "one"]);
        for directory in [nested.as_path(), root.path()] {
            git(
                directory,
                &[
                    "config",
                    &format!("filter.{driver}.{key}"),
                    program.to_str().unwrap(),
                ],
            );
            git(
                directory,
                &["config", &format!("filter.{driver}.required"), "true"],
            );
            // The same length, so only the content tells Git that the file changed.
            fs::write(directory.join("a.rs"), "fn b() {}\n").unwrap();
        }

        let result = run(&root, &["--format", "json", "--changed-since", "HEAD"]);

        assert!(!marker.exists(), "pack ran filter.{driver}.{key}");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let files: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(files.as_array().unwrap().len(), 1);
        assert_eq!(files[0]["path"], "a.rs");
    }
}

/// Git 2.54 and later run hooks that a repository defines in its own configuration.
#[cfg(unix)]
#[test]
fn changed_selection_runs_no_hook_from_repository_configuration() {
    use std::io::Write;
    let root = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let marker = outside.path().join("ran");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(root.path())
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=f@example.invalid",
            ])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success());
    };
    git(&["init", "--quiet"]);
    fs::write(root.path().join("same.rs"), "pub fn same() {}\n").unwrap();
    fs::write(root.path().join("edit.rs"), "pub fn old() {}\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "fixture"]);
    let mut config = fs::OpenOptions::new()
        .append(true)
        .open(root.path().join(".git/config"))
        .unwrap();
    for name in ["plain", "a=b.c", "MiXed name"] {
        writeln!(
            config,
            "[hook \"{name}\"]\n\tevent = post-index-change\n\tenabled = true\n\tcommand = \"touch '{}'; true\"",
            marker.display()
        )
        .unwrap();
    }
    // The same content with another time makes Git refresh its index, which runs the hook.
    let same = root.path().join("same.rs");
    let stale = || {
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        let file = fs::OpenOptions::new().write(true).open(&same).unwrap();
        file.set_modified(old).unwrap();
    };
    fs::write(root.path().join("edit.rs"), "pub fn new() {}\n").unwrap();
    stale();
    let result = run(&root, &["--format", "json", "--changed-since", "HEAD"]);
    assert!(result.status.success(), "{result:?}");
    let files: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(files.as_array().unwrap().len(), 1);
    assert_eq!(files[0]["path"], "edit.rs");
    assert!(!marker.exists(), "a hook from the repository ran");
}
