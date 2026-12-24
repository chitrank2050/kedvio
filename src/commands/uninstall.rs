//! Uninstall command: cleanly and idempotently removes all Kedvio-managed components.

use std::fs;
use std::path::{Path, PathBuf};

use tracing::info;

use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::commands::{plan::SUPPORTED_TOOLS, prompt};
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
        println!(
            "  - Remove the Kedvio folder, unless it holds files Kedvio didn't create: {}",
            paths.root.display()
        );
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

    // 6. Remove Kedvio's own files. KEDVIO_ROOT can be a folder with other uses, so anything
    // Kedvio doesn't recognise as its own stays.
    let clean = failed_tools.is_empty();
    remove_owned(&paths.tools, |name| {
        SUPPORTED_TOOLS.contains(&name) && !failed_tools.contains(name)
    });
    remove_owned(&paths.staging, |name| name.starts_with("download"));
    remove_owned(&paths.receipts, |name| {
        // Receipts of failed tools stay, so later cleanup or recovery remains possible.
        let needed = failed_tools.iter().any(|tool| {
            if tool == "optimizer" {
                name == "claude_code_hook_kedvio-output-optimizer.json"
            } else {
                name.starts_with(&format!("{tool}-"))
            }
        });
        !needed && is_receipt(name) && (clean || !name.ends_with("_backups"))
    });
    // Everything else remains necessary for integrations whose cleanup failed.
    if clean {
        remove_owned(&paths.runtimes, |name| matches!(name, "node" | "python"));
        if !keep_cache {
            remove_owned(&paths.cache, |name| {
                matches!(name, "codebase-memory" | "markitdown")
            });
        }
        remove_owned(&paths.backups, is_backup);
        remove_owned(&paths.logs, |_| false);
        let _ = fs::remove_file(&paths.state);
        if !keep_cache {
            remove_owned(&paths.artifacts, is_artifact);
            for folder in ["transcripts", "transcripts-claude"] {
                remove_owned(&paths.root.join(folder), |name| {
                    name.starts_with("snapshot") || name == "writer.lock"
                });
            }
            remove_owned(&paths.root.join("credentials"), |name| {
                name.contains("context7")
            });
            remove_owned(&paths.root.join("bin"), |name| {
                name == "kedvio" || name.starts_with("release-engine-")
            });
            remove_owned(&paths.root, is_root_file);
            let kept = paths
                .root
                .read_dir()
                .is_ok_and(|mut left| left.next().is_some());
            if kept {
                println!(
                    "Files that Kedvio didn't create were kept in {}",
                    paths.root.display()
                );
            }
        }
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

/// Removes the entries of `dir` that `owned` recognises, then `dir` itself if nothing is left.
///
/// A linked folder is the user's own choice of place: its entries go, the link and folder stay.
fn remove_owned(dir: &Path, owned: impl Fn(&str) -> bool) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_name().to_str().is_some_and(&owned) {
            let path = entry.path();
            let _ = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            };
        }
    }
    let _ = fs::remove_dir(dir);
}

fn is_receipt(name: &str) -> bool {
    name.ends_with("_backups")
        || Path::new(name).extension().is_some_and(|extension| {
            ["json", "disabled", "bak", "lock", "tmp"]
                .iter()
                .any(|known| extension == *known)
        })
}

fn is_backup(name: &str) -> bool {
    name == "setup-receipts"
        || name.contains(".backup.")
        || ["committed-", "tool-removal-", "artifacts-"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// `<sha256>.log`, its `.meta.json`, and what an interrupted write of either leaves.
fn is_artifact(name: &str) -> bool {
    name.split_once('.')
        .is_some_and(|(id, _)| id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn is_root_file(name: &str) -> bool {
    matches!(
        name,
        "management"
            | "lock"
            | "state.json"
            | "state.tmp"
            | "optimizer.enabled"
            | "metrics.json"
            | "metrics.jsonl"
            | "metrics.lock"
            | "metrics.enabled"
            | "artifacts.pruned"
            | "artifacts.limits.json"
            | "rtk-sandbox-totals.json"
            | "rtk-sandbox-totals.lock"
    ) || [
        "metrics.corrupt.",
        "artifacts.tmp.",
        "artifacts.limits.tmp.",
        ".kedvio-write-",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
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
