//! Setup orchestrator: coordinates client detection, plan generation, confirmation,
//! runtime and tool installation with real-time progress bars, and final verification.

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::time::Instant;

use dialoguer::{MultiSelect, theme::ColorfulTheme};
use indicatif::{ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};

use crate::clients::shell::ShellManager;
use crate::clients::{
    ClaudeCodeAdapter, ClientAdapter, CodexAdapter, DetectedClient, OpenCodeAdapter,
};
use crate::commands::plan::{SetupPlan, build_plan, print_plan};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::{
    CodebaseMemoryIntegration, Context7Integration, MarkItDownIntegration, PonytailIntegration,
    RtkIntegration, SerenaIntegration,
};
use crate::runtime::{NodeRuntime, PythonRuntime};
use crate::state::receipt::Receipt;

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
        .defaults(&vec![true; labels.len()])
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
) -> Result<SetupPlan, KedvioError> {
    let Some(selected_clients) = selected_clients else {
        return build_plan(paths, None, target_client);
    };

    let mut combined = SetupPlan {
        clients: Vec::new(),
        runtime_steps: Vec::new(),
        tool_steps: Vec::new(),
    };
    for client in selected_clients {
        let plan = build_plan(paths, None, Some(client))?;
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
        let plan = build_setup_plan(&paths, Some(&selected), None).unwrap();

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
pub async fn run(
    paths: &KedvioPaths,
    client: Option<&str>,
    dry_run: bool,
    yes: bool,
    json: bool,
    compact: bool,
) -> Result<(), KedvioError> {
    if let Some(target) = client {
        crate::clients::validate_client_id(target)?;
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
    let selected_clients = if should_prompt_for_clients(
        client,
        dry_run,
        yes,
        json,
        io::stdin().is_terminal() && io::stdout().is_terminal(),
    ) && !build_plan(paths, None, None)?.is_empty()
    {
        let detected: Vec<DetectedClient> = adapters
            .iter()
            .filter_map(|adapter| adapter.detect())
            .collect();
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
    dry_run: bool,
    yes: bool,
    json: bool,
    compact: bool,
) -> Result<(), KedvioError> {
    if let Some(target) = target_client {
        crate::clients::validate_client_id(target)?;
    }

    let plan = build_setup_plan(paths, selected_clients, target_client)?;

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

    if plan.is_empty() {
        let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;
        for adapter in &target_adapters {
            if adapter.read_mcp_entry("context7")?.is_some() {
                adapter.sync_mcp_guidance("context7")?;
            }
        }
        if compact {
            compact_selected_configurations(paths, &target_adapters, json)?;
        }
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

    if !yes && !json {
        print_plan(&plan);
        println!();
        print!("Apply? [Y/n] ");
        io::stdout()
            .flush()
            .map_err(|e| KedvioError::Other(format!("I/O error: {e}")))?;

        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .map_err(|e| KedvioError::Other(format!("I/O error: {e}")))?;

        let trimmed = input.trim();
        if trimmed.eq_ignore_ascii_case("n") || trimmed.eq_ignore_ascii_case("no") {
            println!("Setup cancelled by user.");
            return Ok(());
        }
        println!();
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
        )
        .await?;
        pb.finish_and_clear();
        if !json {
            println!("  ✓ Installed {}", step.name);
        }
    }

    for adapter in &target_adapters {
        if adapter.read_mcp_entry("context7")?.is_some() {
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

/// Executes one fixed catalog tool step for both interactive and reviewed setup.
pub(crate) async fn install_tool_step(
    paths: &KedvioPaths,
    name: &str,
    adapters: &[&dyn ClientAdapter],
    shell_manager: &ShellManager,
    client_executable: Option<&std::path::Path>,
    stop: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
) -> Result<(), KedvioError> {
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
            let integration = Context7Integration::new(paths.clone(), node_runtime.clone());
            integration.install(adapters).await?;
        }
        "Serena" => {
            let integration = SerenaIntegration::new(paths.clone(), python_runtime.clone());
            integration.install(adapters).await?;
        }
        "Codebase Memory" => {
            let integration = CodebaseMemoryIntegration::new(paths.clone());
            integration.install(adapters).await?;
        }
        "Ponytail" => {
            let integration = if let Some(executable) = client_executable {
                let executable = executable
                    .to_str()
                    .ok_or_else(|| KedvioError::Other("Client executable must be UTF-8".into()))?;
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
}
