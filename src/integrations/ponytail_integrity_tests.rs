//! Real Git object identity checks independently exercise the immutable source gate.
#![allow(clippy::unwrap_used)]
use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("/usr/bin/git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("HOME", root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_COUNT", "0")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_TEMPLATE_DIR")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn fixture() -> (
    tempfile::TempDir,
    PonytailIntegration,
    std::path::PathBuf,
    String,
) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("checkout");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("hook.js"), "approved payload\n").unwrap();
    fs::set_permissions(root.join("hook.js"), fs::Permissions::from_mode(0o644)).unwrap();
    fs::write(root.join(".gitignore"), "ignored-*\n").unwrap();
    git(&root, &["init", "-q", "--template="]);
    git(&root, &["add", "."]);
    let tree = git(&root, &["write-tree"]);
    let commit = git(
        &root,
        &[
            "commit-tree",
            &tree,
            "-m",
            "Synthetic immutable source fixture",
        ],
    );
    git(&root, &["update-ref", "HEAD", &commit]);
    let integration = PonytailIntegration::new(KedvioPaths::from_root(temp.path().join("state")));
    (temp, integration, root, commit)
}

#[test]
fn raw_tree_proof_ignores_index_shortcuts_and_never_launches_fsmonitor() {
    let (temp, integration, root, commit) = fixture();
    let watcher = temp.path().join("watcher");
    let marker = temp.path().join("watcher-started");
    fs::write(
        &watcher,
        format!("#!/bin/sh\n/usr/bin/touch '{}'\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&watcher, fs::Permissions::from_mode(0o700)).unwrap();
    git(
        &root,
        &["config", "core.fsmonitor", watcher.to_str().unwrap()],
    );
    assert!(integration.verify_checkout_at(&root, &commit).is_ok());
    assert!(!marker.exists());
    git(&root, &["update-index", "--assume-unchanged", "hook.js"]);
    fs::write(root.join("hook.js"), "changed at same HEAD\n").unwrap();
    assert!(integration.verify_checkout_at(&root, &commit).is_err());
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), commit);
    fs::write(root.join("hook.js"), "approved payload\n").unwrap();
    git(&root, &["config", "core.fileMode", "false"]);
    fs::set_permissions(root.join("hook.js"), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(integration.verify_checkout_at(&root, &commit).is_err());
}

#[test]
fn copied_payload_requires_exact_files_and_rejects_symlinks_and_marker_contents() {
    let (temp, integration, root, commit) = fixture();
    let manifest = integration.verify_checkout_at(&root, &commit).unwrap();
    let cache = temp.path().join("cache");
    fs::create_dir(&cache).unwrap();
    for name in ["hook.js", ".gitignore"] {
        fs::copy(root.join(name), cache.join(name)).unwrap();
    }
    fs::create_dir(cache.join(".in_use")).unwrap();
    assert!(integration.verify_payload(&cache, &manifest, false).is_ok());
    // Claude records each session that uses the plugin, and a session may still be running.
    let marker = cache.join(".in_use/45594");
    let session = r#"{"pid":45594,"procStart":"Wed Dec 23 04:20:08 2026"}"#;
    fs::write(&marker, session).unwrap();
    assert!(integration.verify_payload(&cache, &manifest, false).is_ok());
    let oversized = format!("{session}{}", " ".repeat(1024));
    for other in ["payload", r#"{"pid":1}"#, oversized.as_str()] {
        fs::write(&marker, other).unwrap();
        assert!(
            integration
                .verify_payload(&cache, &manifest, false)
                .is_err(),
            "{other}"
        );
    }
    fs::remove_file(&marker).unwrap();
    fs::write(temp.path().join("session"), session).unwrap();
    std::os::unix::fs::symlink(temp.path().join("session"), &marker).unwrap();
    assert!(
        integration
            .verify_payload(&cache, &manifest, false)
            .is_err(),
        "link"
    );
    fs::remove_file(&marker).unwrap();
    for name in ["extra.js", "ignored-extra", ".in_use/hidden.js"] {
        fs::write(cache.join(name), "unapproved\n").unwrap();
        assert!(
            integration
                .verify_payload(&cache, &manifest, false)
                .is_err()
        );
        fs::remove_file(cache.join(name)).unwrap();
    }
    fs::write(cache.join("hook.js"), "changed cache\n").unwrap();
    assert!(
        integration
            .verify_payload(&cache, &manifest, false)
            .is_err()
    );
    fs::remove_file(cache.join("hook.js")).unwrap();
    std::os::unix::fs::symlink(root.join("hook.js"), cache.join("hook.js")).unwrap();
    assert!(
        integration
            .verify_payload(&cache, &manifest, false)
            .is_err()
    );
    assert_eq!(
        fs::read(root.join("hook.js")).unwrap(),
        b"approved payload\n"
    );
}

#[test]
fn stalled_git_stdin_is_covered_by_the_native_command_deadline() {
    let (temp, integration, _, _) = fixture();
    let blocked = temp.path().join("blocked-git");
    fs::write(&blocked, "#!/bin/sh\nexec /bin/sleep 30\n").unwrap();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();
    let integration = integration.with_execution_limits(Duration::from_millis(100), || false);
    let start = Instant::now();
    assert!(
        integration
            .run_cli_input(blocked.to_str().unwrap(), &[], Some(vec![b'x'; 1_048_576]))
            .is_err()
    );
    assert!(start.elapsed() < Duration::from_secs(2));
}
