//! Update command: updates tools to catalog pinned versions or checks for Kedvio CLI releases.

use std::time::Duration;

use serde::Deserialize;
use tracing::info;

use crate::catalog::load_catalog;
use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::{
    CodebaseMemoryIntegration, Context7Integration, MarkItDownIntegration, PonytailIntegration,
    RtkIntegration, SerenaIntegration, SwitchedOff, check_switched_off_records,
};
use crate::runtime::{NodeRuntime, PythonRuntime};

/// GitHub Release API response subset.
#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
}

/// Checks GitHub API for the latest release of Kedvio CLI.
///
/// Returns `Ok(Some((current, latest)))` if a newer version is available,
/// or `Ok(None)` if up-to-date.
///
/// # Errors
///
/// Returns [`KedvioError`] on network or parsing failure.
pub async fn check_self_update() -> Result<Option<(String, String)>, KedvioError> {
    let current_str = env!("CARGO_PKG_VERSION");
    let current_ver = semver::Version::parse(current_str)
        .map_err(|e| KedvioError::Other(format!("Failed to parse current version: {e}")))?;

    let client = reqwest::Client::builder()
        .user_agent(format!("kedvio/{current_str}"))
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| KedvioError::Other(format!("Failed to build HTTP client: {e}")))?;

    let url = "https://api.github.com/repos/chitrank2050/kedvio/releases/latest";
    let resp = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => {
            return Err(KedvioError::Other(format!(
                "Failed to check for updates from GitHub: {e}"
            )));
        }
    };

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        // GitHub answers 404 for a private repository or one with no published release.
        return Err(KedvioError::Other(
            "no published release is visible on GitHub (404); the repository may be private or have no release yet".to_string(),
        ));
    }
    if !resp.status().is_success() {
        return Err(KedvioError::Other(format!(
            "GitHub release API returned status {}",
            resp.status()
        )));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| KedvioError::Other(format!("Failed to parse GitHub release response: {e}")))?;

    let tag_clean = release.tag_name.trim_start_matches('v');
    let latest_ver = semver::Version::parse(tag_clean).map_err(|e| {
        KedvioError::Other(format!("Failed to parse release tag '{tag_clean}': {e}"))
    })?;

    if latest_ver > current_ver {
        Ok(Some((current_str.to_string(), tag_clean.to_string())))
    } else {
        Ok(None)
    }
}

/// Whether `tool_id` is older than `pinned`, its files are gone, or its last update did not finish.
fn needs_update(paths: &KedvioPaths, tool_id: &str, pinned: &str) -> Result<bool, KedvioError> {
    let active = crate::commands::rollback::current_version(paths, tool_id)?;
    if active.as_deref().is_some_and(|active| {
        active != pinned && crate::management::tool_plan::is_up_to_date(active, pinned)
    }) {
        return Ok(false);
    }
    // Ponytail lives in the agents' plugin folders, not here.
    let files_gone = tool_id != "ponytail"
        && !paths
            .tools
            .join(tool_id)
            .join("versions")
            .join(pinned)
            .exists();
    Ok(active.as_deref() != Some(pinned)
        || files_gone
        || crate::commands::rollback::program_missing(paths, tool_id, pinned)
        || crate::commands::rollback::update_unfinished(paths, tool_id, pinned))
}

/// The clients to update `tool_id` for: only those its receipts record. Checks everything that
/// must be readable for that, so that an update can stop before it changes anything.
fn update_targets<'a>(
    paths: &KedvioPaths,
    adapters: &[&'a dyn ClientAdapter],
    tool_id: &str,
    pinned: &str,
) -> Result<Vec<&'a dyn ClientAdapter>, KedvioError> {
    let setup = format!(
        "run `kedvio setup --tools {tool_id} --client <client>` for each client that should have it"
    );
    let chosen =
        crate::management::tools::chosen_clients(paths, tool_id, pinned).map_err(|error| {
            KedvioError::Other(format!(
                "Cannot read which clients {tool_id} is set up for: {error}. Nothing was changed; move the damaged {tool_id}-<version>.json out of {}, then {setup}",
                paths.receipts.display()
            ))
        })?;
    let targets: Vec<_> = adapters
        .iter()
        .copied()
        .filter(|adapter| {
            chosen
                .iter()
                .any(|client| crate::clients::matches_client(adapter.id(), client.id()))
        })
        .collect();
    if targets.is_empty() {
        return Err(KedvioError::Other(format!(
            "Kedvio has no record of a client that uses {tool_id}. Nothing was changed; {setup}"
        )));
    }
    check_switched_off_records(&targets, tool_id)?;
    Ok(targets)
}

