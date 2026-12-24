//! Uninstall command: cleanly and idempotently removes all Kedvio-managed components.

use std::fs;
use std::path::PathBuf;

use tracing::info;

use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::commands::prompt;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::{
    CodebaseMemoryIntegration, Context7Integration, MarkItDownIntegration, PonytailIntegration,
    RtkIntegration, SerenaIntegration,
};
use crate::runtime::{NodeRuntime, PythonRuntime};

/// Executes the uninstall command using system default paths and client adapters.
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
    purge: bool,
) -> Result<(), KedvioError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home, paths.receipts.clone());
    let shell_manager = ShellManager::from_paths(paths)?;

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    run_with_adapters_and_target(
        paths,
        &adapters,
        &shell_manager,
        keep_cache,
        dry_run,
        yes,
        purge,
        None,
    )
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
    purge: bool,
) -> Result<(), KedvioError> {
    run_with_adapters_and_target(
        paths,
        adapters,
        shell_manager,
        keep_cache,
        dry_run,
        yes,
        purge,
        None,
    )
}

/// Executes uninstallation with an optional explicit binary purge target (useful for tests).
///
/// # Errors
///
/// Returns [`KedvioError`] if uninstallation fails.
#[allow(clippy::too_many_arguments)]
pub fn run_with_adapters_and_target(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    keep_cache: bool,
    dry_run: bool,
    yes: bool,
    purge: bool,
    purge_target: Option<&std::path::Path>,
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
        if purge || purge_target.is_some() {
            println!("  - Remove Kedvio executable binary from disk");
        }
        return Ok(());
    }

    let mut remove_binary = purge || purge_target.is_some();

    if !yes {
        let Some(answer) = questions(keep_cache, remove_binary, prompt::ask)? else {
            println!("Nothing was removed.");
            return Ok(());
        };
        remove_binary = answer;
    }

    let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;

    info!("Starting Kedvio uninstallation sequence");

    // 1-4. Remove client integrations, capturing any failures
    let python = PythonRuntime::new(paths.clone());
    let node = NodeRuntime::new(paths.clone());

    let uninstalls: Vec<(&str, Result<(), KedvioError>)> = vec![
        (
            "optimizer",
            crate::commands::optimize::uninstall(paths, adapters),
        ),
        (
            "tool-call recording",
            crate::commands::tool_calls::uninstall(paths, adapters),
        ),
        (
            "context7",
            Context7Integration::new(paths.clone(), node).uninstall(adapters),
        ),
        (
            "serena",
            SerenaIntegration::new(paths.clone(), python.clone()).uninstall(adapters),
        ),
        (
            "markitdown",
            MarkItDownIntegration::new(paths.clone(), python, shell_manager.clone())
                .uninstall(adapters),
        ),
        (
            "codebase-memory",
            CodebaseMemoryIntegration::new(paths.clone()).uninstall(adapters),
        ),
        (
            "ponytail",
            PonytailIntegration::new(paths.clone()).uninstall(adapters),
        ),
        (
            "rtk",
            RtkIntegration::new(paths.clone(), shell_manager.clone()).uninstall(adapters),
        ),
    ];

    let mut cleanup_errors: Vec<(String, KedvioError)> = Vec::new();
    let mut failed_tools = std::collections::HashSet::new();

    for (tool_id, res) in uninstalls {
        if let Err(e) = res {
            tracing::error!(tool = tool_id, error = %e, "Failed to cleanly remove client integration");
            failed_tools.insert(tool_id.to_string());
            cleanup_errors.push((tool_id.to_string(), e));
        }
    }

    // 5. Remove shell profile managed blocks
    if let Err(e) = shell_manager.remove_all_managed_blocks() {
        failed_tools.insert("shell_profiles".to_string());
        cleanup_errors.push(("shell_profiles".to_string(), e));
    }

    // 6. Remove tool directories (retain directories for tools that failed cleanup)
    if paths.tools.exists() {
        if failed_tools.is_empty() {
            let _ = fs::remove_dir_all(&paths.tools);
        } else if let Ok(entries) = fs::read_dir(&paths.tools) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if !failed_tools.contains(name) {
                        let _ = fs::remove_dir_all(entry.path());
                    }
                }
            }
        }
    }

    // Shared runtimes remain necessary for integrations whose cleanup failed.
    if paths.runtimes.exists() && failed_tools.is_empty() {
        let _ = fs::remove_dir_all(&paths.runtimes);
    }

    // 8. Remove staging directory
    if paths.staging.exists() {
        let _ = fs::remove_dir_all(&paths.staging);
    }

    // 9. Clean cache (unless keep_cache is specified)
    if !keep_cache && paths.cache.exists() && failed_tools.is_empty() {
        let _ = fs::remove_dir_all(&paths.cache);
    }

    // 10. Remove receipts, backups, state, logs (only if all tool uninstalls succeeded)
    if failed_tools.is_empty() {
        if paths.receipts.exists() {
            let _ = fs::remove_dir_all(&paths.receipts);
        }
        if paths.backups.exists() {
            let _ = fs::remove_dir_all(&paths.backups);
        }
    } else if paths.receipts.exists() {
        // Retain receipts for failed tools so later cleanup/recovery remains possible
        if let Ok(entries) = fs::read_dir(&paths.receipts) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    let is_failed = failed_tools.iter().any(|tool| {
                        if tool == "optimizer" {
                            name == "claude_code_hook_kedvio-output-optimizer.json"
                        } else {
                            name.starts_with(&format!("{tool}-"))
                        }
                    });
                    if !is_failed {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
    }

    if paths.state.exists() && failed_tools.is_empty() {
        let _ = fs::remove_file(&paths.state);
    }
    if paths.logs.exists() && failed_tools.is_empty() {
        let _ = fs::remove_dir_all(&paths.logs);
    }

    // 11. Clean up root directory if empty and no failures occurred
    if !keep_cache && paths.root.exists() && failed_tools.is_empty() {
        let _ = fs::remove_dir_all(&paths.root);
    }

    if !cleanup_errors.is_empty() {
        let summary: Vec<String> = cleanup_errors
            .iter()
            .map(|(t, e)| format!("{t}: {e}"))
            .collect();
        return Err(KedvioError::Other(format!(
            "Uninstallation partially failed; retained recovery data for: {}",
            summary.join("; ")
        )));
    }

    // 12. Remove executable binary if requested and all cleanup succeeded
    if remove_binary && failed_tools.is_empty() {
        let target_path = if let Some(t) = purge_target {
            Some(t.to_path_buf())
        } else {
            std::env::current_exe().ok()
        };

        if let Some(exe) = target_path {
            if exe.exists() {
                if let Err(e) = fs::remove_file(&exe) {
                    tracing::warn!(
                        path = %exe.display(),
                        error = %e,
                        "Failed to remove kedvio executable binary"
                    );
                } else {
                    println!("✓ Removed executable binary: {}", exe.display());
                }
            }
        }
    }

    println!("✓ Kedvio and managed tools uninstalled successfully.");
    Ok(())
}

