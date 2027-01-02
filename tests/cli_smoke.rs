//! Smoke tests for the kedvio CLI: version output, help rendering, and parsing of
//! every subcommand with its arguments.

#![allow(clippy::unwrap_used)]

use clap::CommandFactory;
use clap::Parser;
use clap::error::ErrorKind;
use kedvio::cli::{Cli, Command};

fn parse(args: &[&str]) -> Result<Cli, String> {
    Cli::try_parse_from(args).map_err(|e| e.to_string())
}

fn parse_sub(args: &[&str]) -> Result<Command, String> {
    parse(args).map(|c| c.command)
}

fn expect_sub(_label: &str, res: Result<Command, String>) -> Command {
    match res {
        Ok(cmd) => cmd,
        Err(_e) => std::process::abort(), // tests must not use panic!
    }
}

#[test]
fn version_flag_is_accepted() {
    let result = Cli::command().try_get_matches_from(["kedvio", "--version"]);
    match result {
        Ok(_) => (),
        Err(e) => assert_eq!(e.kind(), ErrorKind::DisplayVersion),
    }
}

#[test]
fn help_flag_is_accepted() {
    let result = Cli::command().try_get_matches_from(["kedvio", "--help"]);
    match result {
        Ok(_) => (),
        Err(e) => assert_eq!(e.kind(), ErrorKind::DisplayHelp),
    }
}

#[test]
fn version_flag_renders_expected_version() {
    let result = Cli::command().try_get_matches_from(["kedvio", "--version"]);
    match result {
        Ok(_) => (),
        Err(e) => {
            let rendered = e.to_string();
            let version = env!("CARGO_PKG_VERSION");
            assert!(
                rendered.contains(version),
                "version output {rendered:?} missing {version}"
            );
        }
    }
}

#[test]
fn setup_with_all_flags_parses() {
    let command = expect_sub(
        "setup",
        parse_sub(&[
            "kedvio",
            "setup",
            "--dry-run",
            "--yes",
            "--json",
            "--client",
            "codex",
        ]),
    );
    match command {
        Command::Setup {
            tools,
            preset,
            client,
            compact,
            dry_run,
            yes,
            json,
        } => {
            assert_eq!(client.as_deref(), Some("codex"));
            assert!(tools.is_empty());
            assert!(preset.is_none());
            assert!(!compact);
            assert!(dry_run);
            assert!(yes);
            assert!(json);
        }
        _ => std::process::abort(),
    }
}

#[test]
fn setup_defaults_to_no_flags() {
    let command = expect_sub("setup", parse_sub(&["kedvio", "setup"]));
    match command {
        Command::Setup {
            tools,
            preset,
            client,
            compact,
            dry_run,
            yes,
            json,
        } => {
            assert!(client.is_none());
            assert!(tools.is_empty());
            assert!(preset.is_none());
            assert!(!compact);
            assert!(!dry_run);
            assert!(!yes);
            assert!(!json);
        }
        _ => std::process::abort(),
    }
}

#[test]
fn status_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "status"]),
        Ok(Command::Status { json: false })
    ));
    assert!(matches!(
        parse_sub(&["kedvio", "status", "--json"]),
        Ok(Command::Status { json: true })
    ));
}

#[test]
fn doctor_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "doctor"]),
        Ok(Command::Doctor { .. })
    ));
}

#[test]
fn repair_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "repair"]),
        Ok(Command::Repair { tool: None, .. })
    ));
}

#[test]
fn repair_with_tool_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "repair", "--tool", "rtk", "--dry-run"]),
        Ok(Command::Repair { tool: Some(ref tool), dry_run: true, .. }) if tool == "rtk"
    ));
}

#[test]
fn update_with_tool_and_check_parses() {
    let command = expect_sub(
        "update",
        parse_sub(&["kedvio", "update", "--check", "playwright-mcp"]),
    );
    match command {
        Command::Update { tool, check } => {
            assert_eq!(tool.as_deref(), Some("playwright-mcp"));
            assert!(check);
        }
        _ => std::process::abort(),
    }
}

