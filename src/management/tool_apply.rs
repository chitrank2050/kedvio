//! Executes reviewed tool intent through shared installers and receipt-aware adapters.

use super::{
    apply::OperationResult,
    error::Error,
    plan::{ManagedClient, ManagementRequest},
    storage::Store,
    tool_plan::{self, Action},
    tools,
};
use crate::{
    clients::{ClientAdapter, HookSpec, ShellManager},
    core::paths::KedvioPaths,
    state::receipt::{ClientChange, Receipt},
};
use std::path::Path;

fn boundary(paths: &KedvioPaths, result: &OperationResult) -> Result<(), Error> {
    if Store::open(paths)?
        .read::<bool>("cancellations", &result.id)?
        .unwrap_or(false)
    {
        return Err(Error::Cancelled);
    }
    Ok(())
}
fn completed(
    paths: &KedvioPaths,
    result: &mut OperationResult,
    detail: String,
) -> Result<(), Error> {
    result.committed.push(detail);
    Store::open(paths)?.write("operations", &result.id, result)
}
fn recorded(receipt: &Receipt, client: ManagedClient) -> Option<(&str, &ClientChange)> {
    receipt
        .clients
        .iter()
        .find(|(id, _)| crate::clients::matches_client(id, client.id()))
        .map(|(id, change)| (id.as_str(), change))
}

pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
    result: &mut OperationResult,
) -> Result<(), Error> {
    let intent = tool_plan::intent(request).ok_or(Error::InvalidPlan)?;
    let entry = tool_plan::entry(intent.tool)?;
    let snapshot = tool_plan::selected(paths, home, intent.tool)?;
    let version = snapshot
        .current_version
        .as_deref()
        .unwrap_or(&entry.version);
    match intent.action {
        Action::Install | Action::Update | Action::Repair => {
            // Installers write a receipt per selected client; preserve previously recorded clients.
            let mut records = tools::owned_receipts(paths, &snapshot)?.into_iter();
            let mut previous = records.next();
            if let Some(previous) = &mut previous {
                for retained in records {
                    for (id, change) in retained.clients {
                        previous.clients.entry(id).or_insert(change);
                    }
                }
            }
            for client in intent.clients {
                boundary(paths, result)?;
                super::setup::apply_plan(
                    paths,
                    home,
                    *client,
                    intent.executable,
                    result,
                    tool_plan::recipe(paths, *client, &entry)?,
                    false,
                    intent.action.switched_off(),
                )?;
                let left_off = entry.integration == "mcp"
                    && super::setup::adapter(paths, home, *client)?
                        .is_mcp_disabled(intent.tool)
                        .map_err(|_| Error::Recovery)?;
                let mut receipt =
                    tools::receipt(paths, intent.tool, &entry.version)?.ok_or(Error::Recovery)?;
                if let Some(previous) = &previous {
                    for (id, change) in &previous.clients {
                        receipt
                            .clients
                            .entry(id.clone())
                            .or_insert_with(|| change.clone());
                    }
                }
                receipt.save(&paths.receipts).map_err(|_| Error::Storage)?;
                if entry.integration == "mcp" && !left_off {
                    let (_, change) = recorded(&receipt, *client).ok_or(Error::Recovery)?;
                    if tools::client_entry(home, *client, intent.tool)?
                        .and_then(|value| serde_json::to_value(value).ok())
                        .as_ref()
                        != Some(&change.entry_content)
                    {
                        return Err(Error::Recovery);
                    }
                }
                if entry.integration != "plugin" && !left_off {
                    let refreshed = tool_plan::selected(paths, home, intent.tool)?;
                    if !refreshed
                        .clients
                        .iter()
                        .any(|state| state.client == client.id() && state.status == "configured")
                    {
                        return Err(Error::Recovery);
                    }
                }
                previous = Some(receipt);
                completed(
                    paths,
                    result,
                    format!("{}:{}:{}", intent.action.id(), intent.tool, client.id()),
                )?;
            }
        }
        Action::Rollback => {
            boundary(paths, result)?;
            let version = tool_plan::rollback_target(&snapshot)?;
            let tool = super::private::directory(&paths.tools.join(intent.tool), false)?;
            let target = paths.tools.join(intent.tool).join("versions").join(version);
            super::private::directory(&target, false)?;
            let temporary = format!(".rollback-{}", result.id);
            rustix::fs::symlinkat(&target, &tool, &temporary).map_err(|_| Error::Storage)?;
            if rustix::fs::renameat(&tool, &temporary, &tool, "current").is_err() {
                let _ = rustix::fs::unlinkat(&tool, &temporary, rustix::fs::AtFlags::empty());
                return Err(Error::Storage);
            }
            if std::fs::read_link(paths.tools.join(intent.tool).join("current"))
                .ok()
                .as_ref()
                != Some(&target)
            {
                return Err(Error::Recovery);
            }
            completed(
                paths,
                result,
                format!("rollback-tool:{}:{}", intent.tool, version),
            )?;
        }
        Action::Remove => {
            for client in intent.clients {
                boundary(paths, result)?;
                let change = tools::owned_change(paths, home, &snapshot, *client)?;
                let adapter = super::setup::adapter(paths, home, *client)?;
                super::setup::backup(
                    paths,
                    home,
                    *client,
                    intent.executable,
                    &result.id,
                    &tool_plan::recipe(paths, *client, &entry)?,
                    false,
                )?;
                remove_registration(
                    paths,
                    home,
                    adapter.as_ref(),
                    *client,
                    &intent,
                    &change,
                    result,
                )?;
                // Retained versions must not resurrect a deliberately removed registration.
                let versions = if snapshot.installed_versions.is_empty() {
                    vec![version.to_string()]
                } else {
                    snapshot.installed_versions.clone()
                };
                for version in &versions {
                    if let Some(mut receipt) = tools::receipt(paths, intent.tool, version)? {
                        receipt
                            .clients
                            .retain(|id, _| !crate::clients::matches_client(id, client.id()));
                        receipt.save(&paths.receipts).map_err(|_| Error::Storage)?;
                    }
                }
                completed(
                    paths,
                    result,
                    format!("remove-tool:{}:{}", intent.tool, client.id()),
                )?;
            }
            let versions = if snapshot.installed_versions.is_empty() {
                vec![version.to_string()]
            } else {
                snapshot.installed_versions.clone()
            };
            let mut any_clients = false;
            for version in &versions {
                any_clients |= tools::receipt(paths, intent.tool, version)?
                    .is_some_and(|receipt| !receipt.clients.is_empty());
            }
            if !any_clients {
                boundary(paths, result)?;
                retain_removed_files(paths, home, intent.tool, &versions, &result.id)?;
                completed(
                    paths,
                    result,
                    format!("retained-removed-tool:{}", intent.tool),
                )?;
            }
        }
    }
    Ok(())
}

