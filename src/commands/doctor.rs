//! Doctor command: diagnoses environment health, runtime availability, symlinks, and client drift.

use std::path::PathBuf;

use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::core::version::label;
use crate::health::doctor::{DoctorReport, diagnose};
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
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home, paths.receipts.clone());
    let shell_manager = ShellManager::from_paths(paths)?;

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    let mut report = diagnose(paths, &adapters, &shell_manager)?;
    report.issues.extend(crate::commands::mcp::scoped::drift(
        &crate::commands::mcp::McpClientAdapters::new(paths),
    ));
    print(&report, json)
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
    print(&diagnose(paths, adapters, shell_manager)?, json)
}

fn print(report: &DoctorReport, json: bool) -> Result<(), KedvioError> {
    if json {
        let json_output = serde_json::to_string_pretty(&report)
            .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    println!("Kedvio doctor");
    println!();

    println!("Clients:");
    for client in &report.clients {
        if client.detected {
            println!("  ✓ {} ({})", client.name, label(&client.version));
        } else {
            println!("  • {} (not detected)", client.name);
        }
    }
    println!();

    println!("Runtimes:");
    for runtime in &report.runtimes {
        if runtime.healthy {
            let ver = label(runtime.version.as_deref().unwrap_or("unknown"));
            println!("  ✓ {} ({ver})", runtime.name);
        } else if runtime.installed {
            println!("  ! {} (installed, but failed health check)", runtime.name);
        } else {
            println!("  • {} (not installed)", runtime.name);
        }
    }
    println!();

    println!("Tools:");
    for tool in &report.tools {
        if tool.healthy && !tool.disabled_clients.is_empty() {
            let ver = label(tool.version.as_deref().unwrap_or("unknown"));
            println!(
                "  ○ {} ({ver}, off in {})",
                tool.name,
                crate::clients::display_names(&tool.disabled_clients)
            );
        } else if tool.healthy {
            let ver = label(tool.version.as_deref().unwrap_or("unknown"));
            println!("  ✓ {} ({ver})", tool.name);
        } else if tool.installed {
            let ver = label(tool.version.as_deref().unwrap_or("unknown"));
            println!("  ! {} ({ver}, needs attention)", tool.name);
        } else {
            println!("  • {} (not installed)", tool.name);
        }
    }
    println!();

    // Advisories say something was not confirmed, or was changed by the user; they are not
    // faults and have no repair.
    let (advisories, issues): (Vec<_>, Vec<_>) = report
        .issues
        .iter()
        .partition(|issue| matches!(issue.kind, DriftKind::Unverified | DriftKind::UserModified));
    let title = |id: &str| match id {
        "artifacts" => "Saved outputs".to_string(),
        "metrics" => "History".to_string(),
        "transcripts" => "Transcripts".to_string(),
        id => report
            .tools
            .iter()
            .find(|tool| tool.id == id)
            .map_or_else(|| id.to_string(), |tool| tool.name.clone()),
    };
    // Repair has nothing to link to until the files are back.
    let lost: Vec<_> = issues
        .iter()
        .filter(|issue| issue.component == "version_dir")
        .map(|issue| issue.tool_id.clone())
        .collect();
    println!("Issues:");
    if issues.is_empty() {
        println!("  ✓ No issues found.");
    } else {
        for issue in issues {
            match issue.kind {
                DriftKind::Healthy => {}
                _ => {
                    let marker = if issue.repairable { "!" } else { "✗" };
                    println!(
                        "  {marker} {}: {}",
                        title(&issue.tool_id),
                        issue.description
                    );
                    if issue.component == "store" {
                        println!("      Delete them: kedvio repair --tool artifacts");
                    } else if issue.component == "version_dir" {
                        println!("      Reinstall it: kedvio update {}", issue.tool_id);
                    } else if issue.component == "version" || lost.contains(&issue.tool_id) {
                        // The command is already named, in the description or beside the lost files.
                    } else if issue.repairable {
                        println!("      Fix: kedvio repair --tool {}", issue.tool_id);
                    } else {
                        println!("      Needs a manual fix.");
                    }
                }
            }
        }
    }
    if !advisories.is_empty() {
        println!();
        println!("Advisories:");
        for issue in advisories {
            let text = &issue.description;
            let text = match issue.kind {
                DriftKind::UserModified => format!(
                    "{}. You changed this, so Kedvio leaves it alone.",
                    text.trim_end_matches('.')
                ),
                _ => text.clone(),
            };
            println!("  ℹ {}: {text}", title(&issue.tool_id));
        }
    }

    Ok(())
}