#[test]
fn update_with_short_check_flag_parses() {
    let command = expect_sub("update", parse_sub(&["kedvio", "update", "-c"]));
    match command {
        Command::Update { check, .. } => assert!(check),
        _ => std::process::abort(),
    }
}

#[test]
fn rollback_with_tool_parses() {
    let command = expect_sub("rollback", parse_sub(&["kedvio", "rollback", "serper"]));
    match command {
        Command::Rollback { tool } => assert_eq!(tool.as_deref(), Some("serper")),
        _ => std::process::abort(),
    }
}

#[test]
fn savings_rtk_import_is_opt_in() {
    let default = expect_sub("savings", parse_sub(&["kedvio", "savings"]));
    match default {
        Command::Savings { include_rtk, .. } => assert!(!include_rtk),
        _ => std::process::abort(),
    }

    let enabled = expect_sub(
        "savings",
        parse_sub(&["kedvio", "savings", "--include-rtk"]),
    );
    match enabled {
        Command::Savings { include_rtk, .. } => assert!(include_rtk),
        _ => std::process::abort(),
    }
}

#[test]
fn benchmark_command_parses_without_options() {
    assert!(matches!(
        parse_sub(&["kedvio", "benchmark"]),
        Ok(Command::Benchmark)
    ));
}

#[test]
fn rollback_without_tool_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "rollback"]),
        Ok(Command::Rollback { tool: None })
    ));
}

#[test]
fn uninstall_with_keep_cache_parses() {
    let command = expect_sub(
        "uninstall",
        parse_sub(&["kedvio", "uninstall", "--keep-cache", "--dry-run", "--yes"]),
    );
    match command {
        Command::Uninstall {
            keep_cache,
            dry_run,
            yes,
            purge,
        } => {
            assert!(keep_cache);
            assert!(dry_run);
            assert!(yes);
            assert!(!purge);
        }
        _ => std::process::abort(),
    }
}

#[test]
fn uninstall_with_purge_parses() {
    let command = expect_sub(
        "uninstall",
        parse_sub(&["kedvio", "uninstall", "--purge", "--yes"]),
    );
    match command {
        Command::Uninstall {
            keep_cache,
            dry_run,
            yes,
            purge,
        } => {
            assert!(!keep_cache);
            assert!(!dry_run);
            assert!(yes);
            assert!(purge);
        }
        _ => std::process::abort(),
    }
}

#[test]
fn clients_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "clients"]),
        Ok(Command::Clients)
    ));
}

#[test]
fn tools_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "tools"]),
        Ok(Command::Tools { json: false })
    ));
}

#[test]
fn plan_parses() {
    assert!(matches!(
        parse_sub(&["kedvio", "plan"]),
        Ok(Command::Plan {
            client: None,
            json: false,
            ref preset
        }) if preset == "recommended"
    ));
    // Parsing keeps the old name; dispatch maps it to focused (see preset_rename_test).
    assert!(matches!(
        parse_sub(&["kedvio", "plan", "--preset", "conservative", "--client", "codex", "--json"]),
        Ok(Command::Plan {
            client: Some(ref c),
            json: true,
            ref preset
        }) if c == "codex" && preset == "conservative"
    ));
    assert!(matches!(
        parse_sub(&["kedvio", "setup", "--preset", "focused", "--dry-run"]),
        Ok(Command::Setup { preset: Some(ref preset), .. }) if preset == "focused"
    ));
}

#[test]
fn verbose_flag_is_global() {
    let cli = parse(&["kedvio", "--verbose", "status"]);
    match cli {
        Ok(cli) => assert!(cli.verbose),
        Err(_) => std::process::abort(),
    }

    let cli = parse(&["kedvio", "status", "--verbose"]);
    match cli {
        Ok(cli) => assert!(cli.verbose),
        Err(_) => std::process::abort(),
    }
}

#[test]
fn unknown_subcommand_rejected() {
    let result = Cli::try_parse_from(["kedvio", "frobnicate"]);
    assert!(result.is_err(), "unknown subcommand should be rejected");
}

