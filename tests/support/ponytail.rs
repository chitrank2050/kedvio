//! Tiny real Git payloads with a test-only native Git proxy for the catalogue commit.
//! Production verification is unchanged; actual upstream compatibility is qualified separately.
use kedvio::{
    core::paths::KedvioPaths,
    integrations::ponytail::{DEFAULT_MARKETPLACE, PONYTAIL_SOURCE_COMMIT},
    runtime::NodeRuntime,
};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};

/// Runs fixture Git without inherited repository or configuration overrides.
pub fn git(root: &Path, args: &[&str], input: Option<&[u8]>) -> String {
    let mut child = Command::new("/usr/bin/git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("HOME", root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_COUNT", "0")
        .env_remove("GIT_CONFIG_PARAMETERS")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_TEMPLATE_DIR")
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(bytes) = input {
        child.stdin.take().unwrap().write_all(bytes).unwrap();
    } else {
        drop(child.stdin.take());
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn copy(source: &Path, destination: &Path, git_directory: bool) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if !git_directory && entry.file_name() == ".git" {
            continue;
        }
        let target = destination.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target, git_directory);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn seed(home: &Path, paths: &KedvioPaths) {
    let marketplace = home.join(".claude/plugins/marketplaces/ponytail");
    fs::create_dir_all(marketplace.join("hooks")).unwrap();
    fs::create_dir_all(marketplace.join(".claude-plugin")).unwrap();
    fs::write(
        marketplace.join("hooks/ponytail-activate.js"),
        "console.log('approved fixture');\n",
    )
    .unwrap();
    fs::write(
        marketplace.join(".claude-plugin/plugin.json"),
        "{\"name\":\"ponytail\"}\n",
    )
    .unwrap();
    fs::write(marketplace.join(".gitignore"), "ignored-*.js\n").unwrap();
    git(&marketplace, &["init", "-q", "--template="], None);
    git(&marketplace, &["add", "."], None);
    let tree = git(&marketplace, &["write-tree"], None);
    let commit = git(
        &marketplace,
        &["commit-tree", &tree],
        Some(b"Synthetic source integrity fixture\n"),
    );
    git(&marketplace, &["update-ref", "HEAD", &commit], None);
    for relative in [
        ".codex/.tmp/marketplaces/ponytail",
        ".codex/plugins/cache/ponytail/ponytail/local",
    ] {
        copy(&marketplace, &home.join(relative), true);
    }
    let installed = home.join(".claude/plugins/cache/ponytail/ponytail/95ba2bafcb1f");
    copy(&marketplace, &installed, false);
    let proxy = NodeRuntime::new(paths.clone()).bin_dir().join("git");
    fs::create_dir_all(proxy.parent().unwrap()).unwrap();
    fs::write(&proxy, format!("#!/bin/sh\nrevision=false\nfor arg in \"$@\"; do\n shift\n [ \"$arg\" = rev-parse ] && revision=true\n [ \"$arg\" = '{PONYTAIL_SOURCE_COMMIT}' ] && arg='{commit}'\n set -- \"$@\" \"$arg\"\ndone\nif $revision; then\n result=$(/usr/bin/git \"$@\"); code=$?\n [ \"$result\" = '{commit}' ] && result='{PONYTAIL_SOURCE_COMMIT}'\n printf '%s\\n' \"$result\"\n exit $code\nfi\nexec /usr/bin/git \"$@\"\n")).unwrap();
    fs::set_permissions(proxy, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(home.join(".claude/plugins/installed_plugins.json"), serde_json::to_vec(&serde_json::json!({"version":2,"plugins":{"ponytail@ponytail":[{"scope":"user","installPath":installed,"version":"95ba2bafcb1f","gitCommitSha":PONYTAIL_SOURCE_COMMIT}]}})).unwrap()).unwrap();
    fs::write(home.join(".claude/plugins/known_marketplaces.json"), serde_json::to_vec(&serde_json::json!({"ponytail":{"source":{"source":"git","url":DEFAULT_MARKETPLACE,"ref":"v1.0.0"},"installLocation":marketplace}})).unwrap()).unwrap();
    fs::write(home.join(".codex/config.toml"), format!("[marketplaces.ponytail]\nsource_type = 'git'\nsource = '{DEFAULT_MARKETPLACE}'\nref = '{PONYTAIL_SOURCE_COMMIT}'\n")).unwrap();
}
