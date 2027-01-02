//! The focused preset, and its earlier name `conservative` that the command line still accepts.

#![allow(clippy::unwrap_used)]

use clap::CommandFactory;
use kedvio::cli::Cli;
use std::path::Path;
use std::process::{Command, Output};

fn plan(home: &Path, preset: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", home)
        .env("KEDVIO_ROOT", home.join("kedvio"))
        .args(["plan", "--preset", preset, "--client", "codex", "--json"])
        .output()
        .unwrap()
}

#[test]
fn conservative_runs_the_focused_plan_and_says_it_was_renamed() {
    let home = tempfile::tempdir().unwrap();
    let focused = plan(home.path(), "focused");
    let renamed = plan(home.path(), "conservative");

    assert!(focused.status.success(), "{focused:?}");
    assert!(renamed.status.success(), "{renamed:?}");
    assert_eq!(focused.stdout, renamed.stdout);

    let focused_err = String::from_utf8(focused.stderr).unwrap();
    let renamed_err = String::from_utf8(renamed.stderr).unwrap();
    assert!(focused_err.contains("Focused: keep only Codebase Memory active"));
    assert!(!focused_err.contains("now called focused"));
    assert!(renamed_err.contains("the conservative preset is now called focused"));
    assert!(renamed_err.contains("Focused: keep only Codebase Memory active"));
    assert!(
        !home.path().join("kedvio").exists(),
        "plan must not create state"
    );
}

#[test]
fn help_lists_focused_and_hides_conservative() {
    for subcommand in ["setup", "plan"] {
        let mut command = Cli::command();
        let help = command
            .find_subcommand_mut(subcommand)
            .unwrap()
            .render_long_help()
            .to_string();
        assert!(help.contains("focused"), "{subcommand}: {help}");
        assert!(!help.contains("conservative"), "{subcommand}: {help}");
    }
}

#[test]
fn unknown_presets_are_still_rejected() {
    let home = tempfile::tempdir().unwrap();
    let output = plan(home.path(), "careful");
    assert!(!output.status.success());
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn setup_json_dry_run_keeps_the_notice_off_stdout() {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", home.path())
        .env("KEDVIO_ROOT", home.path().join("kedvio"))
        .args([
            "setup",
            "--preset",
            "conservative",
            "--client",
            "codex",
            "--json",
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap();
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("the conservative preset is now called focused")
    );
}
