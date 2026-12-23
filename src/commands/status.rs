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

    print!("{}", render(report));
    Ok(())
}

fn render(report: &StatusReport) -> String {
    use crate::clients::display_names;

    // "RTK (Rust Token Killer)" is just RTK here.
    let short = |name: &str| name.split(" (").next().unwrap_or(name).to_string();
    let width = report
        .tools
        .iter()
        .map(|tool| short(&tool.name).len())
        .max()
        .unwrap_or(0);
    let mut text = String::from("Kedvio status\n\n");
    let mut attention = false;
    for tool in &report.tools {
        let parts: Vec<_> = [
            ("on in", &tool.configured_clients),
            ("off in", &tool.disabled_clients),
            ("missing from", &tool.unregistered_clients),
            ("settings unreadable for", &tool.unreadable_clients),
        ]
        .into_iter()
        .filter(|(_, clients)| !clients.is_empty())
        .map(|(state, clients)| format!("{state} {}", display_names(clients)))
        .collect();
        let detail = if parts.is_empty() {
            "not used by any agent".to_string()
        } else {
            parts.join("; ")
        };
        let marker = match tool.status.as_str() {
            "ok" => "✓",
            "disabled" => "○",
            "degraded" => "!",
            _ => "✗",
        };
        attention |= marker == "!";
        let name = short(&tool.name);
        if marker == "✗" {
            text.push_str(&format!("  ✗ {name:<width$}  not installed\n"));
        } else {
            let version = tool.installed_version.as_deref().unwrap_or("unknown");
            text.push_str(&format!(
                "  {marker} {name:<width$}  {version:<8} {detail}\n"
            ));
        }
    }
    if attention {
        text.push_str("\nRun `kedvio doctor` to see what's wrong and how to fix it.\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str, status: &str, on: &[&str], missing: &[&str]) -> ToolStatusItem {
        let owned = |ids: &[&str]| ids.iter().map(ToString::to_string).collect();
        ToolStatusItem {
            id: name.to_lowercase(),
            name: name.into(),
            expected_version: "1.0.0".into(),
            installed_version: Some("1.0.0".into()),
            configured_clients: owned(on),
            disabled_clients: Vec::new(),
            unregistered_clients: owned(missing),
            unreadable_clients: Vec::new(),
            status: status.into(),
        }
    }

    #[test]
    fn text_uses_plain_names_and_points_at_doctor_only_when_needed() {
        let healthy = tool("RTK (Rust Token Killer)", "ok", &["claude", "codex"], &[]);
        let broken = tool("Ponytail", "degraded", &["claude"], &["codex"]);
        let absent = tool("Serena", "missing", &[], &[]);

        let text = render(&StatusReport {
            tools: vec![healthy.clone(), absent],
        });
        assert!(
            text.contains("✓ RTK     1.0.0    on in Claude Code, Codex\n"),
            "{text}"
        );
        assert!(text.contains("✗ Serena  not installed\n"), "{text}");
        assert!(!text.contains("doctor`"), "{text}");

        let text = render(&StatusReport {
            tools: vec![healthy, broken],
        });
        assert!(
            text.contains("on in Claude Code; missing from Codex\n"),
            "{text}"
        );
        assert!(text.contains("doctor`"), "{text}");
    }
}
