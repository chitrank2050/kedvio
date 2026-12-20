//! Setup orchestrator: coordinates client detection, plan generation, confirmation,
//! runtime and tool installation with real-time progress bars, and final verification.

use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::time::Instant;

use dialoguer::{MultiSelect, theme::ColorfulTheme};
use indicatif::{ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};

use crate::clients::shell::ShellManager;
use crate::clients::{
    ClaudeCodeAdapter, ClientAdapter, CodexAdapter, DetectedClient, OpenCodeAdapter,
};
use crate::commands::plan::{
    SUPPORTED_TOOLS, SetupPlan, build_plan_for_tools, print_plan, resolve_tools,
};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::{
    CodebaseMemoryIntegration, Context7Integration, MarkItDownIntegration, PonytailIntegration,
    RtkIntegration, SerenaIntegration, SwitchedOff,
};
use crate::runtime::{NodeRuntime, PythonRuntime};
use crate::state::receipt::Receipt;

fn select_tools() -> Result<Option<Vec<String>>, KedvioError> {
    let labels: Vec<_> = SUPPORTED_TOOLS
        .iter()
        .map(|id| {
            if *id == "codebase-memory" {
                "codebase-memory (separate opt-in; detached per-user local daemon)"
            } else {
                id
            }
        })
        .collect();
    let selected = MultiSelect::with_theme(&ColorfulTheme::default())
        .with_prompt("Select tools to install (Space toggles, Enter confirms)")
        .items(&labels)
        .defaults(&[false; SUPPORTED_TOOLS.len()])
        .interact_opt()
        .map_err(|error| KedvioError::Other(format!("Tool selection failed: {error}")))?;
    Ok(selected.map(|indices| {
        indices
            .into_iter()
            .map(|index| SUPPORTED_TOOLS[index].to_string())
            .collect()
    }))
}

