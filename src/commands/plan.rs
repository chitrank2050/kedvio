//! Plan command: builds and displays planned setup actions without making changes.

use serde::{Deserialize, Serialize};

use crate::catalog::load_catalog;
use crate::clients::DetectedClient;
use crate::clients::detection::unprobed_cli_clients;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::runtime::{NodeRuntime, PythonRuntime};
use crate::state::receipt::Receipt;

/// Supported explicit tool IDs in deterministic installation order.
pub const SUPPORTED_TOOLS: [&str; 6] = [
    "markitdown",
    "context7",
    "serena",
    "codebase-memory",
    "ponytail",
    "rtk",
];

/// Recommended bundle; Codebase Memory requires separate explicit selection.
pub const RECOMMENDED_TOOLS: [&str; 5] = ["markitdown", "context7", "serena", "ponytail", "rtk"];

/// Review disclosure for the separately selected Codebase Memory integration.
pub const CODEBASE_MEMORY_NOTICE: &str = "Codebase Memory starts a detached per-user local coordination daemon for MCP sessions, uses local IPC, and may run watchers, indexing jobs and an optional HTTP UI; it is separate from the zero-daemon Kedvio core and recommended bundle";

/// Resolves an explicit tool selection or recommended bundle against the catalogue.
///
/// # Errors
/// Rejects absent, conflicting, unknown or client-incompatible selections.
pub fn resolve_tools(
    tools: &[String],
    preset: Option<&str>,
    target_client: Option<&str>,
) -> Result<Vec<String>, KedvioError> {
    if let Some(client) = target_client {
        crate::clients::validate_client_id(client)?;
    }
    if tools.is_empty() && preset.is_none() {
        return Err(KedvioError::Other(
            "Select tools with --tools <id,...> or --preset <recommended|full|focused>".into(),
        ));
    }
    if !tools.is_empty() && preset.is_some() {
        return Err(KedvioError::Other(
            "--tools and --preset are mutually exclusive".into(),
        ));
    }
    if preset.is_some_and(|value| !PRESETS.contains(&value)) {
        return Err(KedvioError::Other("Unknown setup preset".into()));
    }
    let catalog = load_catalog().map_err(|error| KedvioError::Other(error.to_string()))?;
    for id in tools {
        let entry = catalog
            .tools
            .get(id)
            .ok_or_else(|| KedvioError::Other(format!("Unknown tool ID: {id}")))?;
        if !SUPPORTED_TOOLS.contains(&id.as_str()) {
            return Err(KedvioError::Other(format!("Unsupported tool ID: {id}")));
        }
        if let Some(client) = target_client
            && !entry
                .supported_clients
                .iter()
                .any(|supported| crate::clients::matches_client(supported, client))
        {
            return Err(KedvioError::Other(format!(
                "Tool {id} does not support client {client}"
            )));
        }
    }
    Ok(SUPPORTED_TOOLS
        .iter()
        .filter(|id| {
            if preset.is_some() {
                (preset != Some("recommended") || RECOMMENDED_TOOLS.contains(id))
                    && target_client.is_none_or(|client| {
                        catalog.tools.get(**id).is_some_and(|entry| {
                            entry
                                .supported_clients
                                .iter()
                                .any(|supported| crate::clients::matches_client(supported, client))
                        })
                    })
            } else {
                tools.iter().any(|selected| selected == **id)
            }
        })
        .map(|id| (*id).to_string())
        .collect())
}

/// Information about a detected AI coding client in the setup plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanClientInfo {
    /// Client ID.
    pub id: String,
    /// Client display name.
    pub name: String,
    /// Detected version.
    pub version: String,
}

/// A planned action step in the setup orchestrator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    /// Component or tool name.
    pub name: String,
    /// Action verb (e.g. `Download`, `Install`).
    pub action: String,
    /// Brief implementation details (e.g. `venv + pip`, `npm install`).
    pub detail: String,
    /// Estimated download or installation size.
    pub estimated_size: Option<String>,
}

/// Complete setup plan describing detected clients and steps to execute.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupPlan {
    /// Detected clients.
    pub clients: Vec<PlanClientInfo>,
    /// Steps for runtime installation (Python, Node).
    pub runtime_steps: Vec<PlanStep>,
    /// Steps for managed tool installation.
    pub tool_steps: Vec<PlanStep>,
    /// Hooks missing from a client's settings that setup puts back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hook_steps: Vec<PlanStep>,
}

