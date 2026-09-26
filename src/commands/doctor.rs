//! Doctor command: diagnoses environment health, runtime availability, symlinks, and client drift.

use std::path::PathBuf;

use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::health::doctor::diagnose;
use crate::health::drift::DriftKind;

/// Executes the `kedvio doctor` command using default paths and adapters.
///
/// # Errors
///
/// Returns [`KedvioError`] if client or catalog inspection fails.
pub fn run(paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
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
    run_with_adapters(paths, &adapters, &shell_manager, json)
}

/// Executes the `kedvio doctor` command with explicit client adapters and shell manager.
///
/// # Errors
///
/// Returns [`KedvioError`] if diagnosis fails.
pub fn run_with_adapters(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    json: bool,
) -> Result<(), KedvioError> {
    let report = diagnose(paths, adapters, shell_manager)?;

    if json {
        let json_output = serde_json::to_string_pretty(&report)
            .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    println!("Kedvio Doctor Report");
    println!();

    println!("Clients:");
    for client in &report.clients {
        if client.detected {
            println!("  ✓ {} (v{})", client.name, client.version);
        } else {
            println!("  • {} (not detected)", client.name);
        }
    }
    println!();

    println!("Runtimes:");
    for runtime in &report.runtimes {
        if runtime.healthy {
            let ver = runtime.version.as_deref().unwrap_or("unknown");
            println!("  ✓ {} (v{})", runtime.name, ver);
        } else if runtime.installed {
            println!("  ! {} (installed, but failed health check)", runtime.name);
        } else {
            println!("  • {} (not installed)", runtime.name);
        }
    }
    println!();

    println!("Tools:");
    for tool in &report.tools {
        if tool.healthy {
            let ver = tool.version.as_deref().unwrap_or("unknown");
            println!("  ✓ {} (v{})", tool.name, ver);
        } else if tool.installed {
            let ver = tool.version.as_deref().unwrap_or("unknown");
            println!("  ! {} (v{}, issues detected)", tool.name, ver);
        } else {
            println!("  • {} (not installed)", tool.name);
        }
    }
    println!();

    println!("Issues:");
    if report.issues.is_empty() {
        println!("  ✓ No issues found. System is completely healthy!");
    } else {
        for issue in &report.issues {
            match issue.kind {
                DriftKind::UserModified => {
                    println!(
                        "  ℹ [{}] {} ({}) [user-modified, preserved]",
                        issue.tool_id, issue.description, issue.component
                    );
                }
                DriftKind::Healthy => {}
                _ => {
                    let marker = if issue.repairable { "!" } else { "✗" };
                    let repairable_tag = if issue.repairable {
                        "[repairable]"
                    } else {
                        "[manual fix required]"
                    };
                    println!(
                        "  {} [{}] {} ({}) {}",
                        marker, issue.tool_id, issue.description, issue.component, repairable_tag
                    );
                }
            }
        }
    }

    Ok(())
}
