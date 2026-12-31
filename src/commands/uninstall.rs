//! Uninstall command: cleanly and idempotently removes all Kedvio-managed components.

use std::fs;
use std::path::Path;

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
    let home = crate::core::paths::home()?;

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
                "  - Keep caches, saved outputs, usage history and the saved Context7 key (--keep-cache)"
            );
        } else {
            println!("  - Remove cache directory: {}", paths.cache.display());
        }
        println!(
            "  - Remove installation records, backups and settings: {}",
            paths.receipts.display()
        );
        if !keep_cache {
            println!(
                "  - Remove the Kedvio folder, unless it holds files Kedvio didn't create: {}",
                paths.root.display()
            );
        }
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

    let _lock = crate::clients::folders::lock(paths)?;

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

    // Servers added with `mcp connect`, while the receipts that prove Kedvio wrote them exist.
    #[cfg(unix)]
    for (client, error) in crate::commands::mcp::scoped::disconnect_owned(paths) {
        failed_tools.insert(format!("{client}_editor_kedvio"));
        cleanup_errors.push((format!("{client} MCP server"), error));
    }

    // 5. Remove shell profile managed blocks
    if let Err(e) = shell_manager.remove_all_managed_blocks() {
        failed_tools.insert("shell_profiles".to_string());
        cleanup_errors.push(("shell_profiles".to_string(), e));
    }

    // 6. Remove Kedvio's own files. KEDVIO_ROOT can be a folder with other uses, so anything
    // Kedvio doesn't recognise as its own stays.
    let clean = failed_tools.is_empty();
    let mut stuck = Vec::new();
    let mut clear =
        |dir: &Path, owned: &dyn Fn(&str) -> bool| stuck.extend(remove_owned(dir, owned));
    for tool in SUPPORTED_TOOLS {
        let folder = paths.tools.join(tool);
        // Behind a link, the folder can be shared with other programs. Each tool has already
        // removed the versions Kedvio installed.
        let linked = paths.tools.is_symlink() || folder.is_symlink();
        if !failed_tools.contains(tool) && !linked {
            clear(&folder, &|name| {
                crate::integrations::TOOL_ENTRIES.contains(&name)
            });
        }
    }
    if !paths.tools.is_symlink() {
        clear(&paths.tools, &|_| false);
    }
    clear(&paths.staging, &|name| {
        matches!(
            name,
            "download" | "node_runtime" | "python_runtime" | "rtk" | "codebase-memory"
        )
    });
    // Everything else remains necessary for integrations whose cleanup failed.
    if clean {
        clear(&paths.runtimes, &|name| matches!(name, "node" | "python"));
        if !keep_cache {
            clear(&paths.cache, &|name| {
                matches!(name, "codebase-memory" | "markitdown")
            });
        }
        clear(&paths.backups.join("setup-receipts"), &is_backup);
        clear(&paths.backups, &is_backup);
        clear(&paths.logs, &|_| false);
        let _ = fs::remove_file(&paths.state);
        if !keep_cache {
            let _ = crate::metrics::MetricsLedger::remove_staged(&paths.metrics);
            clear(&paths.artifacts, &is_artifact);
            for folder in ["transcripts", "transcripts-claude"] {
                clear(&paths.root.join(folder), &|name| {
                    matches!(name, "snapshot.json" | "writer.lock") || is_record(name)
                });
            }
            clear(&paths.root.join("credentials"), &|name| {
                // An interrupted write leaves a temporary file that can hold the key.
                name == "context7.env" || name.strip_prefix(".tmp").is_some_and(is_temporary_suffix)
            });
            clear(&paths.root.join("bin"), &|name| {
                (name == "kedvio" && remove_binary) || is_record(name)
            });
            let management = paths.root.join("management");
            for bucket in crate::management::BUCKETS {
                clear(&management.join(bucket), &is_record);
            }
            clear(&management, &|name| name == "key" || is_record(name));
            clear(&paths.root, &is_root_file);
        }
    }
    // Records go last, and only if nothing is stuck: they are what lets a retry tell Kedvio's
    // entries from the user's, and name again what was kept. What was removed has already
    // dropped its own.
    // Left only if a plugin couldn't be removed. It is still Kedvio's, and only these say so.
    let plugin = !crate::state::receipt::Receipt::all(&paths.receipts, "ponytail").is_empty();
    if clean && stuck.is_empty() {
        for client in CLIENTS {
            let backups = paths.receipts.join(format!("{client}_backups"));
            stuck.extend(remove_owned(&backups, &is_client_backup));
        }
        stuck.extend(remove_owned(&paths.receipts, &|name| {
            let kept = plugin && (name.starts_with("ponytail-") || name.starts_with("plugins-"));
            is_receipt(name) && !kept
        }));
        if plugin {
            println!(
                "Kedvio's record of the plugin was kept in {}, so running this again can remove the plugin.",
                paths.receipts.display()
            );
        }
    }
    if clean && !keep_cache && stuck.is_empty() {
        // Until now the lock kept other commands out.
        remove_owned(&paths.root, &|name| name == "lock");
        let program = paths.root.join("bin/kedvio");
        let holds_other = |folder: &Path, ours: &Path| {
            folder
                .read_dir()
                .is_ok_and(|left| left.flatten().any(|entry| entry.path() != ours))
        };
        let bin = paths.root.join("bin");
        if program.exists() {
            println!("The kedvio command was kept: {}", program.display());
        }
        if !plugin && (holds_other(&paths.root, &bin) || holds_other(&bin, &program)) {
            println!(
                "Files that Kedvio didn't create were kept in {}",
                paths.root.display()
            );
        }
    }

    if clean {
        name_leftovers(adapters, shell_manager);
    }
    if !stuck.is_empty() {
        failed_tools.insert("files".to_string());
        let error = KedvioError::Other(format!("could not delete {}", stuck.join(", ")));
        cleanup_errors.push(("Kedvio's files".to_string(), error));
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
                fs::remove_file(&exe).map_err(|error| {
                    KedvioError::Other(format!(
                        "Kedvio cleaned up, but its program couldn't be deleted: {error}. Remove it yourself: {}",
                        exe.display()
                    ))
                })?;
                println!("✓ Removed executable binary: {}", exe.display());
            }
        }
    }

    println!("✓ Kedvio and managed tools uninstalled successfully.");
    Ok(())
}

