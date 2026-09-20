//! Command-line interface definition and dispatch.

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// Local-first tool manager for AI coding agents.
#[derive(Parser, Debug)]
#[command(
    name = "kedvio",
    version,
    about = "Local-first tool manager for MCP servers, plugins, skills, and hooks"
)]
pub struct Cli {
    /// Enable verbose (debug) logging.
    #[arg(long, global = true)]
    pub verbose: bool,

    /// The subcommand to execute.
    #[command(subcommand)]
    pub command: Command,
}

/// Available subcommands.
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Detect clients and install all tools.
    Setup {
        /// Show what would be done without making changes.
        #[arg(long)]
        dry_run: bool,
        /// Skip confirmation prompts.
        #[arg(short, long)]
        yes: bool,
        /// Emit machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// Show status of installed tools and client configs.
    Status,
    /// Diagnose environment issues.
    Doctor,
    /// Repair drifted or broken installs.
    Repair,
    /// Update installed tools.
    Update {
        /// Target a specific tool (default: all).
        tool: Option<String>,
        /// Only check for available updates.
        #[arg(short, long)]
        check: bool,
    },
    /// Roll back a tool to its previous version.
    Rollback {
        /// Target a specific tool (default: most recent).
        tool: Option<String>,
    },
    /// Remove all kedvio-managed tools and configs.
    Uninstall {
        /// Preserve the download cache.
        #[arg(long)]
        keep_cache: bool,
    },
    /// List detected AI coding clients.
    Clients,
    /// List available tools in the catalog.
    Tools,
    /// Show the planned install actions without executing.
    Plan,
}

/// Executes a parsed command, returning the process exit code.
pub fn run(cli: Cli) -> ExitCode {
    match cli.command {
        Command::Setup { dry_run, .. } => {
            if dry_run {
                println!("[setup] (dry-run) would detect clients and install all tools");
            } else {
                println!("[setup] placeholder: not yet implemented");
            }
            ExitCode::SUCCESS
        }
        Command::Status => {
            println!("[status] placeholder: not yet implemented");
            ExitCode::SUCCESS
        }
        Command::Doctor => {
            println!("[doctor] placeholder: not yet implemented");
            ExitCode::SUCCESS
        }
        Command::Repair => {
            println!("[repair] placeholder: not yet implemented");
            ExitCode::SUCCESS
        }
        Command::Update { tool, check } => {
            if check {
                println!("[update] (check) would check for available updates{tool:?}",);
            } else {
                println!("[update] would update all tools{tool:?}",);
            }
            ExitCode::SUCCESS
        }
        Command::Rollback { tool } => {
            println!("[rollback] would roll back{tool:?}");
            ExitCode::SUCCESS
        }
        Command::Uninstall { keep_cache } => {
            println!("[uninstall] would remove all managed tools (keep_cache={keep_cache})");
            ExitCode::SUCCESS
        }
        Command::Clients => {
            match crate::clients::detection::detect_all_clients() {
                Ok(clients) if clients.is_empty() => {
                    println!("No AI coding clients detected.");
                }
                Ok(clients) => {
                    println!("Detected {} client(s):", clients.len());
                    for c in &clients {
                        let caps = c
                            .capabilities
                            .iter()
                            .map(|cap| cap.to_string())
                            .collect::<Vec<_>>()
                            .join(", ");
                        println!("  {} ({}) — version {}", c.name, c.id, c.version);
                        println!("    capabilities: {caps}");
                    }
                }
                Err(e) => {
                    eprintln!("Failed to detect clients: {e}");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Command::Tools => {
            println!("[tools] placeholder: not yet implemented");
            ExitCode::SUCCESS
        }
        Command::Plan => {
            println!("[plan] placeholder: not yet implemented");
            ExitCode::SUCCESS
        }
    }
}
