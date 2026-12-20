//! Repair command: automatically fixes drifted components, missing symlinks, and deleted configs.

use std::io::{self, Write};
use std::path::PathBuf;

use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::health::doctor::diagnose;
use crate::health::repair::{apply_repairs, plan_repairs, scope_repairs};

/// Executes the `kedvio repair` command using default paths and adapters.
///
/// When `tool` is set, only that tool's repairs are planned and applied.
///
/// # Errors
///
/// Returns [`KedvioError`] if diagnosis or repair execution fails.
pub fn run(
    paths: &KedvioPaths,
    yes: bool,
    dry_run: bool,
    tool: Option<&str>,
) -> Result<(), KedvioError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    // @TODO: Claude Desktop app adapter commented out; targeting CLI clients only
    // let desktop = ClaudeDesktopAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home, paths.receipts.clone());
    let shell_manager = ShellManager::from_paths(paths)?;

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    run_scoped(paths, &adapters, &shell_manager, yes, dry_run, tool)
}

/// Executes the `kedvio repair` command with explicit client adapters and shell manager.
///
/// # Errors
///
/// Returns [`KedvioError`] if diagnosis or repair execution fails.
pub fn run_with_adapters(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    yes: bool,
    dry_run: bool,
) -> Result<(), KedvioError> {
    run_scoped(paths, adapters, shell_manager, yes, dry_run, None)
}

/// Executes the `kedvio repair` command, limited to one tool when `tool` is set.
///
/// # Errors
///
/// Returns [`KedvioError`] if diagnosis or repair execution fails.
pub fn run_scoped(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    yes: bool,
    dry_run: bool,
    tool: Option<&str>,
) -> Result<(), KedvioError> {
    let report = diagnose(paths, adapters, shell_manager)?;
    let actions = scope_repairs(plan_repairs(&report), tool);

    if actions.is_empty() {
        println!("Kedvio Repair");
        println!();
        match tool {
            Some(tool) => println!("No repairable issues detected for {tool}."),
            None if report.is_healthy() => {
                println!("No repairable issues detected. Everything is healthy!");
            }
            None => {
                println!(
                    "No repairable issues detected. Run `kedvio doctor` for the remaining ones."
                );
            }
        }
        return Ok(());
    }

    println!("Kedvio Repair");
    println!();
    println!("Planned Repairs:");
    for action in &actions {
        println!("  ⬡ [{}] {}", action.tool_id, action.description);
    }
    println!();

    if dry_run {
        println!("(dry-run: no changes were made)");
        return Ok(());
    }

    if !yes {
        print!("Apply repairs? [Y/n] ");
        io::stdout()
            .flush()
            .map_err(|e| KedvioError::Other(format!("I/O error: {e}")))?;

        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .map_err(|e| KedvioError::Other(format!("I/O error: {e}")))?;

        let trimmed = input.trim();
        if trimmed.eq_ignore_ascii_case("n") || trimmed.eq_ignore_ascii_case("no") {
            println!("Repair cancelled by user.");
            return Ok(());
        }
        println!();
    }

    let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;

    let fixed_count = apply_repairs(paths, &actions, adapters, shell_manager)?;

    println!("Successfully applied {fixed_count} repair(s).");
    Ok(())
}
