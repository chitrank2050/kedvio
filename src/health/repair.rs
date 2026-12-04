//! Repair engine: plans and executes automated repair actions for drifted components
//! while strictly preserving user customizations.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::catalog::load_catalog;
use crate::catalog::schema::McpEntry;
use crate::clients::ClientAdapter;
use crate::clients::shell::ShellManager;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::health::doctor::DoctorReport;
use crate::health::drift::DriftKind;
use crate::integrations::{MarkItDownIntegration, RtkIntegration};
use crate::runtime::PythonRuntime;
use crate::state::receipt::Receipt;

/// An automated repair action planned by the repair engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepairAction {
    /// Affected tool or runtime ID.
    pub tool_id: String,
    /// Component being repaired (e.g. `current_symlink`, `claude_mcp`).
    pub component: String,
    /// Human-readable description of the planned fix.
    pub description: String,
}

/// Generates a list of safe repair actions from a diagnostic report.
///
/// Filters out any issue categorized as [`DriftKind::UserModified`] to preserve user edits.
pub fn plan_repairs(report: &DoctorReport) -> Vec<RepairAction> {
    report
        .issues
        .iter()
        .filter(|issue| issue.repairable && issue.kind != DriftKind::UserModified)
        .map(|issue| RepairAction {
            tool_id: issue.tool_id.clone(),
            component: issue.component.clone(),
            description: format!("Restore {}: {}", issue.component, issue.description),
        })
        .collect()
}

/// Keeps only the repairs that belong to `tool_id`, or all of them when `tool_id` is `None`.
///
/// Scoping lets a single tool be repaired (for example refreshing a stale RTK hook script)
/// without restoring registrations the user removed from other tools on purpose.
pub fn scope_repairs(actions: Vec<RepairAction>, tool_id: Option<&str>) -> Vec<RepairAction> {
    match tool_id {
        Some(tool_id) => actions
            .into_iter()
            .filter(|action| action.tool_id == tool_id)
            .collect(),
        None => actions,
    }
}