/// Names every hook that still runs a command of Kedvio's, every instructions file and shell
/// profile that still holds a block of Kedvio's, which stays when the user edited it or Kedvio
/// cannot write there, and the copies of the user's files.
fn name_leftovers(adapters: &[&dyn ClientAdapter], shell_manager: &ShellManager) {
    for adapter in adapters {
        let Some(file) = crate::integrations::hook_file(*adapter) else {
            continue;
        };
        for (what, event) in crate::config::hooks::left(&file) {
            println!(
                "{}: the {what} hook under {event} was changed after Kedvio added it, so it was kept in {}. Remove it there; what it runs is gone.",
                adapter.name(),
                file.display()
            );
        }
    }
    let instructions = adapters
        .iter()
        .filter_map(|adapter| crate::integrations::instructions_file(*adapter));
    let mut folders = std::collections::BTreeSet::new();
    for file in instructions.chain(shell_manager.targets().iter().cloned()) {
        let text = fs::read(&file).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        if text.contains("BEGIN KEDVIO ") || text.contains("END KEDVIO ") {
            println!(
                "Text Kedvio added was kept in {}, because it was changed or the file can't be written. Remove what is between the KEDVIO lines there.",
                file.display()
            );
        }
        if let Some(folder) = file.parent() {
            folders.extend([folder.to_path_buf(), folder.join("plugins")]);
        }
    }
    for entry in folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flatten()
        .flatten()
    {
        if entry
            .file_name()
            .to_string_lossy()
            .ends_with(".kedvio-backup")
        {
            println!("A backup was kept: {}", entry.path().display());
        }
    }
}

/// Removes the entries of `dir` that `owned` recognises, what an interrupted settings write leaves
/// there, and then `dir` itself if nothing but Finder's `.DS_Store` is left. Returns the paths it
/// could not delete.
///
/// A linked folder is the user's own choice of place: its entries go, the link and folder stay.
fn remove_owned(dir: &Path, owned: &dyn Fn(&str) -> bool) -> Vec<String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(_) => return vec![dir.display().to_string()],
    };
    let mut stuck = Vec::new();
    for entry in entries.flatten() {
        let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| (!folder && is_unfinished_write(name)) || owned(name))
        {
            let path = entry.path();
            let removed = if folder {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            if removed.is_err() && path.symlink_metadata().is_ok() {
                stuck.push(path.display().to_string());
            }
        }
    }
    let mut left = fs::read_dir(dir).into_iter().flatten().flatten();
    if left.all(|entry| entry.file_name() == ".DS_Store") {
        let _ = fs::remove_file(dir.join(".DS_Store"));
        let _ = fs::remove_dir(dir);
    }
    stuck
}

