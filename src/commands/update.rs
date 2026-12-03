//! Update command: updates tools to catalog pinned versions or checks for Kedvio CLI releases.

use std::path::PathBuf;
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
    RtkIntegration, SerenaIntegration,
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

/// Updates an individual tool to its catalog-pinned version.
///
/// # Errors
///
/// Returns [`KedvioError`] if installation or client configuration fails.
pub async fn update_single_tool(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    tool_id: &str,
) -> Result<bool, KedvioError> {
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    let entry = catalog
        .tools
        .get(tool_id)
        .ok_or_else(|| KedvioError::Other(format!("Tool '{tool_id}' not found in catalog")))?;

    // Check currently active version via current symlink
    let active_ver = crate::commands::rollback::current_version(paths, tool_id)?;
    if let Some(ref active) = active_ver {
        if active == &entry.version {
            info!(tool = tool_id, version = %entry.version, "Tool is already at pinned version");
            return Ok(false);
        }
    }

    println!("  Updating {tool_id} to v{}...", entry.version);

    let python_runtime = PythonRuntime::new(paths.clone());
    let node_runtime = NodeRuntime::new(paths.clone());

    match tool_id {
        "markitdown" => {
            python_runtime.ensure_installed().await?;
            let integration =
                MarkItDownIntegration::new(paths.clone(), python_runtime, shell_manager.clone());
            integration.install(adapters).await?;
        }
        "context7" => {
            node_runtime.ensure_installed().await?;
            let integration = Context7Integration::new(paths.clone(), node_runtime);
            integration.install(adapters).await?;
        }
        "serena" => {
            python_runtime.ensure_installed().await?;
            let integration = SerenaIntegration::new(paths.clone(), python_runtime);
            integration.install(adapters).await?;
        }
        "codebase-memory" => {
            let integration = CodebaseMemoryIntegration::new(paths.clone());
            integration.install(adapters).await?;
        }
        "ponytail" => {
            let integration = PonytailIntegration::new(paths.clone());
            integration.install(adapters)?;
        }
        "rtk" => {
            let integration = RtkIntegration::new(paths.clone(), shell_manager.clone());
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
                    "Update command: cargo install --git https://github.com/chitrank2050/kedvio"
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

    let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;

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

            let ordered_tool_ids = [
                "markitdown",
                "context7",
                "serena",
                "codebase-memory",
                "ponytail",
                "rtk",
            ];

            for tool_id in ordered_tool_ids {
                // Only update tools that are currently installed
                let current_link = paths.tools.join(tool_id).join("current");
                let is_installed = current_link.exists() || current_link.symlink_metadata().is_ok();
                if is_installed {
                    if let Some(entry) = catalog.tools.get(tool_id) {
                        let active = crate::commands::rollback::current_version(paths, tool_id)?;
                        if active.as_deref() != Some(&entry.version)
                            && update_single_tool(paths, &adapters, &shell_manager, tool_id).await?
                        {
                            updated_any = true;
                        }
                    }
                }
            }

            if !updated_any {
                println!("All installed tools are already up to date.");
            }
        }
    }

    Ok(())
}
