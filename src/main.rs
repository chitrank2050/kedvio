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
    let cli = Cli::parse();

    let filter = if cli.verbose { "debug" } else { "warn" };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(filter))
        .init();

    let paths = match core::paths::KedvioPaths::new() {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("Failed to resolve kedvio paths: {e}");
            return ExitCode::FAILURE;
        }
    };

    if !matches!(
        &cli.command,
        cli::Command::OptimizeHook | cli::Command::MetricsRecord { .. }
    ) {
        if let Err(e) = paths.ensure_dirs() {
            tracing::error!("Failed to create kedvio directories: {e}");
            return ExitCode::FAILURE;
        }
    }

    cli::run_with_paths(cli, &paths)
}