/// `.kedvio-write-<process>-<number>`, which an interrupted write leaves.
fn is_unfinished_write(name: &str) -> bool {
    name.strip_prefix(".kedvio-write-")
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(process, number)| is_number(process) && is_number(number))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// Client names that start the names of receipts. A name comes before any shorter one it contains.
const CLIENTS: [&str; 11] = [
    "claude_code",
    "claude_desktop",
    "claude%5Fdesktop",
    "claude",
    "codex",
    "opencode",
    "cursor",
    "windsurf",
    "devin",
    "antigravity",
    "vscode",
];

/// Whether `name` is something Kedvio registers with a client, such as `rtk` or `hook_rtk`.
fn is_entry(name: &str) -> bool {
    let id = ["hook_", "plugin_", "editor_"]
        .iter()
        .find_map(|kind| name.strip_prefix(kind))
        .unwrap_or(name);
    SUPPORTED_TOOLS.contains(&id) || id == "kedvio" || id.starts_with("kedvio-")
}

/// A tool's `<tool>-<version>.json`, or a record that starts with a client's name.
fn is_receipt(name: &str) -> bool {
    if crate::clients::folders::is_record(name) {
        return true;
    }
    // These are unfinished copies: the real backup is saved before a configuration is replaced.
    // The recovery files worth keeping sit beside that configuration, which uninstall leaves.
    if name
        .strip_prefix(".kedvio-compact-recovery-")
        .is_some_and(is_temporary_suffix)
    {
        return true;
    }
    let version = |tool: &&str| {
        name.strip_prefix(*tool)
            .and_then(|rest| rest.strip_prefix('-')?.strip_suffix(".json"))
            .is_some_and(|version| version.starts_with(|first: char| first.is_ascii_digit()))
    };
    let client = |client: &&str| name.strip_prefix(*client)?.strip_prefix('_');
    SUPPORTED_TOOLS.iter().any(version)
        || CLIENTS.iter().find_map(client).is_some_and(|record| {
            matches!(
                record,
                "compact_backup.bak"
                    | "compact_receipt.json"
                    | "context7_guidance.json"
                    | "editor.lock"
            ) || [".json", ".disabled", ".config.bak"]
                .iter()
                .any(|end| record.strip_suffix(end).is_some_and(is_entry))
        })
}

fn is_client_backup(name: &str) -> bool {
    let name = name.strip_prefix("before-off-").unwrap_or(name);
    matches!(name, "context7_agents.md.bak" | "context7_skill.md.bak")
        || [".json.bak", ".toml.bak"]
            .iter()
            .any(|end| name.strip_suffix(end).is_some_and(is_entry))
}

/// `<file>.backup.<nanoseconds>`, or a folder of files that a change or removal replaced.
fn is_backup(name: &str) -> bool {
    let time = name
        .rsplit_once(".backup.")
        .map(|(_, time)| time)
        .or_else(|| name.strip_prefix("committed-"));
    is_record(name)
        || time.is_some_and(|time| time.len() >= 19 && time.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `name` contains the random 32-digit id that Kedvio puts in the names of its records.
fn is_record(name: &str) -> bool {
    let (stem, extension) = name.split_once('.').unwrap_or((name, ""));
    matches!(extension, "" | "json" | "md" | "backup" | "tmp")
        && stem.split('-').any(|part| {
            part.len() == 32 && part.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// The six random characters that end the name of a temporary file.
fn is_temporary_suffix(name: &str) -> bool {
    name.len() == 6 && name.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `<sha256>.log`, its `.meta.json`, and what an interrupted write of either leaves.
fn is_artifact(name: &str) -> bool {
    name.split_once('.').is_some_and(|(id, rest)| {
        id.len() == 64
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && (matches!(rest, "log" | "meta.json")
                || rest
                    .strip_prefix("meta.")
                    .unwrap_or(rest)
                    .strip_prefix("tmp.")
                    .is_some_and(is_number))
    })
}

fn is_root_file(name: &str) -> bool {
    matches!(
        name,
        "state.json"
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
    ) || ["artifacts.tmp.", "artifacts.limits.tmp."]
        .iter()
        .any(|prefix| name.strip_prefix(prefix).is_some_and(is_number))
        || name
            .strip_prefix("metrics.corrupt.")
            .is_some_and(|time| time.split('.').all(is_number))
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
        "Remove Kedvio's tools, settings, usage history, saved outputs and saved Context7 key? To keep the history, saved outputs and key, cancel and run `kedvio uninstall --keep-cache`."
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