fn confirmed(input: &str) -> bool {
    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn select_clients(detected: &[DetectedClient]) -> Result<Option<Vec<String>>, KedvioError> {
    if detected.is_empty() {
        return Ok(None);
    }
    let labels: Vec<String> = detected
        .iter()
        .map(|client| format!("{} ({})", client.name, client.version))
        .collect();
    let selected = MultiSelect::with_theme(&ColorfulTheme::default())
        .with_prompt("Select clients to configure (Space toggles, Enter confirms)")
        .items(&labels)
        .defaults(&vec![false; labels.len()])
        .interact_opt()
        .map_err(|error| KedvioError::Other(format!("Client selection failed: {error}")))?;

    Ok(selected.map(|indices| selected_client_ids(detected, &indices)))
}

fn should_prompt_for_clients(
    client: Option<&str>,
    dry_run: bool,
    yes: bool,
    json: bool,
    interactive_terminal: bool,
) -> bool {
    client.is_none() && !dry_run && !yes && !json && interactive_terminal
}

fn selected_client_ids(detected: &[DetectedClient], indices: &[usize]) -> Vec<String> {
    indices
        .iter()
        .filter_map(|index| detected.get(*index).map(|client| client.id.to_string()))
        .collect()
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

    fn client(id: &'static str, name: &'static str) -> DetectedClient {
        DetectedClient {
            id,
            name,
            version: "1.0".to_string(),
            capabilities: Vec::new(),
        }
    }

    #[test]
    fn only_explicit_affirmative_input_confirms_setup() {
        for input in ["", "\n", "n", "no", "anything"] {
            assert!(!confirmed(input));
        }
        assert!(confirmed("y"));
        assert!(confirmed(" YES\n"));
    }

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
    fn selection_maps_only_confirmed_clients() {
        let detected = [
            client("claude", "Claude Code"),
            client("claude_desktop", "Claude Desktop"),
            client("codex", "Codex CLI"),
        ];
        assert_eq!(selected_client_ids(&detected, &[0, 2]), ["claude", "codex"]);
        assert!(selected_client_ids(&detected, &[]).is_empty());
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
    let tools = if tools.is_empty() && preset.is_none() && interactive && !yes && !json && !dry_run
    {
        match select_tools()? {
            Some(tools) if !tools.is_empty() => resolve_tools(&tools, None, client)?,
            _ => {
                println!("Setup cancelled; no tools selected.");
                return Ok(());
            }
        }
    } else {
        resolve_tools(tools, preset, client)?
    };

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
        match select_clients(&detected)? {
            Some(clients) if !clients.is_empty() => Some(clients),
            _ => {
                println!("Setup cancelled; no changes were made.");
                return Ok(());
            }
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

    let mut plan = build_setup_plan(paths, selected_clients, target_client, tools, preset)?;
    if tools.iter().any(|tool| tool == "codebase-memory") {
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
        if json || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            return Err(KedvioError::Other("Applying setup requires --yes in unattended or --json mode; use --dry-run to preview".into()));
        }
        print_plan(&plan);
        print!("Apply? [y/N] ");
        io::stdout()
            .flush()
            .map_err(|error| KedvioError::Other(format!("I/O error: {error}")))?;
        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .map_err(|error| KedvioError::Other(format!("I/O error: {error}")))?;
        if !confirmed(&input) {
            println!("Setup cancelled by user.");
            return Ok(());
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
        let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;
        for adapter in &target_adapters {
            if tools.iter().any(|tool| tool == "context7")
                && adapter.read_mcp_entry("context7")?.is_some()
            {
                adapter.sync_mcp_guidance("context7")?;
            }
        }
        if compact {
            compact_selected_configurations(paths, &target_adapters, json)?;
        }
        drop(_lock);
        apply_preset_settings(paths, preset, target_client)?;
        if json {
            let result = SetupResult {
                plan,
                verifications: Vec::new(),
                duration_secs: 0.0,
            };
            let json_output = serde_json::to_string_pretty(&result)
                .map_err(|e| KedvioError::Other(format!("Serialization error: {e}")))?;
            println!("{json_output}");
        } else {
            println!("Kedvio Setup");
            println!();
            println!("All runtimes and tools are already installed and up to date!");
        }
        return Ok(());
    }

    let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;

    let start_time = Instant::now();

    let python_runtime = PythonRuntime::new(paths.clone());
    let node_runtime = NodeRuntime::new(paths.clone());

    // 1. Ensure runtimes if needed
    for step in &plan.runtime_steps {
        let pb = create_spinner(&format!("Downloading {}", step.name));
        if step.name.contains("Python") {
            python_runtime.ensure_installed().await?;
        } else if step.name.contains("Node") {
            node_runtime.ensure_installed().await?;
        }
        pb.finish_and_clear();
        if !json {
            println!("  ✓ Installed {}", step.name);
        }
    }

    // 2. Install each planned tool
    for step in &plan.tool_steps {
        let pb = create_spinner(&format!("Installing {}", step.name));
        install_tool_step(
            paths,
            &step.name,
            &target_adapters,
            &shell_manager,
            None,
            None,
            SwitchedOff::Enable,
        )
        .await?;
        pb.finish_and_clear();
        if !json {
            println!("  ✓ Installed {}", step.name);
        }
    }

    for adapter in &target_adapters {
        if tools.iter().any(|tool| tool == "context7")
            && adapter.read_mcp_entry("context7")?.is_some()
        {
            adapter.sync_mcp_guidance("context7")?;
        }
    }

    // 3. Build verification items
    let mut verifications = Vec::new();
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
        if let Ok(Some(receipt)) = find_latest_receipt(&paths.receipts, tool_id) {
            let summary = summarize_client_changes(&receipt);
            verifications.push(VerificationItem {
                id: tool_id.to_string(),
                name: tool_name.to_string(),
                integration_summary: summary,
                verification_scope: "local_installation_and_configuration".into(),
                verified: true,
            });
        }
    }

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
    } else {
        println!();
        println!("Local verification summary (MCP/documentation access not checked):");
        for item in &verifications {
            println!("  ✓ {:<16} {}", item.name, item.integration_summary);
        }
        println!();
        println!("Total time: {:.1}s", elapsed);
    }

    Ok(())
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

fn find_latest_receipt(
    receipts_dir: &std::path::Path,
    tool: &str,
) -> Result<Option<Receipt>, KedvioError> {
    if !receipts_dir.exists() {
        return Ok(None);
    }

    let entries = match std::fs::read_dir(receipts_dir) {
        Ok(e) => e,
        Err(_) => return Ok(None),
    };

    let prefix = format!("{tool}-");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(&prefix) && name_str.ends_with(".json") {
            let content = std::fs::read_to_string(entry.path())
                .map_err(|e| KedvioError::Other(format!("Failed to read receipt: {e}")))?;
            let receipt: Receipt = serde_json::from_str(&content)
                .map_err(|e| KedvioError::Other(format!("Failed to parse receipt: {e}")))?;
            return Ok(Some(receipt));
        }
    }

    Ok(None)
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
        return Err(KedvioError::Other("Existing install receipt is unsupported; preserve its ownership evidence before retrying".into()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(1_048_577)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err(KedvioError::Other(
            "Install receipt exceeded the supported limit".into(),
        ));
    }
    let receipt: Receipt = serde_json::from_slice(&bytes).map_err(|_| {
        KedvioError::Other(
            "Install receipt is corrupt; preserve its ownership evidence before retrying".into(),
        )
    })?;
    if receipt.schema_version != crate::state::receipt::RECEIPT_SCHEMA_VERSION
        || receipt.tool != tool
        || receipt.version != version
        || receipt.checksum.is_empty()
    {
        return Err(KedvioError::Other("Install receipt identity is incompatible; preserve its ownership evidence before retrying".into()));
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
        Ok(_) => return Err(KedvioError::Other("Installer replaced its receipt with an unsupported file; inspect receipt backups before recovery".into())),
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
            return Err(KedvioError::Other("Install receipt changed while preparing its backup; retry before modifying client configuration".into()));
        }
    }
    let outcome = async {
        installation.await?;
        let mut installed = install_receipt_snapshot(&path, tool, version)?
            .ok_or_else(|| KedvioError::Other("Installer completed without a verified install receipt".into()))?.receipt;
        if let Some(previous) = &previous {
            if installed.checksum != previous.receipt.checksum {
                return Err(KedvioError::Other("Installer receipt source identity changed; prior client ownership was not adopted".into()));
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
                "{error}; receipt recovery incomplete: {recovery}; client or filesystem changes may remain; inspect {}",
                backups.display()
            )));
        }
        return Err(KedvioError::Other(format!(
            "{error}; client or filesystem changes may remain; inspect {} for receipt recovery evidence",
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
