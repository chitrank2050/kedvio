//! Setup orchestrator: coordinates client detection, plan generation, confirmation,
//! runtime and tool installation with real-time progress bars, and final verification.

mod guided;

use std::io::{self, IsTerminal, Read};
use std::time::Instant;

use indicatif::{ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};

use crate::clients::shell::ShellManager;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, OpenCodeAdapter};
use crate::commands::plan::{SetupPlan, build_plan_for_tools, print_plan, resolve_tools};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::health::repair::{missing_hooks, restore_hook};
use crate::integrations::{
    CodebaseMemoryIntegration, Context7Integration, MarkItDownIntegration, PonytailIntegration,
    RtkIntegration, SerenaIntegration, SwitchedOff,
};
use crate::runtime::{NodeRuntime, PythonRuntime};
use crate::state::receipt::Receipt;

fn should_prompt_for_clients(
    client: Option<&str>,
    dry_run: bool,
    yes: bool,
    json: bool,
    interactive_terminal: bool,
) -> bool {
    client.is_none() && !dry_run && !yes && !json && interactive_terminal
}

fn build_setup_plan(
    paths: &KedvioPaths,
    selected_clients: Option<&[String]>,
    target_client: Option<&str>,
    tools: &[String],
    preset: Option<&str>,
) -> Result<SetupPlan, KedvioError> {
    let Some(selected_clients) = selected_clients else {
        return build_plan_for_tools(paths, None, target_client, tools);
    };

    let mut combined = SetupPlan {
        clients: Vec::new(),
        runtime_steps: Vec::new(),
        tool_steps: Vec::new(),
        hook_steps: Vec::new(),
    };
    for client in selected_clients {
        let client_tools = if preset.is_some() {
            resolve_tools(&[], preset, Some(client))?
        } else {
            tools.to_vec()
        };
        let plan = build_plan_for_tools(paths, None, Some(client), &client_tools)?;
        for info in plan.clients {
            if !combined
                .clients
                .iter()
                .any(|existing| existing.id == info.id)
            {
                combined.clients.push(info);
            }
        }
        append_unique_steps(&mut combined.runtime_steps, plan.runtime_steps);
        append_unique_steps(&mut combined.tool_steps, plan.tool_steps);
    }
    Ok(combined)
}

fn append_unique_steps(
    target: &mut Vec<crate::commands::plan::PlanStep>,
    additions: Vec<crate::commands::plan::PlanStep>,
) {
    for step in additions {
        if !target.iter().any(|existing| existing.name == step.name) {
            target.push(step);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn client_picker_is_limited_to_interactive_default_setup() {
        assert!(should_prompt_for_clients(None, false, false, false, true));
        assert!(!should_prompt_for_clients(
            Some("codex"),
            false,
            false,
            false,
            true
        ));
        assert!(!should_prompt_for_clients(None, true, false, false, true));
        assert!(!should_prompt_for_clients(None, false, true, false, true));
        assert!(!should_prompt_for_clients(None, false, false, true, true));
        assert!(!should_prompt_for_clients(None, false, false, false, false));
    }

    #[test]
    fn selected_client_plans_are_merged_without_duplicate_install_steps() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
        let selected = vec!["claude".to_string(), "codex".to_string()];
        let tools = resolve_tools(&[], Some("recommended"), None).unwrap();
        let plan =
            build_setup_plan(&paths, Some(&selected), None, &tools, Some("recommended")).unwrap();

        let mut tool_names: Vec<_> = plan
            .tool_steps
            .iter()
            .map(|step| step.name.as_str())
            .collect();
        tool_names.sort_unstable();
        tool_names.dedup();
        assert_eq!(tool_names.len(), plan.tool_steps.len());

        let mut runtime_names: Vec<_> = plan
            .runtime_steps
            .iter()
            .map(|step| step.name.as_str())
            .collect();
        runtime_names.sort_unstable();
        runtime_names.dedup();
        assert_eq!(runtime_names.len(), plan.runtime_steps.len());
    }
}

/// Verification summary item for a completed tool installation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationItem {
    /// Tool ID.
    pub id: String,
    /// Tool display name.
    pub name: String,
    /// Summary of client integrations (e.g. `mcp(claude, codex)`).
    pub integration_summary: String,
    /// Scope of this verification; excludes live MCP/documentation access.
    pub verification_scope: String,
    /// Whether the local verification succeeded.
    pub verified: bool,
}

