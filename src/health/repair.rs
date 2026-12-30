//! Repair engine: plans and executes automated repair actions for drifted components
//! while strictly preserving user customizations.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::catalog::load_catalog;
use crate::catalog::schema::McpEntry;
use crate::clients::shell::ShellManager;
use crate::clients::{ClientAdapter, HookSpec};
use crate::commands::rollback::{installed_receipt, list_versions};
use crate::config::hooks::HookState;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::health::doctor::{DoctorReport, recorded_hook};
use crate::health::drift::DriftKind;
use crate::integrations::{MarkItDownIntegration, PonytailIntegration, RtkIntegration};
use crate::runtime::PythonRuntime;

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
            description: if issue.component == "helper_socket" {
                format!("Remove the dead socket: {}", issue.description)
            } else {
                format!("Restore {}: {}", issue.component, issue.description)
            },
        })
        // Clearing out the store is the one repair that deletes something of the person's.
        .map(|mut action| {
            if action.component == "store" {
                action.description = action.description.replacen(
                    "Restore store: ",
                    "Delete saved full outputs past your limits: ",
                    1,
                );
            }
            action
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

/// Hooks that installed `tools` added to these clients and that are no longer there.
pub(crate) fn missing_hooks<'a>(
    paths: &KedvioPaths,
    adapters: &[&'a dyn ClientAdapter],
    tools: &[String],
) -> Result<Vec<(&'a dyn ClientAdapter, HookSpec)>, KedvioError> {
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    let mut missing = Vec::new();
    for tool in tools {
        let Some(receipt) = catalog
            .tools
            .get(tool)
            .and_then(|entry| installed_receipt(paths, tool, &entry.version))
        else {
            continue;
        };
        for adapter in adapters {
            let hook = receipt
                .clients
                .get(adapter.id())
                .and_then(|change| recorded_hook(tool, change));
            if let Some(hook) = hook {
                let state = adapter.hook_state(&hook)?;
                if matches!(state, HookState::Missing | HookState::NotInstalled) {
                    missing.push((*adapter, hook));
                }
            }
        }
    }
    Ok(missing)
}

/// Puts a hook back, reporting whether the client now has it. A hook the user edited stays theirs.
pub(crate) fn restore_hook(
    adapter: &dyn ClientAdapter,
    hook: &HookSpec,
) -> Result<bool, KedvioError> {
    adapter.install_hook(hook)?;
    let restored = adapter.hook_state(hook)? == HookState::Registered;
    if !restored {
        eprintln!(
            "  ⚠ [{}] The hook in {} has changed since, so it was left alone",
            hook.id,
            adapter.name()
        );
    }
    Ok(restored)
}

/// Counts a restored RTK client file, reporting a failure without stopping the other repairs.
fn restored(result: Result<bool, KedvioError>) -> usize {
    match result {
        Ok(restored) => usize::from(restored),
        Err(error) => {
            eprintln!("  ⚠ [rtk] Could not restore a client file: {error}");
            0
        }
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

    // The installed version may predate the one this Kedvio pins.
    let rtk_version_dir = catalog
        .tools
        .get("rtk")
        .and_then(|entry| installed_receipt(paths, "rtk", &entry.version))
        .map_or_else(
            || rtk.version_dir(),
            |receipt| rtk.versions_dir().join(receipt.version),
        );

    for action in actions {
        info!(
            tool = %action.tool_id,
            component = %action.component,
            "Applying repair"
        );

        if action.tool_id == "metrics" {
            if action.component == "ledger" {
                crate::metrics::MetricsLedger::repair(&paths.metrics)?;
                fixed_count += 1;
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
                            fixed_count += usize::from(restore_hook(*adapter, &hook)?);
                        }
                    }
                }
                "opencode_plugin" => {
                    if let Some(adapter) = adapters.iter().find(|a| a.id() == "opencode") {
                        // The person may have edited or turned it off while the plan was on screen.
                        let receipt = paths
                            .receipts
                            .join("opencode_plugin_kedvio-output-optimizer.json");
                        let Some(plugin) = adapter
                            .managed_files()
                            .into_iter()
                            .nth(2)
                            .map(|dir| dir.join("kedvio-output-optimizer.js"))
                        else {
                            continue;
                        };
                        let still_needed = paths.optimizer_enabled.is_file()
                            && receipt.exists()
                            && (!plugin.exists()
                                || crate::commands::optimize::opencode_plugin_outdated(
                                    paths, &receipt, &plugin,
                                ));
                        if !still_needed {
                            eprintln!(
                                "  ⚠ [optimizer] The OpenCode plugin has changed since, so it was left alone"
                            );
                            continue;
                        }
                        crate::state::backup::BackupManager::new(paths.backups.clone())
                            .backup(&plugin)?;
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
            let backups = crate::state::backup::BackupManager::new(paths.backups.clone());
            match action.tool_id.as_str() {
                "claude" | "claude_desktop" | "opencode" => {
                    if let Some(adapter) = adapters.iter().find(|a| a.id() == action.tool_id) {
                        let config_path = adapter.managed_files().into_iter().next();
                        if let Some(path) = config_path {
                            if let Ok(Some((val, indent))) = crate::config::json::read_json(&path) {
                                backups.backup(&path)?;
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
                                backups.backup(&path)?;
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
                let versions = list_versions(paths, &action.tool_id)?;
                if let Some(latest) = versions.last() {
                    let latest_version_dir = tool_dir.join("versions").join(latest);
                    create_atomic_symlink(&latest_version_dir, &tool_dir.join("current"))?;
                    fixed_count += 1;
                }
            }
            "wrapper" => {
                if action.tool_id == "rtk" {
                    RtkIntegration::deploy_wrapper(&rtk_version_dir)?;
                    fixed_count += 1;
                }
            }
            "codex_rtk_md" => {
                if let Some(adapter) = adapters.iter().find(|a| a.id() == "codex") {
                    fixed_count += restored(rtk.restore_codex_guidance(*adapter));
                }
            }
            "opencode_plugin" => {
                if let Some(adapter) = adapters.iter().find(|a| a.id() == "opencode") {
                    fixed_count += restored(rtk.restore_opencode_plugin(*adapter));
                }
            }
            "claude_plugin" | "codex_plugin" if action.tool_id == "ponytail" => {
                let client_id = action.component.trim_end_matches("_plugin");
                if let Some(adapter) = adapters.iter().find(|a| a.id() == client_id) {
                    match PonytailIntegration::new(paths.clone()).install(&[*adapter]) {
                        Ok(_) => fixed_count += 1,
                        // One client's plugin command must not stop the other repairs.
                        Err(error) => eprintln!(
                            "  ⚠ [ponytail] Could not restore it in {}: {error}",
                            adapter.name()
                        ),
                    }
                }
            }
            #[cfg(unix)]
            "helper_socket" => {
                use crate::integrations::codebase_memory::{runtime_root, stuck_sockets};
                // Looked up again, so a helper that has started since then is left alone.
                for socket in stuck_sockets(&runtime_root()) {
                    match fs::remove_file(socket) {
                        Ok(()) => fixed_count += 1,
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                        Err(error) => return Err(error.into()),
                    }
                }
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
            "claude_hook" => {
                let hooks = missing_hooks(paths, adapters, std::slice::from_ref(&action.tool_id))?;
                for (adapter, hook) in hooks {
                    fixed_count += usize::from(restore_hook(adapter, &hook)?);
                }
            }
            "shell_path" => {
                if action.tool_id == "markitdown" {
                    shell_manager.ensure_path_block(&markitdown.venv_bin_dir())?;
                    fixed_count += 1;
                } else if action.tool_id == "rtk" {
                    shell_manager.ensure_path_block(&rtk.current_symlink())?;
                    let _ = RtkIntegration::deploy_wrapper(&rtk_version_dir);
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
                        if let Some(receipt) =
                            installed_receipt(paths, &action.tool_id, &entry.version)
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
                            restored(rtk.restore_codex_guidance(*adapter));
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
