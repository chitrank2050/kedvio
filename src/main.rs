//! Kedvio: Local-first tool manager for AI coding agents.
//!
//! Provides a control plane to install, configure, verify, and maintain
//! MCP servers, plugins, skills, and hooks across Claude Code, Claude Desktop,
//! and Codex without runtime proxy overhead.

use clap::Parser;
use kedvio::cli::{self, Cli};
use kedvio::core;
use std::process::ExitCode;
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    // `kedvio … | head` closes the pipe early. The command still stops and fails,
    // because it may not have finished, but there is no crash to report.
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let text = panic.payload().downcast_ref::<String>();
        if text.is_some_and(|text| {
            text.starts_with("failed printing to stdout") && text.contains("Broken pipe")
        }) {
            return;
        }
        report(panic);
    }));

    let cli = Cli::parse();

    #[cfg(unix)]
    let mcp = matches!(
        &cli.command,
        cli::Command::Serve { .. } | cli::Command::McpWorker
    );
    #[cfg(not(unix))]
    let mcp = false;
    let filter = if mcp {
        "off"
    } else if cli.verbose {
        "debug"
    } else {
        "warn"
    };
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::new(filter))
        .init();

    let paths = match core::paths::KedvioPaths::new() {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("Failed to resolve kedvio paths: {e}");
            return ExitCode::FAILURE;
        }
    };

    #[cfg(unix)]
    let management = matches!(&cli.command, cli::Command::Manage { .. });
    #[cfg(not(unix))]
    let management = false;
    if !mcp
        && !management
        && !matches!(
            &cli.command,
            cli::Command::OptimizeHook
                | cli::Command::ToolCallHook { .. }
                | cli::Command::EncodeToon
                | cli::Command::MetricsRecord { .. }
                | cli::Command::Inspect { .. }
                | cli::Command::Setup { .. }
                | cli::Command::Repair { .. }
                | cli::Command::Update { .. }
                | cli::Command::Plan { .. }
                | cli::Command::Tools { .. }
                | cli::Command::Optimize {
                    command: cli::OptimizeCommand::Status
                }
        )
    {
        if let Err(e) = paths.ensure_dirs() {
            tracing::error!("Failed to create kedvio directories: {e}");
            return ExitCode::FAILURE;
        }
    }

    cli::run_with_paths(cli, &paths)
}