#[test]
fn metrics_management_commands_parse() {
    assert!(matches!(
        parse_sub(&["kedvio", "metrics", "status"]),
        Ok(Command::Metrics {
            command: kedvio::cli::MetricsCommand::Status
        })
    ));
    assert!(matches!(
        parse_sub(&["kedvio", "metrics", "enable"]),
        Ok(Command::Metrics {
            command: kedvio::cli::MetricsCommand::Enable
        })
    ));
    assert!(matches!(
        parse_sub(&["kedvio", "metrics", "disable"]),
        Ok(Command::Metrics {
            command: kedvio::cli::MetricsCommand::Disable
        })
    ));
    assert!(matches!(
        parse_sub(&["kedvio", "metrics", "reset", "--yes"]),
        Ok(Command::Metrics {
            command: kedvio::cli::MetricsCommand::Reset {
                yes: true,
                all: false
            }
        })
    ));
    assert!(matches!(
        parse_sub(&[
            "kedvio",
            "metrics",
            "prune",
            "--before",
            "2026-09-22T00:00:00Z",
            "--yes"
        ]),
        Ok(Command::Metrics {
            command: kedvio::cli::MetricsCommand::Prune { ref before, yes: true }
        }) if before == "2026-09-22T00:00:00Z"
    ));
}

#[test]
fn missing_required_argument_rejected() {
    let result = Cli::try_parse_from(["kedvio", "update", "--check", "a", "b"]);
    assert!(result.is_err(), "extra positional should be rejected");
}

#[test]
fn setup_and_plan_help_lists_exactly_the_clients_they_accept() -> Result<(), String> {
    for name in ["setup", "plan"] {
        let command = Cli::command();
        let help = command
            .find_subcommand(name)
            .and_then(|sub| sub.get_arguments().find(|arg| arg.get_id() == "client"))
            .and_then(|arg| arg.get_help())
            .ok_or(name)?
            .to_string();
        // Names are the text between each pair of backticks.
        let listed: Vec<_> = help.split('`').skip(1).step_by(2).collect();
        assert_eq!(listed, ["claude", "codex", "opencode"], "{name}: {help}");
        for client in listed {
            kedvio::clients::validate_client_id(client).map_err(|error| error.to_string())?;
        }
        assert!(kedvio::clients::validate_client_id("claude-desktop").is_err());
    }
    Ok(())
}

fn help(command: &str) -> String {
    let mut cli = Cli::command();
    let command = cli.find_subcommand_mut(command).unwrap();
    command.render_long_help().to_string()
}

#[test]
fn help_says_what_keep_cache_keeps_and_who_the_optimizer_covers() {
    let uninstall = help("uninstall");
    for kept in ["caches", "saved outputs", "history", "Context7 key"] {
        assert!(uninstall.contains(kept), "{kept}: {uninstall}");
    }
    let optimize = help("optimize");
    for client in ["Claude Code", "OpenCode", "Codex"] {
        assert!(optimize.contains(client), "{client}: {optimize}");
    }
}

#[test]
fn enabling_codex_optimization_does_not_claim_rtk() {
    let temp = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["optimize", "enable", "--client", "codex"])
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("AGENTS.md") && !text.contains("RTK"),
        "{text}"
    );
}

#[test]
fn licenses_prints_kedvios_own_and_every_library() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("licenses")
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "Chitrank Agnihotri and Kedvio contributors",
        "Apache License",
        "\nserde ",
        "\nring ",
        "The Rust standard library",
    ] {
        assert!(text.contains(expected), "{expected}");
    }
}

#[test]
fn pack_names_a_folder_that_does_not_exist() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("no-such-folder");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("pack")
        .arg(&missing)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(error.contains("no-such-folder"), "{error}");
}

#[test]
fn inspect_reads_consent_from_a_large_current_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let folder = state.join("transcripts-claude");
    std::fs::create_dir_all(&folder).unwrap();
    let padding = "x".repeat(6 * 1024 * 1024);
    for (enabled, expected) in [(true, "enabled"), (false, "disabled")] {
        let snapshot = serde_json::json!({
            "schema": 2, "client": "claude", "enabled": enabled, "padding": padding
        });
        std::fs::write(folder.join("snapshot.json"), snapshot.to_string()).unwrap();
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("HOME", temp.path())
            .env("KEDVIO_ROOT", &state)
            .args(["inspect", "--json"])
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["consent"]["claude"], expected);
    }
}