fn remove_registration(
    paths: &KedvioPaths,
    home: &Path,
    adapter: &dyn ClientAdapter,
    client: ManagedClient,
    intent: &tool_plan::Intent<'_>,
    change: &ClientChange,
    result: &OperationResult,
) -> Result<(), Error> {
    let tool = intent.tool;
    let executable = intent.executable;
    match change.entry_type.as_str() {
        "mcp" => {
            let current = tools::client_entry(home, client, tool)?;
            if current
                .and_then(|value| serde_json::to_value(value).ok())
                .as_ref()
                != Some(&change.entry_content)
            {
                return Err(Error::StalePlan);
            }
            adapter.remove_mcp_entry(tool).map_err(|_| Error::Storage)?;
            if tools::client_entry(home, client, tool)?.is_some() {
                return Err(Error::Recovery);
            }
        }
        "instructions" => {
            let expected = change
                .entry_content
                .get("instructions")
                .and_then(|value| value.as_str())
                .ok_or(Error::Storage)?;
            if adapter
                .read_managed_instructions()
                .and_then(|body| {
                    crate::clients::instructions::tool_instructions(&body, tool, Some(expected))
                })
                .as_deref()
                .map(str::trim)
                != Some(expected.trim())
            {
                return Err(Error::StalePlan);
            }
            adapter
                .remove_tool_instructions(tool, expected)
                .map_err(|_| Error::Storage)?;
            if tool == "rtk" {
                crate::integrations::rtk::RtkIntegration::remove_owned_codex_guidance(
                    adapter, change,
                )
                .map_err(|_| Error::Storage)?;
                crate::integrations::rtk::RtkIntegration::remove_owned_opencode_plugin(
                    adapter, change,
                )
                .map_err(|_| Error::Storage)?;
            }
            if tools::instructions(home, client)?
                .and_then(|body| {
                    crate::clients::instructions::tool_instructions(&body, tool, Some(expected))
                })
                .is_some()
            {
                return Err(Error::Recovery);
            }
        }
        "hook" => {
            let hook: HookSpec =
                serde_json::from_value(change.entry_content.clone()).map_err(|_| Error::Storage)?;
            if hook.id != tool || client != ManagedClient::Claude {
                return Err(Error::Unsupported);
            }
            adapter.remove_hook(&hook).map_err(|_| Error::Storage)?;
            // The adapter keeps its hook receipt if a customized registration was preserved.
            if paths
                .receipts
                .join(format!("claude_code_hook_{}.json", hook.id))
                .exists()
            {
                return Err(Error::Recovery);
            }
        }
        "plugin" if tool == "ponytail" => {
            let executable = executable.ok_or(Error::Prerequisite)?;
            let entry = tool_plan::entry(tool)?;
            let options = entry.plugin.ok_or(Error::Unsupported)?;
            let addon = crate::clients::PluginAddon {
                id: entry.id,
                name: entry.name,
                version: entry.version,
                client: client.id().into(),
                marketplace: Some(options.marketplace),
                plugin_ref: Some(options.plugin_ref),
            };
            let stop_paths = paths.clone();
            let id = result.id.clone();
            let stop = std::sync::Arc::new(move || {
                Store::open(&stop_paths)
                    .and_then(|store| store.read::<bool>("cancellations", &id))
                    .map_or(true, |value| value.unwrap_or(false))
            });
            adapter
                .remove_plugin_with_executable(&addon, executable, stop)
                .map_err(|_| Error::Recovery)?;
        }
        _ => return Err(Error::Unsupported),
    }
    Ok(())
}