impl SetupPlan {
    /// Returns true if there are no installation steps to perform.
    pub fn is_empty(&self) -> bool {
        self.runtime_steps.is_empty() && self.tool_steps.is_empty()
    }
}

/// Previews the recommended bundle based on existing state and detected clients.
/// This read-only preview does not select tools for a later setup invocation.
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog parsing or receipt loading fails.
pub fn build_plan(
    paths: &KedvioPaths,
    explicit_clients: Option<&[DetectedClient]>,
    target_client: Option<&str>,
) -> Result<SetupPlan, KedvioError> {
    let tools = resolve_tools(&[], Some("recommended"), target_client)?;
    build_plan_for_tools(paths, explicit_clients, target_client, &tools)
}

/// Builds a non-mutating setup preview for explicitly selected catalogue tools.
///
/// # Errors
/// Rejects unknown tools, incompatible clients or unreadable catalogue state.
pub fn build_plan_for_tools(
    paths: &KedvioPaths,
    explicit_clients: Option<&[DetectedClient]>,
    target_client: Option<&str>,
    tools: &[String],
) -> Result<SetupPlan, KedvioError> {
    let tools = resolve_tools(tools, None, target_client)?;
    if let Some(target) = target_client {
        crate::clients::validate_client_id(target)?;
    }

    let all_clients = match explicit_clients {
        Some(c) => c.to_vec(),
        None => unprobed_cli_clients(),
    };

    let client_infos: Vec<PlanClientInfo> = all_clients
        .iter()
        .filter(|c| match target_client {
            Some(target) => crate::clients::matches_client(c.id, target),
            None => true,
        })
        .map(|c| PlanClientInfo {
            id: c.id.to_string(),
            name: c.name.to_string(),
            version: c.version.clone(),
        })
        .collect();

    let mut runtime_steps = Vec::new();
    let mut tool_steps = Vec::new();

    let python_installed = PythonRuntime::new(paths.clone()).is_installed();
    let node_installed = NodeRuntime::new(paths.clone()).is_installed();

    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;

    // Check which tools need installation
    let mut needs_python = false;
    let mut needs_node = false;

    for tool_id in tools.iter().map(String::as_str) {
        if let Some(entry) = catalog.tools.get(tool_id) {
            if let Some(target) = target_client {
                if !entry
                    .supported_clients
                    .iter()
                    .any(|c| crate::clients::matches_client(c, target))
                {
                    continue;
                }
            }

            let is_installed =
                if let Ok(receipt) = Receipt::load(&paths.receipts, tool_id, &entry.version) {
                    if tool_id == "ponytail"
                        && !crate::integrations::ponytail::receipt_source_is_pinned(
                            &receipt,
                            target_client,
                        )
                    {
                        false
                    } else if let Some(target) = target_client {
                        receipt
                            .clients
                            .keys()
                            .any(|c| crate::clients::matches_client(c, target))
                    } else {
                        true
                    }
                } else {
                    false
                };

            if !is_installed
                || crate::commands::rollback::program_missing(paths, tool_id, &entry.version)
            {
                match tool_id {
                    "markitdown" => {
                        needs_python = true;
                        tool_steps.push(PlanStep {
                            name: "MarkItDown".to_string(),
                            action: "Install".to_string(),
                            detail: "venv + pip".to_string(),
                            estimated_size: Some("~15 MB".to_string()),
                        });
                    }
                    "context7" => {
                        needs_node = true;
                        tool_steps.push(PlanStep {
                            name: "Context7".to_string(),
                            action: "Install".to_string(),
                            detail: "npm install".to_string(),
                            estimated_size: Some("~5 MB".to_string()),
                        });
                    }
                    "serena" => {
                        needs_python = true;
                        tool_steps.push(PlanStep {
                            name: "Serena".to_string(),
                            action: "Install".to_string(),
                            detail: "venv + pip".to_string(),
                            estimated_size: Some("~20 MB".to_string()),
                        });
                    }
                    "codebase-memory" => {
                        tool_steps.push(PlanStep {
                            name: "Codebase Memory".to_string(),
                            action: "Download".to_string(),
                            detail: format!("prebuilt binary; {CODEBASE_MEMORY_NOTICE}"),
                            estimated_size: Some("~15 MB".to_string()),
                        });
                    }
                    "ponytail" => {
                        tool_steps.push(PlanStep {
                            name: "Ponytail".to_string(),
                            action: "Install".to_string(),
                            detail: "plugin CLI".to_string(),
                            estimated_size: None,
                        });
                    }
                    "rtk" => {
                        tool_steps.push(PlanStep {
                            name: "RTK".to_string(),
                            action: "Download".to_string(),
                            detail: "prebuilt binary".to_string(),
                            estimated_size: Some("~5 MB".to_string()),
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    if needs_python && !python_installed {
        runtime_steps.push(PlanStep {
            name: "Python runtime".to_string(),
            action: "Download".to_string(),
            detail: "standalone distribution".to_string(),
            estimated_size: Some("~40 MB".to_string()),
        });
    }

    if needs_node && !node_installed {
        runtime_steps.push(PlanStep {
            name: "Node runtime".to_string(),
            action: "Download".to_string(),
            detail: "official release archive".to_string(),
            estimated_size: Some("~30 MB".to_string()),
        });
    }

    Ok(SetupPlan {
        clients: client_infos,
        runtime_steps,
        tool_steps,
        hook_steps: Vec::new(),
    })
}

/// Prints a human-readable representation of the setup plan.
pub fn print_plan(plan: &SetupPlan) {
    println!("Kedvio Setup");
    println!();
    println!("Clients");
    if plan.clients.is_empty() {
        println!("  (no supported clients detected)");
    } else {
        for client in &plan.clients {
            println!(
                "  ✓ {} {}",
                client.name,
                crate::core::version::label(&client.version)
            );
        }
    }
    println!();
    println!("Plan");
    if plan.is_empty() && plan.hook_steps.is_empty() {
        println!("  (everything is already up to date)");
    } else {
        for step in &plan.runtime_steps {
            let size = step
                .estimated_size
                .as_deref()
                .map(|s| format!(" ({s})"))
                .unwrap_or_default();
            println!("  ⬡ {} {}{}", step.action, step.name, size);
        }
        for step in &plan.tool_steps {
            let size = step
                .estimated_size
                .as_deref()
                .map(|s| format!(" ({s})"))
                .unwrap_or_default();
            println!(
                "  ⬡ {} {}{} — {}",
                step.action, step.name, size, step.detail
            );
        }
        for step in &plan.hook_steps {
            println!("  ⬡ {} {} — {}", step.action, step.name, step.detail);
        }
    }
}

/// Executes the `kedvio plan` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if plan construction fails.
pub fn run(paths: &KedvioPaths, client: Option<&str>, json: bool) -> Result<(), KedvioError> {
    run_for_preset(paths, client, "recommended", json)
}

/// Renders a read-only preview for the selected preset.
pub fn run_for_preset(
    paths: &KedvioPaths,
    client: Option<&str>,
    preset: &str,
    json: bool,
) -> Result<(), KedvioError> {
    let tools = resolve_tools(&[], Some(preset), client)?;
    let plan = build_plan_for_tools(paths, None, client, &tools)?;
    describe_preset(Some(preset));

    if json {
        let json_output = serde_json::to_string_pretty(&plan)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize plan: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    print_plan(&plan);
    println!(
        "\nPreview only. Install explicitly with setup --tools <id,...> or --preset <recommended|full|focused>."
    );
    Ok(())
}

/// Catalogue presets that setup and plan accept.
pub(crate) const PRESETS: [&str; 3] = ["recommended", "full", "focused"];

/// Earlier name of the focused preset. The command line still accepts it, with a notice.
pub(crate) const RENAMED_FOCUSED_PRESET: &str = "conservative";

/// Returns the current name for a preset given on the command line.
///
/// The renamed `conservative` preset becomes `focused`, and a notice on stderr says so.
pub(crate) fn current_preset_name(preset: &str) -> &str {
    if preset == RENAMED_FOCUSED_PRESET {
        eprintln!(
            "Note: the conservative preset is now called focused. Use --preset focused; the old name will stop working in a later release."
        );
        "focused"
    } else {
        preset
    }
}

pub(crate) fn describe_preset(preset: Option<&str>) {
    match preset {
        Some("full") => eprintln!(
            "Full: enable all compatible catalogue tools, including Context7 and Serena. {}",
            CODEBASE_MEMORY_NOTICE
        ),
        Some("focused") => eprintln!(
            "Focused: keep only Codebase Memory active among catalogue MCP servers, enable Codex optimizer guidance when targeted, and enable local aggregate metrics. {}",
            CODEBASE_MEMORY_NOTICE
        ),
        _ => {}
    }
}