/// Updates an individual tool to its catalog-pinned version, for the clients among `adapters`
/// that it is set up for. Clients where the user switched the tool off keep it off.
///
/// # Errors
///
/// Returns [`KedvioError`] if Kedvio cannot tell which clients use the tool, or if installation
/// or client configuration fails.
pub async fn update_single_tool(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    tool_id: &str,
) -> Result<bool, KedvioError> {
    crate::platform::check_tool(tool_id)?;
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    let entry = catalog.tools.get(tool_id).ok_or_else(|| {
        KedvioError::Other(format!(
            "Tool '{tool_id}' is not in the catalogue. Run `kedvio tools` to see available tools."
        ))
    })?;

    if !needs_update(paths, tool_id, &entry.version)? {
        info!(tool = tool_id, version = %entry.version, "Tool is already at pinned version");
        return Ok(false);
    }
    let adapters = &update_targets(paths, adapters, tool_id, &entry.version)?;

    println!("  Updating {tool_id} to v{}...", entry.version);

    let python_runtime = PythonRuntime::new(paths.clone());
    let node_runtime = NodeRuntime::new(paths.clone());

    match tool_id {
        "markitdown" => {
            python_runtime.ensure_installed().await?;
            let integration =
                MarkItDownIntegration::new(paths.clone(), python_runtime, shell_manager.clone())
                    .with_switched_off(SwitchedOff::Keep);
            integration.install(adapters).await?;
        }
        "context7" => {
            node_runtime.ensure_installed().await?;
            let integration = Context7Integration::new(paths.clone(), node_runtime)
                .with_switched_off(SwitchedOff::Keep);
            integration.install(adapters).await?;
        }
        "serena" => {
            python_runtime.ensure_installed().await?;
            let integration = SerenaIntegration::new(paths.clone(), python_runtime)
                .with_switched_off(SwitchedOff::Keep);
            integration.install(adapters).await?;
        }
        "codebase-memory" => {
            let integration =
                CodebaseMemoryIntegration::new(paths.clone()).with_switched_off(SwitchedOff::Keep);
            integration.install(adapters).await?;
        }
        "ponytail" => {
            let integration = PonytailIntegration::new(paths.clone());
            integration.install(adapters)?;
        }
        "rtk" => {
            let integration = RtkIntegration::new(paths.clone(), shell_manager.clone())
                .with_switched_off(SwitchedOff::Keep);
            integration.install(adapters).await?;
        }
        other => {
            return Err(KedvioError::Other(format!(
                "Unsupported tool for update: {other}"
            )));
        }
    }

    println!("  ✓ Updated {tool_id} to v{}", entry.version);
    Ok(true)
}