fn retain_removed_files(
    paths: &KedvioPaths,
    home: &Path,
    tool: &str,
    versions: &[String],
    operation: &str,
) -> Result<(), Error> {
    let backup = paths.backups.join(format!("tool-removal-{operation}"));
    let destination = super::private::directory(&backup, true)?;
    if paths
        .tools
        .join(tool)
        .try_exists()
        .map_err(|_| Error::Storage)?
    {
        super::private::directory(&paths.tools.join(tool), false)?;
        let tools = super::private::directory(&paths.tools, false)?;
        rustix::fs::renameat(&tools, tool, &destination, tool).map_err(|_| Error::Storage)?;
    }
    let receipts = super::private::directory(&paths.receipts, false)?;
    for version in versions {
        let file = crate::state::receipt::receipt_file_name(tool, version);
        rustix::fs::renameat(&receipts, &file, &destination, &file).map_err(|_| Error::Storage)?;
    }
    let shell = ShellManager::from_home(home);
    // Shared runtimes and unrelated shell blocks remain installed.
    for selected in [
        paths.tools.join(tool).join("current"),
        paths.tools.join(tool).join("current/bin"),
    ] {
        shell
            .remove_path_block(&selected)
            .map_err(|_| Error::Storage)?;
        for profile in [".zshenv", ".zprofile", ".zshrc"] {
            if let Some(bytes) =
                super::read::in_home(home, Path::new(profile)).map_err(|_| Error::UnsafePath)?
            {
                let text = std::str::from_utf8(&bytes).map_err(|_| Error::Storage)?;
                if text
                    .split_once(crate::clients::shell::MANAGED_BLOCK_BEGIN)
                    .and_then(|(_, rest)| rest.split_once(crate::clients::shell::MANAGED_BLOCK_END))
                    .is_some_and(|(block, _)| block.contains(selected.to_string_lossy().as_ref()))
                {
                    return Err(Error::Recovery);
                }
            }
        }
    }
    Ok(())
}