/// Asks before uninstalling. `Some` says whether to delete the command too; `None` means stop,
/// whichever question the person backed out of.
fn questions(
    keep_cache: bool,
    remove_binary: bool,
    mut ask: impl FnMut(&str, bool) -> Result<Option<bool>, KedvioError>,
) -> Result<Option<bool>, KedvioError> {
    let question = if keep_cache {
        "Uninstall Kedvio and every tool it installed?"
    } else {
        "Uninstall Kedvio and every tool it installed? This also deletes its history."
    };
    if ask(question, false)? != Some(true) {
        return Ok(None);
    }
    if remove_binary {
        return Ok(Some(true));
    }
    ask("Also delete the kedvio command itself?", false)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::questions;

    #[test]
    fn backing_out_of_either_question_stops_the_uninstall() {
        let run = |purge, answers: &[Option<bool>]| {
            let mut answers = answers.iter().copied();
            questions(false, purge, |_, _| Ok(answers.next().unwrap())).unwrap()
        };
        assert_eq!(run(false, &[None]), None);
        assert_eq!(run(false, &[Some(false)]), None);
        assert_eq!(run(false, &[Some(true), None]), None);
        assert_eq!(run(false, &[Some(true), Some(false)]), Some(false));
        assert_eq!(run(false, &[Some(true), Some(true)]), Some(true));
        assert_eq!(run(true, &[Some(true)]), Some(true));
    }
}
