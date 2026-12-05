//! Doctor's printed report keeps advisories apart from issues.

#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use tempfile::TempDir;

#[test]
fn transcript_format_changes_are_advisories_and_new_versions_alone_are_not() {
    let temp = TempDir::new().unwrap();
    let home = temp.path().join("home");
    let root = temp.path().join("kedvio");
    let bin = temp.path().join("bin");
    let projects = home.join(".claude/projects");
    fs::create_dir_all(projects.join("project")).unwrap();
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
    let transcripts = |action: &[&str]| {
        let mut args = vec!["metrics", "transcripts", "--client", "claude"];
        args.extend_from_slice(action);
        let output = kedvio(&args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    transcripts(&[
        "enable",
        "--root",
        projects.to_str().unwrap(),
        "--history",
        "existing",
    ]);

    // A client version Kedvio has never seen is not, by itself, worth a warning.
    let stdout = String::from_utf8_lossy(&kedvio(&["doctor"]).stdout).into_owned();
    assert!(!stdout.contains("[transcripts]"), "{stdout}");
    assert!(stdout.contains("Claude Code CLI (v2.1.999"), "{stdout}");
    assert!(!stdout.contains("(vv"), "{stdout}");

    // Records from that version that fail the field checks are.
    let broken: String = (0..20)
        .map(|n| {
            format!(
                "{{\"type\":\"assistant\",\"version\":\"2.1.999\",\"message\":{{\"id\":\"m{n}\",\"stop_reason\":\"end_turn\",\"usage\":{{\"output_tokens\":1}}}}}}\n"
            )
        })
        .collect();
    fs::write(projects.join("project/session.jsonl"), broken).unwrap();
    transcripts(&["refresh", "--root", projects.to_str().unwrap()]);

    let doctor = kedvio(&["doctor"]);
    let stdout = String::from_utf8_lossy(&doctor.stdout);
    let advisories = stdout.split("Advisories:").nth(1).expect(&stdout);
    assert!(
        advisories.contains(
            "ℹ [transcripts] Claude Code 2.1.999: 20 of 20 transcript records couldn't be read"
        ),
        "{stdout}"
    );
    let issues = stdout.split("Advisories:").next().unwrap();
    assert!(!issues.contains("claude_transcripts"), "{stdout}");
    assert!(!stdout.contains("manual fix required"), "{stdout}");

    // Only while reading is enabled.
    transcripts(&["disable"]);
    let stdout = String::from_utf8_lossy(&kedvio(&["doctor"]).stdout).into_owned();
    assert!(!stdout.contains("[transcripts]"), "{stdout}");
}
