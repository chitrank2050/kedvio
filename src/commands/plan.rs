//! Plan command: builds and displays planned setup actions without making changes.

use serde::{Deserialize, Serialize};

use crate::catalog::load_catalog;
use crate::clients::DetectedClient;
use crate::clients::detection::detect_all_clients;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::runtime::{NodeRuntime, PythonRuntime};
use crate::state::receipt::Receipt;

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
}

impl SetupPlan {
    /// Returns true if there are no installation steps to perform.
    pub fn is_empty(&self) -> bool {
        self.runtime_steps.is_empty() && self.tool_steps.is_empty()
    }
}

/// Builds the setup plan based on existing disk state and detected clients.
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog parsing or receipt loading fails.
pub fn build_plan(
    paths: &KedvioPaths,
    explicit_clients: Option<&[DetectedClient]>,
    target_client: Option<&str>,
) -> Result<SetupPlan, KedvioError> {
    if let Some(target) = target_client {
        crate::clients::validate_client_id(target)?;
    }

    let all_clients = match explicit_clients {
        Some(c) => c.to_vec(),
        None => detect_all_clients()?,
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

    // Ordered sequence matching standard installation
    let ordered_tool_ids = [
        "markitdown",
        "context7",
        "serena",
        "codebase-memory",
        "ponytail",
        "rtk",
    ];

    for tool_id in ordered_tool_ids {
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
                    if let Some(target) = target_client {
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

            if !is_installed {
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
                            detail: "prebuilt binary".to_string(),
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
            println!("  ✓ {} v{}", client.name, client.version);
        }
    }
    println!();
    println!("Plan");
    if plan.is_empty() {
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
                .unwrap_or_else(|| format!(" ({})", step.detail));
            println!("  ⬡ {} {}{}", step.action, step.name, size);
        }
    }
}

/// Executes the `kedvio plan` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if plan construction fails.
pub fn run(paths: &KedvioPaths, client: Option<&str>, json: bool) -> Result<(), KedvioError> {
    let plan = build_plan(paths, None, client)?;

    if json {
        let json_output = serde_json::to_string_pretty(&plan)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize plan: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    print_plan(&plan);
    Ok(())
}