/// Complete setup execution result for JSON serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupResult {
    /// Plan that was executed.
    pub plan: SetupPlan,
    /// Verification summary items.
    pub verifications: Vec<VerificationItem>,
    /// Total duration in seconds.
    pub duration_secs: f64,
}

/// Executes the setup orchestrator using system default client adapters and paths.
///
/// # Errors
///
/// Returns [`KedvioError`] if client detection, plan building, or installation fails.
#[allow(clippy::too_many_arguments)]
pub async fn run(
    paths: &KedvioPaths,
    client: Option<&str>,
    tools: &[String],
    preset: Option<&str>,
    dry_run: bool,
    yes: bool,
    json: bool,
    compact: bool,
) -> Result<(), KedvioError> {
    if let Some(target) = client {
        crate::clients::validate_client_id(target)?;
    }

    let interactive = io::stdin().is_terminal() && io::stdout().is_terminal();
    let guide = interactive && !yes && !json && !dry_run;
    if guide {
        guided::begin()?;
    }
    let tools = if guide && tools.is_empty() && preset.is_none() {
        match guided::tools(paths)? {
            Some(tools) => resolve_tools(&tools, None, client)?,
            None => return guided::cancelled(),
        }
    } else {
        resolve_tools(tools, preset, client)?
    };

    let home = crate::core::paths::home()?;

    let claude = ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = CodexAdapter::new(home.clone(), paths.receipts.clone());
    let opencode = OpenCodeAdapter::new(home, paths.receipts.clone());
    let shell_manager = ShellManager::from_paths(paths)?;

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex, &opencode];
    let selected_clients = if preset.is_none()
        && should_prompt_for_clients(
            client,
            dry_run,
            yes,
            json,
            io::stdin().is_terminal() && io::stdout().is_terminal(),
        )
        && !build_plan_for_tools(paths, None, client, &tools)?.is_empty()
    {
        let detected = crate::clients::detection::unprobed_cli_clients();
        match guided::clients(&detected)? {
            Some(clients) => Some(clients),
            None => return guided::cancelled(),
        }
    } else {
        None
    };
    run_with_adapters_selected(
        paths,
        &adapters,
        shell_manager,
        client,
        selected_clients.as_deref(),
        &tools,
        preset,
        true,
        dry_run,
        yes,
        json,
        compact,
    )
    .await
}