/// Executes the `kedvio update` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if update checks or installations fail.
pub async fn run(paths: &KedvioPaths, tool: Option<&str>, check: bool) -> Result<(), KedvioError> {
    if check {
        println!("Checking for Kedvio CLI updates...");
        match check_self_update().await {
            Ok(Some((curr, latest))) => {
                println!("A newer version of kedvio is available: v{latest} (current: v{curr})");
                println!(
                    "To update Kedvio, run: curl -fsSL https://github.com/chitrank2050/kedvio/raw/main/scripts/install.sh | sh"
                );
            }
            Ok(None) => {
                println!("kedvio is up to date (v{})", env!("CARGO_PKG_VERSION"));
            }
            Err(e) => {
                // A failed check is a failure: callers (scripts, the app) read the exit status.
                return Err(KedvioError::Other(format!(
                    "Could not check for updates: {e}"
                )));
            }
        }
        return Ok(());
    }

    let home = crate::core::paths::home()?;

    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home, paths.receipts.clone());
    let shell_manager = ShellManager::from_paths(paths)?;

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];

    if let Some(id) = tool {
        crate::platform::check_tool(id)?;
    } else {
        crate::platform::check_installed_tools(paths)?;
    }
    paths.ensure_dirs()?;
    let _lock = crate::clients::folders::lock(paths)?;

    match tool {
        Some(t) => {
            let updated = update_single_tool(paths, &adapters, &shell_manager, t).await?;
            if !updated {
                println!("Tool '{t}' is already up to date.");
            }
        }
        None => {
            println!("Updating installed tools...");
            let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
            let mut updated_any = false;

            // Only update tools that are currently installed
            let installed: Vec<_> = crate::commands::plan::SUPPORTED_TOOLS
                .into_iter()
                .filter_map(|tool_id| Some((tool_id, catalog.tools.get(tool_id)?)))
                .filter(|(tool_id, _)| {
                    let current_link = paths.tools.join(tool_id).join("current");
                    current_link.symlink_metadata().is_ok()
                })
                .collect();
            // Check every tool first, so one unreadable record does not leave half of them updated.
            for (tool_id, entry) in &installed {
                crate::platform::check_tool(tool_id)?;
                if needs_update(paths, tool_id, &entry.version)? {
                    update_targets(paths, &adapters, tool_id, &entry.version)?;
                }
            }
            for (tool_id, _) in installed {
                if update_single_tool(paths, &adapters, &shell_manager, tool_id).await? {
                    updated_any = true;
                }
            }

            if !updated_any {
                println!("All installed tools are already up to date.");
            }
            // The agents install Ponytail themselves, so updating it means installing it again.
            if catalog.tools.get("ponytail").is_some_and(|entry| {
                crate::commands::rollback::installed_receipt(paths, "ponytail", &entry.version)
                    .is_some()
            }) {
                println!(
                    "Ponytail isn't included. To install it again, run `kedvio update ponytail`."
                );
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

    #[cfg(unix)]
    #[test]
    fn a_newer_tool_is_never_downgraded() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        let tool = paths.tools.join("serena");
        std::fs::create_dir_all(tool.join("versions")).unwrap();
        std::os::unix::fs::symlink("versions/1.10.0", tool.join("current")).unwrap();
        assert!(!needs_update(&paths, "serena", "1.9.0").unwrap());
        assert!(needs_update(&paths, "serena", "1.11.0").unwrap());
    }

    #[test]
    fn every_tool_is_updated_only_for_its_recorded_clients() {
        let temp = tempfile::tempdir().unwrap();
        let (home, receipts) = (temp.path().join("home"), temp.path().join("state/receipts"));
        let claude = ClaudeCodeAdapter::new(home.clone(), receipts.clone());
        let codex = CodexAdapter::new(home.clone(), receipts.clone());
        let opencode = OpenCodeAdapter::new(home, receipts);
        let adapters: [&dyn ClientAdapter; 3] = [&claude, &codex, &opencode];
        let paths = KedvioPaths::from_root(temp.path().join("state"));
        paths.ensure_dirs().unwrap();

        for (tool, entry) in load_catalog().unwrap().tools {
            // The client id that v0.1.0 used for the desktop app is no longer supported.
            for (recorded, expected) in [
                (&["codex"][..], &["codex"][..]),
                (&["claude_code", "claude_desktop"], &["claude"]),
                (&["claude_desktop"], &[]),
            ] {
                let change = ClientChange {
                    entry_type: "test".into(),
                    entry_name: tool.clone(),
                    entry_content: serde_json::Value::Null,
                };
                Receipt {
                    schema_version: RECEIPT_SCHEMA_VERSION,
                    tool: tool.clone(),
                    version: entry.version.clone(),
                    checksum: "test".into(),
                    installed_at: "2026-01-01T00:00:00Z".into(),
                    paths: vec![],
                    clients: recorded
                        .iter()
                        .map(|id| ((*id).to_string(), change.clone()))
                        .collect(),
                    extra: Default::default(),
                }
                .save(&paths.receipts)
                .unwrap();
                let targets = update_targets(&paths, &adapters, &tool, &entry.version);
                let ids: Vec<_> = targets.iter().flatten().map(|a| a.id()).collect();
                assert_eq!(ids, expected, "{tool}");
                assert_eq!(targets.is_err(), expected.is_empty(), "{tool}");
            }
        }
    }
}
