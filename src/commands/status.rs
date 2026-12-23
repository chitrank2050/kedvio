//! Status command: checks and reports the status of installed tools and client configurations.

use serde::{Deserialize, Serialize};

use crate::catalog::load_catalog;
use crate::clients::{ClientAdapter, PluginState, matches_client};
use crate::commands::mcp::{McpClientAdapters, mcp_state};
use crate::commands::rollback::{current_version, installed_receipt, update_unfinished};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

#[derive(Default)]
struct ClientBuckets {
    configured: Vec<String>,
    disabled: Vec<String>,
    unregistered: Vec<String>,
    unreadable: Vec<String>,
}

impl ClientBuckets {
    fn status(&self) -> String {
        if !self.unregistered.is_empty() || !self.unreadable.is_empty() {
            "degraded"
        } else if self.configured.is_empty() && !self.disabled.is_empty() {
            "disabled"
        } else {
            "ok"
        }
        .to_string()
    }
}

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
    /// Clients where the tool is configured and, for MCP servers, registered.
    pub configured_clients: Vec<String>,
    /// Clients whose MCP registration the user explicitly disabled.
    #[serde(default)]
    pub disabled_clients: Vec<String>,
    /// Clients whose MCP registration is absent without a recorded disablement.
    #[serde(default)]
    pub unregistered_clients: Vec<String>,
    /// Clients whose configuration or disablement record could not be read.
    #[serde(default)]
    pub unreadable_clients: Vec<String>,
    /// Overall status: `ok`, `disabled` (every client disabled), `degraded` or `missing`.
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
    run_with_adapters(paths, json, &McpClientAdapters::new(paths))
}

/// Executes `kedvio status` against the given client adapters.
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog loading or a client configuration read fails.
pub fn run_with_adapters(
    paths: &KedvioPaths,
    json: bool,
    adapters: &McpClientAdapters,
) -> Result<(), KedvioError> {
    let report = report(paths, adapters)?;
    print_report(&report, json)
}

/// Builds the status report, classifying each client's MCP registration.
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog loading or a client configuration read fails.
pub fn report(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
) -> Result<StatusReport, KedvioError> {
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
            let receipt_opt = installed_receipt(paths, tool_id, &entry.version);

            let (installed_version, configured_clients, status) = match receipt_opt {
                Some(receipt) => {
                    let mut buckets = ClientBuckets::default();
                    for (client_id, change) in &receipt.clients {
                        let state = if change.entry_type == "mcp" {
                            // A broken client config must not hide the rest of the report.
                            mcp_state(paths, adapters, client_id, tool_id, &entry.version)
                                .unwrap_or_else(|_| "unreadable".to_string())
                        } else if change.entry_type == "plugin" {
                            plugin_state(adapters, client_id).to_string()
                        } else {
                            "active".to_string()
                        };
                        match state.as_str() {
                            "disabled" => buckets.disabled.push(client_id.clone()),
                            "missing" => buckets.unregistered.push(client_id.clone()),
                            "unreadable" => buckets.unreadable.push(client_id.clone()),
                            _ => buckets.configured.push(client_id.clone()),
                        }
                    }
                    let status = if update_unfinished(paths, tool_id, &entry.version) {
                        "degraded".to_string()
                    } else {
                        buckets.status()
                    };
                    let active = current_version(paths, tool_id).ok().flatten();
                    (Some(active.unwrap_or(receipt.version)), buckets, status)
                }
                None => (None, ClientBuckets::default(), "missing".to_string()),
            };

            tool_items.push(ToolStatusItem {
                id: tool_id.to_string(),
                name: entry.name.clone(),
                expected_version: entry.version.clone(),
                installed_version,
                configured_clients: configured_clients.configured,
                disabled_clients: configured_clients.disabled,
                unregistered_clients: configured_clients.unregistered,
                unreadable_clients: configured_clients.unreadable,
                status,
            });
        }
    }

    Ok(StatusReport { tools: tool_items })
}

/// Names a plugin's state in a client the way [`mcp_state`] names a server's.
fn plugin_state(adapters: &McpClientAdapters, client_id: &str) -> &'static str {
    let clients: [&dyn ClientAdapter; 2] = [&adapters.claude, &adapters.codex];
    let state = clients
        .iter()
        .find(|adapter| matches_client(adapter.id(), client_id))
        .map(|adapter| adapter.plugin_state(crate::integrations::ponytail::DEFAULT_PLUGIN_REF));
    match state {
        Some(Ok(PluginState::Active)) => "active",
        Some(Ok(PluginState::Disabled)) => "disabled",
        Some(Err(_)) => "unreadable",
        Some(Ok(PluginState::Missing)) | None => "missing",
    }
}

fn print_report(report: &StatusReport, json: bool) -> Result<(), KedvioError> {
    if json {
        let json_output = serde_json::to_string_pretty(report)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize status: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    println!("Kedvio Status Report");
    println!();
    for tool in &report.tools {
        let ver = tool.installed_version.as_deref().unwrap_or("unknown");
        let mut parts = Vec::new();
        if !tool.configured_clients.is_empty() {
            parts.push(format!("clients: {}", tool.configured_clients.join(", ")));
        }
        if !tool.disabled_clients.is_empty() {
            parts.push(format!("disabled: {}", tool.disabled_clients.join(", ")));
        }
        if !tool.unregistered_clients.is_empty() {
            parts.push(format!(
                "registration missing: {}",
                tool.unregistered_clients.join(", ")
            ));
        }
        if !tool.unreadable_clients.is_empty() {
            parts.push(format!(
                "config unreadable: {}",
                tool.unreadable_clients.join(", ")
            ));
        }
        if parts.is_empty() {
            parts.push("clients: none".to_string());
        }
        let detail = parts.join("; ");
        match tool.status.as_str() {
            "ok" => println!("  ✓ {:<16} v{:<8} ({detail})", tool.name, ver),
            "disabled" => println!("  ○ {:<16} v{:<8} ({detail})", tool.name, ver),
            "degraded" => println!("  ! {:<16} v{:<8} ({detail})", tool.name, ver),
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