/// Executes the setup orchestrator with explicit client adapters and shell manager.
///
/// Enables isolated unit and integration testing without depending on global user directories.
/// Client versions remain unprobed because injected adapters do not authorize launching PATH clients.
///
/// # Errors
///
/// Returns [`KedvioError`] if plan building, confirmation, or any installation step fails.
#[allow(clippy::too_many_arguments)]
pub async fn run_with_adapters(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: ShellManager,
    target_client: Option<&str>,
    tools: &[String],
    dry_run: bool,
    yes: bool,
    json: bool,
    compact: bool,
) -> Result<(), KedvioError> {
    run_with_adapters_selected(
        paths,
        adapters,
        shell_manager,
        target_client,
        None,
        tools,
        None,
        false,
        dry_run,
        yes,
        json,
        compact,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_with_adapters_selected(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    shell_manager: ShellManager,
    target_client: Option<&str>,
    selected_clients: Option<&[String]>,
    tools: &[String],
    preset: Option<&str>,
    probe_versions: bool,
    dry_run: bool,
    yes: bool,
    json: bool,
    compact: bool,
) -> Result<(), KedvioError> {
    if let Some(target) = target_client {
        crate::clients::validate_client_id(target)?;
        if matches!(preset, Some("full" | "focused"))
            && !adapters
                .iter()
                .any(|adapter| crate::clients::matches_client(adapter.id(), target))
        {
            return Err(KedvioError::Other(format!(
                "Preset setup does not support client {target}"
            )));
        }
    }

    for tool in tools {
        crate::platform::check_tool(tool)?;
    }
    let mut plan = build_setup_plan(paths, selected_clients, target_client, tools, preset)?;
    let guide =
        !yes && !json && !dry_run && io::stdin().is_terminal() && io::stdout().is_terminal();
    // The guided review says this in plain words.
    if !guide && tools.iter().any(|tool| tool == "codebase-memory") {
        eprintln!("{}", crate::commands::plan::CODEBASE_MEMORY_NOTICE);
    }

    let target_adapters: Vec<&dyn ClientAdapter> = match (target_client, selected_clients) {
        (_, Some(selected)) => adapters
            .iter()
            .copied()
            .filter(|adapter| {
                selected
                    .iter()
                    .any(|client| crate::clients::matches_client(adapter.id(), client))
            })
            .collect(),
        (Some(target), None) => adapters
            .iter()
            .copied()
            .filter(|a| crate::clients::matches_client(a.id(), target))
            .collect(),
        (None, None) => adapters.to_vec(),
    };
    // The agents install Ponytail themselves, in whichever folder they read.
    let only_ponytail = !tools.is_empty() && tools.iter().all(|tool| tool == "ponytail");
    for message in target_adapters
        .iter()
        .filter(|_| !only_ponytail)
        .filter_map(|adapter| crate::clients::unread_folder(*adapter))
    {
        eprintln!("Warning: {message}.");
    }

    plan.hook_steps = missing_hooks(paths, &target_adapters, tools)?
        .into_iter()
        .map(|(adapter, hook)| crate::commands::plan::PlanStep {
            name: format!("{} hook", hook.id),
            action: "Put back".into(),
            detail: adapter.name().into(),
            estimated_size: None,
        })
        .collect();

    crate::commands::plan::describe_preset(preset);
    if json && !dry_run && matches!(preset, Some("full" | "focused")) {
        return Err(KedvioError::Other(
            "Apply this preset without --json; use --json --dry-run for a structured preview"
                .into(),
        ));
    }

    if dry_run {
        if json {
            let json_output = serde_json::to_string_pretty(&plan)
                .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;
            println!("{json_output}");
        } else {
            print_plan(&plan);
        }
        return Ok(());
    }

    if !yes {
        if !guide {
            return Err(KedvioError::Other("Applying setup requires --yes in unattended or --json mode; use --dry-run to preview".into()));
        }
        if !guided::confirm(&plan)? {
            return guided::cancelled();
        }
    }

    if probe_versions {
        for client in &mut plan.clients {
            if let Some(detected) = target_adapters
                .iter()
                .find(|adapter| crate::clients::matches_client(adapter.id(), &client.id))
                .and_then(|adapter| adapter.detect())
            {
                client.version = detected.version;
            }
        }
    }

    paths.ensure_dirs()?;

    if plan.is_empty() {
        let _lock = crate::clients::folders::lock(paths)?;
        for adapter in &target_adapters {
            if tools.iter().any(|tool| tool == "context7")
                && adapter.read_mcp_entry("context7")?.is_some()
            {
                adapter.sync_mcp_guidance("context7")?;
            }
        }
        let restored = restore_hooks(paths, &target_adapters, tools, json)?;
        if compact {
            compact_selected_configurations(paths, &target_adapters, json)?;
        }
        drop(_lock);
        apply_preset_settings(paths, preset, target_client)?;
        let verifications = verify_tools(paths, tools)?;
        for item in verifications.iter().filter(|item| !item.verified) {
            eprintln!(
                "Warning: {}. Run `kedvio doctor`.",
                item.integration_summary
            );
        }
        if json {
            let result = SetupResult {
                plan,
                verifications,
                duration_secs: 0.0,
            };
            let json_output = serde_json::to_string_pretty(&result)
                .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;
            println!("{json_output}");
        } else if guide {
            cliclack::outro(if restored {
                "Everything you chose is installed."
            } else {
                "Everything you chose is already installed and up to date."
            })?;
        } else {
            println!("Kedvio Setup");
            println!();
            println!(
                "{}",
                if restored {
                    "All runtimes and tools are installed."
                } else {
                    "All runtimes and tools are already installed and up to date!"
                }
            );
        }
        return Ok(());
    }

    let _lock = crate::clients::folders::lock(paths)?;

    let start_time = Instant::now();

    let python_runtime = PythonRuntime::new(paths.clone());
    let node_runtime = NodeRuntime::new(paths.clone());

    // 1. Ensure runtimes if needed
    for step in &plan.runtime_steps {
        let progress = guided::Progress::start(guide, &format!("Downloading {}", step.name));
        let result = if step.name.contains("Python") {
            python_runtime.ensure_installed().await.map(drop)
        } else if step.name.contains("Node") {
            node_runtime.ensure_installed().await.map(drop)
        } else {
            Ok(())
        };
        progress.end(result, &step.name, json)?;
    }

    // 2. Install each planned tool
    for step in &plan.tool_steps {
        let progress = guided::Progress::start(guide, &format!("Installing {}", step.name));
        let result = install_tool_step(
            paths,
            &step.name,
            &target_adapters,
            &shell_manager,
            None,
            None,
            SwitchedOff::Enable,
        )
        .await;
        progress.end(result, &step.name, json)?;
    }

    for adapter in &target_adapters {
        if tools.iter().any(|tool| tool == "context7")
            && adapter.read_mcp_entry("context7")?.is_some()
        {
            adapter.sync_mcp_guidance("context7")?;
        }
    }

    restore_hooks(paths, &target_adapters, tools, json)?;

    let verifications = verify_tools(paths, tools)?;

    if compact {
        compact_selected_configurations(paths, &target_adapters, json)?;
    }
    let elapsed = start_time.elapsed().as_secs_f64();

    drop(_lock);
    apply_preset_settings(paths, preset, target_client)?;

    if json {
        let result = SetupResult {
            plan,
            verifications,
            duration_secs: elapsed,
        };
        let json_output = serde_json::to_string_pretty(&result)
            .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;
        println!("{json_output}");
    } else if guide && verifications.iter().all(|item| item.verified) {
        guided::finished(&plan, elapsed)?;
    } else {
        println!();
        println!("Local verification summary (MCP/documentation access not checked):");
        for item in &verifications {
            let mark = if item.verified { "✓" } else { "!" };
            println!("  {mark} {:<16} {}", item.name, item.integration_summary);
        }
        println!();
        println!("Total time: {:.1}s", elapsed);
    }

    Ok(())
}

/// Puts back hooks that were removed from a client's settings since `tools` were installed.
fn restore_hooks(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    tools: &[String],
    json: bool,
) -> Result<bool, KedvioError> {
    let mut any = false;
    for (adapter, hook) in missing_hooks(paths, adapters, tools)? {
        if restore_hook(adapter, &hook)? {
            any = true;
            if !json {
                println!("Put back the {} hook in {}.", hook.id, adapter.name());
            }
        }
    }
    Ok(any)
}

// The caller holds the setup lock; reacquiring it through the MCP command would fail.
fn compact_selected_configurations(
    paths: &KedvioPaths,
    adapters: &[&dyn ClientAdapter],
    json: bool,
) -> Result<(), KedvioError> {
    if !json {
        println!("Compacting selected embedded MCP configuration metadata...");
    }
    for adapter in adapters {
        let saved = adapter
            .compact_configuration(&paths.receipts, Some(false))
            .map_err(|error| KedvioError::Other(format!(
                "Setup completed, but requested configuration compaction failed for {}: {error}. Completed installations were kept; no rollback was performed.",
                adapter.name()
            )))?;
        if !json {
            println!(
                "  {}: {saved} configuration bytes removed; model-context savings unverified",
                adapter.name()
            );
        }
    }
    Ok(())
}

fn create_spinner(msg: &str) -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    if let Ok(style) = ProgressStyle::with_template("{spinner:.cyan} {msg}") {
        pb.set_style(style);
    }
    pb.set_message(msg.to_string());
    pb.enable_steady_tick(std::time::Duration::from_millis(80));
    pb
}

/// Checks the installation record of each selected tool.
fn verify_tools(
    paths: &KedvioPaths,
    tools: &[String],
) -> Result<Vec<VerificationItem>, KedvioError> {
    let mut verifications = Vec::new();
    let catalogue =
        crate::catalog::load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    let tools_order = [
        ("markitdown", "MarkItDown"),
        ("context7", "Context7"),
        ("serena", "Serena"),
        ("codebase-memory", "Codebase Memory"),
        ("ponytail", "Ponytail"),
        ("rtk", "RTK"),
    ];

    for (tool_id, tool_name) in tools_order {
        if !tools.iter().any(|selected| selected == tool_id) {
            continue;
        }
        let entry = catalogue
            .tools
            .get(tool_id)
            .ok_or_else(|| KedvioError::Other("Setup tool is missing from the catalogue".into()))?;
        verifications.push(verify_receipt(paths, tool_id, tool_name, &entry.version));
    }
    Ok(verifications)
}

fn verify_receipt(paths: &KedvioPaths, tool: &str, name: &str, version: &str) -> VerificationItem {
    let path = paths
        .receipts
        .join(crate::state::receipt::receipt_file_name(tool, version));
    let (verified, integration_summary) = match install_receipt_snapshot(&path, tool, version) {
        Ok(Some(snapshot)) => (true, summarize_client_changes(&snapshot.receipt)),
        Ok(None) => (false, format!("Missing receipt for {tool} {version}")),
        Err(error) => (false, format!("Could not verify {tool} {version}: {error}")),
    };
    VerificationItem {
        id: tool.into(),
        name: name.into(),
        integration_summary,
        verification_scope: "local_installation_and_configuration".into(),
        verified,
    }
}

fn summarize_client_changes(receipt: &Receipt) -> String {
    let mut parts = Vec::new();
    let mut mcp_clients = Vec::new();
    let mut hook_clients = Vec::new();
    let mut inst_clients = Vec::new();
    let mut plugin_clients = Vec::new();

    for (client_id, change) in &receipt.clients {
        match change.entry_type.as_str() {
            "mcp" => mcp_clients.push(client_id.as_str()),
            "hook" => hook_clients.push(client_id.as_str()),
            "instructions" => inst_clients.push(client_id.as_str()),
            "plugin" => plugin_clients.push(client_id.as_str()),
            _ => {}
        }
    }

    if !mcp_clients.is_empty() {
        parts.push(format!("mcp({})", mcp_clients.join(", ")));
    }
    if !hook_clients.is_empty() {
        parts.push(format!("hook({})", hook_clients.join(", ")));
    }
    if !inst_clients.is_empty() {
        parts.push(format!("instructions({})", inst_clients.join(", ")));
    }
    if !plugin_clients.is_empty() {
        parts.push(format!("plugin({})", plugin_clients.join(", ")));
    }

    if parts.is_empty() {
        "installed".to_string()
    } else {
        parts.join(" + ")
    }
}

struct InstallReceiptSnapshot {
    receipt: Receipt,
    bytes: Vec<u8>,
}

fn install_receipt_snapshot(
    path: &std::path::Path,
    tool: &str,
    version: &str,
) -> Result<Option<InstallReceiptSnapshot>, KedvioError> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if !metadata.is_file() || metadata.len() > 1_048_576 {
        return Err(KedvioError::Other(format!(
            "Kedvio can't use the installation record at {}. It must be a regular file no larger than 1 MiB. Back it up before attempting a repair.",
            path.display()
        )));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(1_048_577)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err(KedvioError::Other(format!(
            "The installation record at {} exceeds 1 MiB. Back it up before attempting a repair.",
            path.display()
        )));
    }
    let receipt: Receipt = serde_json::from_slice(&bytes).map_err(|_| {
        KedvioError::Other(format!(
            "Kedvio can't read the installation record at {}. Back it up before attempting a repair. It records which settings Kedvio manages.",
            path.display()
        ))
    })?;
    if receipt.schema_version != crate::state::receipt::RECEIPT_SCHEMA_VERSION
        || receipt.tool != tool
        || receipt.version != version
        || receipt.checksum.is_empty()
    {
        return Err(KedvioError::Other(format!(
            "The installation record at {} is incompatible with {tool} {version}. Back it up before attempting a repair.",
            path.display()
        )));
    }
    Ok(Some(InstallReceiptSnapshot { receipt, bytes }))
}

