//! Doctor's printed report keeps advisories apart from issues.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use tempfile::TempDir;

#[test]
fn untested_client_versions_are_advisories_not_failures() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("kedvio");
    let bin = temp.path().join("bin");
    let projects = home.join(".claude/projects");
    fs::create_dir_all(&projects).unwrap();
    fs::create_dir_all(&bin).unwrap();
    let claude = bin.join("claude");
    fs::write(
        &claude,
        "#!/bin/sh\n[ \"$1\" = --version ] && printf '%s\\n' 'v2.1.999 (Claude Code)'\n",
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let kedvio = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(args)
            .env("HOME", &home)
            .env("KEDVIO_ROOT", &root)
            .env("PATH", &bin)
            .output()
            .unwrap()
    };

    let enabled = kedvio(&[
        "metrics",
        "transcripts",
        "--client",
        "claude",
        "enable",
        "--root",
        projects.to_str().unwrap(),
        "--history",
        "new",
    ]);
    assert!(
        enabled.status.success(),
        "{}",
        String::from_utf8_lossy(&enabled.stderr)
    );

    let doctor = kedvio(&["doctor"]);
    let stdout = String::from_utf8_lossy(&doctor.stdout);
    let advisories = stdout.split("Advisories:").nth(1).expect(&stdout);
    assert!(
        advisories.contains("ℹ [transcripts] The Claude Code on PATH is 2.1.999"),
        "{stdout}"
    );
    let issues = stdout.split("Advisories:").next().unwrap();
    assert!(!issues.contains("claude_transcripts"), "{stdout}");
    assert!(!stdout.contains("manual fix required"), "{stdout}");
    assert!(stdout.contains("Claude Code CLI (v2.1.999"), "{stdout}");
    assert!(!stdout.contains("(vv"), "{stdout}");
}
