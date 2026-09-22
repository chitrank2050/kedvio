//! Status command: checks and reports the status of installed tools and client configurations.

use serde::{Deserialize, Serialize};

use crate::catalog::load_catalog;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::state::receipt::Receipt;

/// Status of an individual managed tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolStatusItem {
    /// Tool ID.
    pub id: String,
    /// Tool display name.
    pub name: String,
    /// Catalog pinned version.
    pub expected_version: String,
    /// Installed version, if receipt exists.
    pub installed_version: Option<String>,
    /// Configured clients.
    pub configured_clients: Vec<String>,
    /// Overall health status string (`ok`, `missing`, `degraded`).
    pub status: String,
}

/// Complete environment status report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusReport {
    /// Managed tools status items.
    pub tools: Vec<ToolStatusItem>,
}

/// Executes the `kedvio status` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog loading fails.
pub fn run(paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;

    let mut tool_items = Vec::new();

    let ordered_ids = [
        "markitdown",
        "context7",
        "serena",
        "codebase-memory",
        "ponytail",
        "rtk",
    ];

    for tool_id in ordered_ids {
        if let Some(entry) = catalog.tools.get(tool_id) {
            let receipt_opt = Receipt::load(&paths.receipts, tool_id, &entry.version).ok();

            let (installed_version, configured_clients, status) = match receipt_opt {
                Some(receipt) => {
                    let clients: Vec<String> = receipt.clients.keys().cloned().collect();
                    (Some(receipt.version), clients, "ok".to_string())
                }
                None => (None, Vec::new(), "missing".to_string()),
            };

            tool_items.push(ToolStatusItem {
                id: tool_id.to_string(),
                name: entry.name.clone(),
                expected_version: entry.version.clone(),
                installed_version,
                configured_clients,
                status,
            });
        }
    }

    let report = StatusReport { tools: tool_items };

    if json {
        let json_output = serde_json::to_string_pretty(&report)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize status: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    println!("Kedvio Status Report");
    println!();
    for tool in &report.tools {
        match tool.status.as_str() {
            "ok" => {
                let clients_str = if tool.configured_clients.is_empty() {
                    "none".to_string()
                } else {
                    tool.configured_clients.join(", ")
                };
                let ver = tool.installed_version.as_deref().unwrap_or("unknown");
                println!(
                    "  ✓ {:<16} v{:<8} (clients: {})",
                    tool.name, ver, clients_str
                );
            }
            _ => {
                println!(
                    "  ✗ {:<16} not installed (expected v{})",
                    tool.name, tool.expected_version
                );
            }
        }
    }

    Ok(())
}