/// Executes planned repairs, returning the count of successful repairs applied.
///
/// # Errors
///
/// Returns [`KedvioError`] if filesystem or configuration restoration fails.
pub fn apply_repairs(
    paths: &KedvioPaths,
    actions: &[RepairAction],
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
) -> Result<usize, KedvioError> {
    let mut fixed_count = 0;
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    let markitdown = MarkItDownIntegration::new(
        paths.clone(),
        PythonRuntime::new(paths.clone()),
        shell_manager.clone(),
    );
    let rtk = RtkIntegration::new(paths.clone(), shell_manager.clone());

    for action in actions {
        info!(
            tool = %action.tool_id,
            component = %action.component,
            "Applying repair"
        );

        if action.tool_id == "metrics" {
            if action.component == "ledger" {
                match crate::metrics::MetricsLedger::load(&paths.metrics) {
                    Ok(ledger) => {
                        ledger.save(&paths.metrics)?;
                        fixed_count += 1;
                    }
                    Err(_) => {
                        let corrupt_backup = paths.metrics.with_extension(format!(
                            "corrupt.{}",
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs()
                        ));
                        let _ = fs::rename(&paths.metrics, &corrupt_backup);
                        let fresh = crate::metrics::MetricsLedger::default();
                        fresh.save(&paths.metrics)?;
                        fixed_count += 1;
                    }
                }
            }
            continue;
        }

        if action.tool_id == "optimizer" {
            match action.component.as_str() {
                "claude_receipt" => {
                    let receipt = paths
                        .receipts
                        .join("claude_code_hook_kedvio-output-optimizer.json");
                    if receipt.exists() {
                        let _ = fs::remove_file(receipt);
                        fixed_count += 1;
                    }
                }
                "opencode_receipt" => {
                    let receipt = paths
                        .receipts
                        .join("opencode_plugin_kedvio-output-optimizer.json");
                    if receipt.exists() {
                        let _ = fs::remove_file(receipt);
                        fixed_count += 1;
                    }
                }
                "claude_hook" => {
                    if let Some(adapter) = adapters.iter().find(|a| a.id() == "claude") {
                        if let Ok(hook) = crate::commands::optimize::optimizer_hook_spec_for(paths)
                        {
                            adapter.install_hook(&hook)?;
                            fixed_count += 1;
                        }
                    }
                }
                "opencode_plugin" => {
                    if let Some(adapter) = adapters.iter().find(|a| a.id() == "opencode") {
                        let addon =
                            crate::commands::optimize::opencode_optimizer_plugin_addon_for(paths)?;
                        adapter.install_plugin(&addon)?;
                        fixed_count += 1;
                    }
                }
                _ => {}
            }
            continue;
        }

        if action.tool_id == "artifacts" {
            if action.component == "store" {
                let store = crate::state::artifacts::ArtifactStore::new(&paths.artifacts);
                if store.prune_default().is_ok() {
                    fixed_count += 1;
                }
            }
            continue;
        }

        if action.component == "cache_alignment" {
            match action.tool_id.as_str() {
                "claude" | "claude_desktop" | "opencode" => {
                    if let Some(adapter) = adapters.iter().find(|a| a.id() == action.tool_id) {
                        let config_path = adapter.managed_files().into_iter().next();
                        if let Some(path) = config_path {
                            if let Ok(Some((val, indent))) = crate::config::json::read_json(&path) {
                                if crate::config::json::write_json(&path, &val, indent, None)
                                    .is_ok()
                                {
                                    fixed_count += 1;
                                }
                            }
                        }
                    }
                }
                "codex" => {
                    if let Some(adapter) = adapters.iter().find(|a| a.id() == "codex") {
                        let config_path = adapter.managed_files().into_iter().next();
                        if let Some(path) = config_path {
                            if let Ok(Some(mut doc)) = crate::config::toml::read_toml(&path) {
                                crate::config::toml::canonicalize_toml_mcp_servers(&mut doc);
                                if crate::config::toml::write_toml(&path, &doc, None).is_ok() {
                                    fixed_count += 1;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            continue;
        }

        match action.component.as_str() {
            "current_symlink" => {
                let tool_dir = paths.tools.join(&action.tool_id);
                let versions_dir = tool_dir.join("versions");
                if let Ok(entries) = fs::read_dir(&versions_dir) {
                    let mut version_dirs: Vec<PathBuf> = entries
                        .flatten()
                        .filter(|e| e.path().is_dir())
                        .map(|e| e.path())
                        .collect();
                    version_dirs.sort();
                    if let Some(latest_version_dir) = version_dirs.last() {
                        let current_symlink = tool_dir.join("current");
                        create_atomic_symlink(latest_version_dir, &current_symlink)?;
                        fixed_count += 1;
                    }
                }
            }
            "wrapper" => {
                if action.tool_id == "rtk" {
                    RtkIntegration::deploy_wrapper(&rtk.version_dir())?;
                    fixed_count += 1;
                }
            }
            "codex_rtk_md" => {
                RtkIntegration::sync_codex_instructions();
                fixed_count += 1;
            }
            "opencode_plugin" => {
                let _ = Command::new(rtk.binary_path())
                    .args(["init", "-g", "--opencode"])
                    .status();
                fixed_count += 1;
            }
            "hook_script" => {
                if action.tool_id == "markitdown" {
                    let hooks_dir = markitdown.hooks_dir();
                    fs::create_dir_all(&hooks_dir)?;
                    let script_path = markitdown.hook_script_path();
                    fs::write(&script_path, markitdown.generate_hook_script())?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755))?;
                    }
                    fixed_count += 1;
                } else if action.tool_id == "rtk" {
                    let hooks_dir = rtk.hooks_dir();
                    fs::create_dir_all(&hooks_dir)?;
                    let script_path = rtk.hook_script_path();
                    fs::write(&script_path, rtk.generate_hook_script())?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755))?;
                    }
                    fixed_count += 1;
                }
            }
            "shell_path" => {
                if action.tool_id == "markitdown" {
                    shell_manager.ensure_path_block(&markitdown.venv_bin_dir())?;
                    fixed_count += 1;
                } else if action.tool_id == "rtk" {
                    shell_manager.ensure_path_block(&rtk.current_symlink())?;
                    let _ = RtkIntegration::deploy_wrapper(&rtk.version_dir());
                    fixed_count += 1;
                }
            }
            comp if comp.ends_with("_guidance") => {
                let client_id = comp.trim_end_matches("_guidance");
                if let Some(adapter) = adapters.iter().find(|a| a.id() == client_id) {
                    if adapter.is_mcp_disabled(&action.tool_id)? {
                        continue;
                    }
                    adapter.sync_mcp_guidance(&action.tool_id)?;
                    fixed_count += 1;
                }
            }
            comp if comp.ends_with("_mcp") => {
                let client_id = comp.trim_end_matches("_mcp");
                let adapter = adapters.iter().find(|a| a.id() == client_id);
                if let Some(adapter) = adapter {
                    if adapter.is_mcp_disabled(&action.tool_id)? {
                        continue;
                    }
                    if let Some(entry) = catalog.tools.get(&action.tool_id) {
                        if let Ok(receipt) =
                            Receipt::load(&paths.receipts, &action.tool_id, &entry.version)
                        {
                            if let Some(change) = receipt.clients.get(client_id) {
                                if let Ok(mcp_entry) =
                                    serde_json::from_value::<McpEntry>(change.entry_content.clone())
                                {
                                    adapter.write_mcp_entry(&action.tool_id, &mcp_entry)?;
                                    fixed_count += 1;
                                }
                            }
                        }
                    }
                }
            }
            comp if comp.ends_with("_instructions") => {
                let client_id = comp.trim_end_matches("_instructions");
                let adapter = adapters.iter().find(|a| a.id() == client_id);
                if let Some(adapter) = adapter {
                    if action.tool_id == "markitdown" {
                        adapter.write_tool_instructions(
                            "markitdown",
                            markitdown.managed_instructions(),
                        )?;
                        fixed_count += 1;
                    } else if action.tool_id == "rtk" {
                        adapter.write_tool_instructions("rtk", rtk.managed_instructions())?;
                        if adapter.id() == "codex" {
                            RtkIntegration::sync_codex_instructions();
                        }
                        fixed_count += 1;
                    }
                }
            }
            _ => {}
        }
    }

    Ok(fixed_count)
}

#[cfg(unix)]
fn create_atomic_symlink(target: &Path, link: &Path) -> Result<(), KedvioError> {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_link = link.with_extension("tmp");
    if tmp_link.exists() || fs::symlink_metadata(&tmp_link).is_ok() {
        let _ = fs::remove_file(&tmp_link);
    }

    std::os::unix::fs::symlink(target, &tmp_link)?;
    fs::rename(&tmp_link, link)?;

    Ok(())
}

#[cfg(not(unix))]
fn create_atomic_symlink(_target: &Path, _link: &Path) -> Result<(), KedvioError> {
    Ok(())
}