fn restore_install_receipt(
    paths: &KedvioPaths,
    path: &std::path::Path,
    previous: Option<&InstallReceiptSnapshot>,
) -> Result<(), KedvioError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.len() <= 1_048_576 => {
            // Keep a failed installer's evidence separately; restoring the ledger is not
            // a claim that its client configuration or filesystem effects were rolled back.
            crate::state::backup::BackupManager::new(paths.backups.join("setup-receipts")).backup(path)?;
        }
        Ok(_) => return Err(KedvioError::Other("The installer replaced the installation record with an unsupported file. Check the backups before restoring it.".into())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {},
        Err(error) => return Err(error.into()),
    }
    if let Some(previous) = previous {
        crate::config::atomic_write(path, &previous.bytes)?;
    } else {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

async fn install_preserving_receipt(
    paths: &KedvioPaths,
    tool: &str,
    version: &str,
    installation: impl std::future::Future<Output = Result<(), KedvioError>>,
) -> Result<(), KedvioError> {
    let path = paths
        .receipts
        .join(crate::state::receipt::receipt_file_name(tool, version));
    let previous = install_receipt_snapshot(&path, tool, version)?;
    let backups = paths.backups.join("setup-receipts");
    if previous.is_some() {
        crate::state::backup::BackupManager::new(backups.clone()).backup(&path)?;
        if install_receipt_snapshot(&path, tool, version)?.map(|current| current.bytes)
            != previous.as_ref().map(|snapshot| snapshot.bytes.clone())
        {
            return Err(KedvioError::Other("The installation record changed during backup. Retry before changing agent settings.".into()));
        }
    }
    let outcome = async {
        installation.await?;
        let mut installed = install_receipt_snapshot(&path, tool, version)?
            .ok_or_else(|| KedvioError::Other("The installer finished without a verified installation record.".into()))?.receipt;
        if let Some(previous) = &previous {
            if installed.checksum != previous.receipt.checksum {
                return Err(KedvioError::Other("The installation checksum changed. Kedvio did not copy the previous agent settings into the new record.".into()));
            }
            for (id, change) in &previous.receipt.clients {
                if !installed.clients.keys().any(|selected| crate::clients::matches_client(selected, id)) {
                    installed.clients.insert(id.clone(), change.clone());
                }
            }
            for (key, value) in &previous.receipt.extra {
                installed.extra.entry(key.clone()).or_insert_with(|| value.clone());
            }
            for owned in &previous.receipt.paths {
                if !installed.paths.contains(owned) { installed.paths.push(owned.clone()); }
            }
            installed.save(&paths.receipts)?;
        }
        Ok(())
    }.await;
    if let Err(error) = outcome {
        if let Err(recovery) = restore_install_receipt(paths, &path, previous.as_ref()) {
            return Err(KedvioError::Other(format!(
                "{error} Could not restore the installation record: {recovery}. Files or agent settings may have changed. Check {}",
                backups.display()
            )));
        }
        return Err(KedvioError::Other(format!(
            "{error} Files or agent settings may have changed. Check {} for backup records.",
            backups.display()
        )));
    }
    Ok(())
}

/// Executes one fixed catalog tool step for both interactive and reviewed setup.
pub(crate) async fn install_tool_step(
    paths: &KedvioPaths,
    name: &str,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    client_executable: Option<&std::path::Path>,
    stop: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    switched_off: SwitchedOff,
) -> Result<(), KedvioError> {
    let tool = match name {
        "MarkItDown" => "markitdown",
        "Context7" => "context7",
        "Serena" => "serena",
        "Codebase Memory" => "codebase-memory",
        "Ponytail" => "ponytail",
        "RTK" => "rtk",
        _ => return Err(KedvioError::Other("Unsupported setup tool".into())),
    };
    let entry = crate::catalog::load_catalog()
        .map_err(|error| KedvioError::Other(error.to_string()))?
        .tools
        .remove(tool)
        .ok_or_else(|| KedvioError::Other("Setup tool is missing from the catalogue".into()))?;
    let installation = async {
        let python_runtime = PythonRuntime::new(paths.clone());
        let node_runtime = NodeRuntime::new(paths.clone());
        match name {
            "MarkItDown" => {
                let integration = MarkItDownIntegration::new(
                    paths.clone(),
                    python_runtime.clone(),
                    shell_manager.clone(),
                );
                integration.install(adapters).await?;
            }
            "Context7" => {
                let integration = Context7Integration::new(paths.clone(), node_runtime.clone())
                    .with_switched_off(switched_off);
                integration.install(adapters).await?;
            }
            "Serena" => {
                let integration = SerenaIntegration::new(paths.clone(), python_runtime.clone())
                    .with_switched_off(switched_off);
                integration.install(adapters).await?;
            }
            "Codebase Memory" => {
                let integration =
                    CodebaseMemoryIntegration::new(paths.clone()).with_switched_off(switched_off);
                integration.install(adapters).await?;
            }
            "Ponytail" => {
                let integration = if let Some(executable) = client_executable {
                    let executable = executable.to_str().ok_or_else(|| {
                        KedvioError::Other("Client executable must be UTF-8".into())
                    })?;
                    PonytailIntegration::with_binaries(paths.clone(), executable, executable)
                } else {
                    PonytailIntegration::new(paths.clone())
                };
                let integration = if let Some(stop) = stop {
                    integration
                        .with_execution_limits(std::time::Duration::from_secs(120), move || stop())
                } else {
                    integration
                };
                integration.install(adapters)?;
            }
            "RTK" => {
                let integration = RtkIntegration::new(paths.clone(), shell_manager.clone());
                integration.install(adapters).await?;
            }
            _ => {
                return Err(KedvioError::Other("Unsupported setup tool".into()));
            }
        }
        Ok(())
    };
    if tool == "ponytail" {
        installation.await
    } else {
        install_preserving_receipt(paths, tool, &entry.version, installation).await
    }
}

#[cfg(test)]
#[path = "setup_receipt_tests.rs"]
mod receipt_preservation_tests;

fn apply_preset_settings(
    paths: &KedvioPaths,
    preset: Option<&str>,
    client: Option<&str>,
) -> Result<(), KedvioError> {
    use crate::commands::mcp::{self, McpAction};
    if !matches!(preset, Some("full" | "focused")) {
        return Ok(());
    }
    for tool in ["codebase-memory", "context7", "serena"] {
        let tool = tool.to_string();
        let client = client.map(str::to_owned);
        let action = if preset == Some("full") || tool == "codebase-memory" {
            McpAction::Enable { tool, client }
        } else {
            McpAction::Disable { tool, client }
        };
        mcp::run(paths, action)?;
    }
    if preset == Some("focused") {
        if client.is_none_or(|id| crate::clients::matches_client("codex", id)) {
            let home = directories::BaseDirs::new().ok_or_else(|| {
                KedvioError::Other("could not resolve user home directory".into())
            })?;
            crate::management::optimizer::enable_client(paths, home.home_dir(), "codex")?;
        }
        crate::metrics::MetricsLedger::set_recording_enabled(
            &paths.metrics,
            &paths.metrics_lock,
            true,
        )?;
    }
    Ok(())
}
