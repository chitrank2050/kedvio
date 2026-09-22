//! Uninstall command: cleanly and idempotently removes all Kedvio-managed components.

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use tracing::info;

use crate::clients::shell::ShellManager;
use crate::clients::{
    ClaudeCodeAdapter, ClaudeDesktopAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter,
};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::{
    CodebaseMemoryIntegration, Context7Integration, MarkItDownIntegration, PonytailIntegration,
    RtkIntegration, SerenaIntegration,
};
use crate::runtime::{NodeRuntime, PythonRuntime};

/// Executes the uninstall command using system default paths and client adapters.
///
/// # Errors
///
/// Returns [`KedvioError`] if client resolution or uninstallation fails.
pub fn run(
    paths: &KedvioPaths,
    keep_cache: bool,
    dry_run: bool,
    yes: bool,
) -> Result<(), KedvioError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let desktop = ClaudeDesktopAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home, paths.receipts.clone());
    let shell_manager = ShellManager::from_paths(paths)?;

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &desktop, &codex, &opencode];
    run_with_adapters(paths, &adapters, &shell_manager, keep_cache, dry_run, yes)
}

/// Executes the uninstall command with explicit client adapters and shell manager.
///
/// Enables isolated unit and integration testing without modifying host user configs.
///
/// # Errors
///
/// Returns [`KedvioError`] if uninstallation fails.
pub fn run_with_adapters(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    keep_cache: bool,
    dry_run: bool,
    yes: bool,
) -> Result<(), KedvioError> {
    if dry_run {
        println!("Kedvio Uninstall (Dry Run)");
        println!();
        println!("The following actions would be performed:");
        println!("  - Remove Kedvio-managed MCP entries, instructions, and hooks from clients");
        println!("  - Remove Kedvio PATH blocks from shell profiles");
        println!("  - Remove tools directory: {}", paths.tools.display());
        println!(
            "  - Remove runtimes directory: {}",
            paths.runtimes.display()
        );
        println!("  - Remove staging directory: {}", paths.staging.display());
        if keep_cache {
            println!(
                "  - Preserve cache directory: {} (--keep-cache)",
                paths.cache.display()
            );
        } else {
            println!("  - Remove cache directory: {}", paths.cache.display());
        }
        println!(
            "  - Remove receipts, backups, and state: {}",
            paths.receipts.display()
        );
        println!("  - Remove Kedvio root directory: {}", paths.root.display());
        return Ok(());
    }

    if !yes {
        print!("Are you sure you want to uninstall Kedvio and all managed tools? [y/N] ");
        io::stdout()
            .flush()
            .map_err(|e| KedvioError::Other(format!("I/O error: {e}")))?;

        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .map_err(|e| KedvioError::Other(format!("I/O error: {e}")))?;

        let trimmed = input.trim();
        if !trimmed.eq_ignore_ascii_case("y") && !trimmed.eq_ignore_ascii_case("yes") {
            println!("Uninstall cancelled.");
            return Ok(());
        }
    }

    info!("Starting Kedvio uninstallation sequence");

    // 1-4. Remove client integrations
    let python = PythonRuntime::new(paths.clone());
    let node = NodeRuntime::new(paths.clone());

    let _ = Context7Integration::new(paths.clone(), node).uninstall(adapters);
    let _ = SerenaIntegration::new(paths.clone(), python.clone()).uninstall(adapters);
    let _ = MarkItDownIntegration::new(paths.clone(), python, shell_manager.clone())
        .uninstall(adapters);
    let _ = CodebaseMemoryIntegration::new(paths.clone()).uninstall(adapters);
    let _ = PonytailIntegration::new(paths.clone()).uninstall(adapters);
    let _ = RtkIntegration::new(paths.clone(), shell_manager.clone()).uninstall(adapters);

    // 5. Remove shell profile managed blocks
    shell_manager.remove_all_managed_blocks()?;

    // 6. Remove tool directories
    if paths.tools.exists() {
        let _ = fs::remove_dir_all(&paths.tools);
    }

    // 7. Remove runtime directories
    if paths.runtimes.exists() {
        let _ = fs::remove_dir_all(&paths.runtimes);
    }

    // 8. Remove staging directory
    if paths.staging.exists() {
        let _ = fs::remove_dir_all(&paths.staging);
    }

    // 9. Clean cache (unless keep_cache is specified)
    if !keep_cache && paths.cache.exists() {
        let _ = fs::remove_dir_all(&paths.cache);
    }

    // 10. Remove receipts, backups, state, logs
    if paths.receipts.exists() {
        let _ = fs::remove_dir_all(&paths.receipts);
    }
    if paths.backups.exists() {
        let _ = fs::remove_dir_all(&paths.backups);
    }
    if paths.state.exists() {
        let _ = fs::remove_file(&paths.state);
    }
    if paths.logs.exists() {
        let _ = fs::remove_dir_all(&paths.logs);
    }

    // 11. Clean up root directory if empty or only cache preserved
    if !keep_cache && paths.root.exists() {
        let _ = fs::remove_dir_all(&paths.root);
    }

    println!("✓ Kedvio and managed tools uninstalled successfully.");
    Ok(())
}
