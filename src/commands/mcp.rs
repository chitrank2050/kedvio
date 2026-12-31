//! MCP command: inspect, enable, and disable MCP servers across AI coding clients.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

mod context7;
#[cfg(unix)]
pub(crate) mod scoped;

use crate::catalog::load_catalog;
use crate::clients::{
    ClientAdapter, claude_code::ClaudeCodeAdapter, codex::CodexAdapter, detect_all_clients,
    normalize_client_id, opencode::OpenCodeAdapter, validate_client_id,
};
use crate::commands::rollback::installed_receipt;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// MCP subcommand actions.
#[derive(Debug, Clone)]
pub enum McpAction {
    /// Connect the local scoped Kedvio server to one explicitly selected client.
    #[cfg(unix)]
    Connect {
        /// Target client identifier.
        client: String,
        /// Explicit workspace grants in index order.
        roots: Vec<PathBuf>,
    },
    /// Remove an unchanged managed Kedvio server entry.
    #[cfg(unix)]
    Disconnect {
        /// Target client identifier.
        client: String,
    },
    /// Verify installed Context7 and configured MCP connectivity.
    Check {
        /// Tool identifier.
        tool: String,
        /// Configured client.
        client: String,
        /// Whether to make an online documentation request.
        online: bool,
    },
    /// Configure private authentication for managed Context7.
    Auth {
        /// Tool identifier.
        tool: String,
        /// Configured client.
        client: String,
        /// Whether to read bounded stdin rather than prompt.
        api_key_stdin: bool,
    },

    /// List configured MCP servers and their active status across clients.
    List {
        /// Emit machine-readable JSON.
        json: bool,
    },
    /// Enable an installed MCP server for one or all clients.
    Enable {
        /// Tool or MCP identifier (e.g. `serena`, `context7`, `codebase-memory`).
        tool: String,
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        client: Option<String>,
    },
    /// Disable an installed MCP server for one or all clients to conserve context tokens.
    Disable {
        /// Tool or MCP identifier (e.g. `serena`, `context7`, `codebase-memory`).
        tool: String,
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        client: Option<String>,
    },
    /// Compact tool metadata embedded directly in JSON or JSONC configuration.
    Compact {
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        client: Option<String>,
        /// Also remove embedded tool descriptions, in addition to parameter descriptions.
        aggressive: bool,
    },
    /// Restore original uncompacted MCP tool schemas from backup.
    Uncompact {
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        client: Option<String>,
    },
}

/// Status of an MCP server for a specific client.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpStatusItem {
    /// Client ID (e.g. `opencode`, `claude`, `codex`).
    pub client: String,
    /// Client display name.
    pub client_name: String,
    /// Tool/server ID (e.g. `serena`).
    pub tool: String,
    /// Tool display name.
    pub tool_name: String,
    /// Catalog status, or scoped `configured`, `external_or_customized`, `invalid_config`.
    pub status: String,
}

/// Helper struct holding client adapters.
pub struct McpClientAdapters {
    /// Claude Desktop scoped MCP adapter.
    pub desktop: crate::clients::editors::EditorAdapter,
    /// Strict scoped Claude Code adapter (ordinary catalog behavior is unchanged).
    pub scoped_claude: crate::clients::editors::EditorAdapter,
    /// Strict scoped Codex adapter.
    pub scoped_codex: crate::clients::editors::EditorAdapter,
    /// Strict scoped OpenCode adapter.
    pub scoped_opencode: crate::clients::editors::EditorAdapter,
    /// Cursor scoped MCP adapter.
    pub cursor: crate::clients::editors::EditorAdapter,
    /// Legacy Windsurf Cascade scoped MCP adapter.
    pub windsurf: crate::clients::editors::EditorAdapter,
    /// Current Devin Local scoped MCP adapter.
    pub devin: crate::clients::editors::EditorAdapter,
    /// Antigravity IDE global scoped MCP adapter.
    pub antigravity: crate::clients::editors::EditorAdapter,
    /// VS Code default user-profile scoped MCP adapter.
    pub vscode: crate::clients::editors::EditorAdapter,
    /// Claude Code adapter.
    pub claude: ClaudeCodeAdapter,
    /// Codex adapter.
    pub codex: CodexAdapter,
    /// OpenCode adapter.
    pub opencode: OpenCodeAdapter,
}

impl McpClientAdapters {
    /// Creates adapters from the default user home directory.
    ///
    /// # Errors
    ///
    /// Fails when the home directory is unknown.
    pub fn new(paths: &KedvioPaths) -> Result<Self, KedvioError> {
        Ok(Self::with_home(crate::core::paths::home()?, paths))
    }

    /// Creates adapters with an explicit home directory.
    pub fn with_home(home: PathBuf, paths: &KedvioPaths) -> Self {
        use crate::clients::editors::{EditorAdapter, EditorKind};
        Self {
            desktop: EditorAdapter::new(
                home.clone(),
                paths.receipts.clone(),
                EditorKind::ClaudeDesktop,
            ),
            scoped_claude: EditorAdapter::new(
                home.clone(),
                paths.receipts.clone(),
                EditorKind::ClaudeCode,
            ),
            scoped_codex: EditorAdapter::new(
                home.clone(),
                paths.receipts.clone(),
                EditorKind::Codex,
            ),
            scoped_opencode: EditorAdapter::new(
                home.clone(),
                paths.receipts.clone(),
                EditorKind::OpenCode,
            ),
            cursor: EditorAdapter::new(home.clone(), paths.receipts.clone(), EditorKind::Cursor),
            windsurf: EditorAdapter::new(
                home.clone(),
                paths.receipts.clone(),
                EditorKind::Windsurf,
            ),
            devin: EditorAdapter::new(home.clone(), paths.receipts.clone(), EditorKind::Devin),
            antigravity: EditorAdapter::new(
                home.clone(),
                paths.receipts.clone(),
                EditorKind::Antigravity,
            ),
            vscode: EditorAdapter::new(home.clone(), paths.receipts.clone(), EditorKind::VsCode),
            claude: ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone()),
            codex: CodexAdapter::new(home.clone(), paths.receipts.clone()),
            opencode: OpenCodeAdapter::new(home, paths.receipts.clone()),
        }
    }
}

/// Executes an MCP subcommand action.
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog loading or client configuration modifications fail.
pub fn run(paths: &KedvioPaths, action: McpAction) -> Result<(), KedvioError> {
    let adapters = McpClientAdapters::new(paths)?;
    run_with_adapters(paths, action, &adapters)
}

/// Executes an MCP subcommand action with explicit adapters (useful for testing).
///
/// # Errors
///
/// Returns [`KedvioError`] if catalog loading or client configuration modifications fail.
pub fn run_with_adapters(
    paths: &KedvioPaths,
    action: McpAction,
    adapters: &McpClientAdapters,
) -> Result<(), KedvioError> {
    let mut mutates = matches!(
        &action,
        McpAction::Enable { .. } | McpAction::Disable { .. }
    );
    #[cfg(unix)]
    {
        mutates |= matches!(
            &action,
            McpAction::Connect { .. } | McpAction::Disconnect { .. }
        );
    }
    let _lock = if mutates {
        Some(crate::state::lock::StateLock::acquire(&paths.lock)?)
    } else {
        None
    };
    run_with_adapters_locked(paths, action, adapters)
}

fn run_with_adapters_locked(
    paths: &KedvioPaths,
    action: McpAction,
    adapters: &McpClientAdapters,
) -> Result<(), KedvioError> {
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    match action {
        #[cfg(unix)]
        McpAction::Connect { client, roots } => scoped::connect(paths, adapters, &client, &roots),
        #[cfg(unix)]
        McpAction::Disconnect { client } => scoped::disconnect(adapters, &client),
        #[cfg(unix)]
        McpAction::Check {
            tool,
            client,
            online,
        } if tool == "kedvio" => {
            if online {
                return Err(KedvioError::Other(
                    "Kedvio checks are local; --online is unsupported".into(),
                ));
            }
            scoped::check(adapters, &client)
        }
        McpAction::Check {
            tool,
            client,
            online,
        } => context7::check(paths, adapters, &tool, &client, online),
        McpAction::Auth {
            tool,
            client,
            api_key_stdin,
        } => context7::auth(paths, adapters, &tool, &client, api_key_stdin),
        McpAction::List { json } => list_mcp_servers(paths, adapters, &catalog, json),
        McpAction::Enable { tool, client } => {
            enable_mcp_server(paths, adapters, &catalog, &tool, client.as_deref())
        }
        McpAction::Disable { tool, client } => {
            disable_mcp_server(paths, adapters, &catalog, &tool, client.as_deref())
        }
        McpAction::Compact { client, aggressive } => {
            compact_mcp_servers(paths, adapters, client.as_deref(), aggressive)
        }
        McpAction::Uncompact { client } => {
            uncompact_mcp_servers(paths, adapters, client.as_deref())
        }
    }
}

fn list_mcp_servers(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    catalog: &crate::catalog::Catalog,
    json: bool,
) -> Result<(), KedvioError> {
    let detected = detect_all_clients()?;
    let mcp_tools: Vec<_> = catalog
        .tools
        .values()
        .filter(|t| t.integration == "mcp")
        .collect();

    let mut items = Vec::new();

    for client in &detected {
        for tool in &mcp_tools {
            let status = mcp_state(paths, adapters, client.id, &tool.id, &tool.version)?;
            items.push(McpStatusItem {
                client: client.id.to_string(),
                client_name: client.name.to_string(),
                tool: tool.id.clone(),
                tool_name: tool.name.clone(),
                status,
            });
        }
    }

    #[cfg(unix)]
    items.extend(scoped::status(adapters));

    if json {
        let output = serde_json::to_string_pretty(&items)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize MCP list: {e}")))?;
        println!("{output}");
        return Ok(());
    }

    print!("{}", render(&items));
    Ok(())
}

fn render(items: &[McpStatusItem]) -> String {
    let rows: Vec<_> = items
        .iter()
        .map(|item| {
            let client = match item.client.as_str() {
                id @ ("claude" | "claude_code" | "codex" | "opencode") => {
                    crate::clients::display_names(&[id.to_string()])
                }
                _ => item.client_name.clone(),
            };
            let (marker, state) = match item.status.as_str() {
                "active" | "configured" => ("✓", "on".to_string()),
                "disabled" => ("○", "off".to_string()),
                "not_installed" => ("•", "not installed".to_string()),
                other => ("!", other.replace('_', " ")),
            };
            let tool = crate::clients::short_name(&item.tool_name);
            (marker, client, tool, state)
        })
        .collect();
    let clients = rows.iter().map(|row| row.1.len()).max().unwrap_or(0);
    let tools = rows.iter().map(|row| row.2.len()).max().unwrap_or(0);
    let mut text = String::from("MCP servers Kedvio manages\n\n");
    for (marker, client, tool, state) in &rows {
        text.push_str(&format!(
            "  {marker} {client:<clients$}  {tool:<tools$}  {state}\n"
        ));
    }
    text
}

/// Returns a catalogue MCP server's state for one client: `active`, `disabled`,
/// `missing` (installed but unregistered without a recorded disablement) or `not_installed`.
///
/// # Errors
///
/// Returns [`KedvioError`] if the client configuration or disablement record cannot be read.
pub fn mcp_state(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    client_id: &str,
    tool_id: &str,
    version: &str,
) -> Result<String, KedvioError> {
    let tool_installed = installed_receipt(paths, tool_id, version).is_some();

    match client_id {
        "opencode" => {
            if let Some(enabled) = adapters.opencode.is_mcp_enabled(tool_id)? {
                if enabled {
                    Ok("active".to_string())
                } else {
                    Ok("disabled".to_string())
                }
            } else if tool_installed || adapters.opencode.load_receipt(tool_id).is_some() {
                Ok("disabled".to_string())
            } else {
                Ok("not_installed".to_string())
            }
        }
        "claude" => {
            if adapters.claude.read_mcp_entry(tool_id)?.is_some() {
                Ok("active".to_string())
            } else if adapters.claude.is_mcp_disabled(tool_id)? {
                Ok("disabled".to_string())
            } else if tool_installed || adapters.claude.load_receipt(tool_id).is_some() {
                Ok("missing".to_string())
            } else {
                Ok("not_installed".to_string())
            }
        }
        "codex" => {
            if adapters.codex.read_mcp_entry(tool_id)?.is_some() {
                Ok("active".to_string())
            } else if adapters.codex.is_mcp_disabled(tool_id)? {
                Ok("disabled".to_string())
            } else if tool_installed || adapters.codex.load_receipt(tool_id).is_some() {
                Ok("missing".to_string())
            } else {
                Ok("not_installed".to_string())
            }
        }
        _ => Ok("unknown".to_string()),
    }
}

/// Whether OpenCode has a server under this name that Kedvio didn't add, which only the user
/// switches. Says so.
fn left_to_user(
    adapters: &McpClientAdapters,
    tool_id: &str,
    name: &str,
) -> Result<bool, KedvioError> {
    let theirs = adapters.opencode.load_receipt(tool_id).is_none()
        && adapters.opencode.is_mcp_enabled(tool_id)?.is_some();
    if theirs {
        println!("  • Kedvio didn't add {name} to OpenCode, so it was left as it is");
    }
    Ok(theirs)
}

fn enable_mcp_server(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    catalog: &crate::catalog::Catalog,
    tool_id: &str,
    target_client: Option<&str>,
) -> Result<(), KedvioError> {
    let tool_entry = catalog.tools.get(tool_id).ok_or_else(|| {
        KedvioError::Other(format!(
            "Tool '{tool_id}' is not in the catalogue. Run `kedvio tools` to see available tools."
        ))
    })?;

    if tool_entry.integration != "mcp" {
        return Err(KedvioError::Other(format!(
            "Tool '{tool_id}' is not an MCP server (integration: {})",
            tool_entry.integration
        )));
    }

    if let Some(client) = target_client {
        validate_client_id(client)?;
    }

    let clients_to_update = match target_client {
        Some(c) => vec![normalize_client_id(c)],
        None => vec![
            "opencode".to_string(),
            "claude".to_string(),
            "codex".to_string(),
        ],
    };

    // A tool can be updated while it is off, so the installed version's entry comes before one
    // recorded when the client was last registered.
    let receipt = installed_receipt(paths, tool_id, &tool_entry.version);

    for client_id in &clients_to_update {
        match client_id.as_str() {
            "opencode" if left_to_user(adapters, tool_id, &tool_entry.name)? => {}
            "opencode" => {
                if let Some(false) = adapters.opencode.is_mcp_enabled(tool_id)? {
                    adapters.opencode.sync_mcp_guidance(tool_id)?;
                    adapters.opencode.set_mcp_enabled(tool_id, true)?;
                    println!("  ✓ Enabled {} for OpenCode CLI", tool_entry.name);
                } else if let Some(true) = adapters.opencode.is_mcp_enabled(tool_id)? {
                    adapters.opencode.sync_mcp_guidance(tool_id)?;
                    println!("  • {} is already active for OpenCode CLI", tool_entry.name);
                } else if let Some(saved) = adapters.opencode.load_receipt(tool_id).or_else(|| {
                    receipt
                        .as_ref()
                        .and_then(|r| r.clients.get("opencode"))
                        .and_then(|c| serde_json::from_value(c.entry_content.clone()).ok())
                }) {
                    adapters.opencode.write_mcp_entry(tool_id, &saved)?;
                    println!("  ✓ Enabled {} for OpenCode CLI", tool_entry.name);
                } else {
                    println!(
                        "  ⚠ {} is not installed for OpenCode CLI (run 'kedvio setup')",
                        tool_entry.name
                    );
                }
            }
            "claude" => {
                if adapters.claude.read_mcp_entry(tool_id)?.is_some() {
                    adapters.claude.sync_mcp_guidance(tool_id)?;
                    adapters.claude.clear_mcp_disablement(tool_id)?;
                    println!("  • {} is already active for Claude Code", tool_entry.name);
                } else if let Some(saved) = receipt
                    .as_ref()
                    .and_then(|r| r.clients.get("claude"))
                    .and_then(|c| serde_json::from_value(c.entry_content.clone()).ok())
                    .or_else(|| adapters.claude.load_receipt(tool_id))
                {
                    adapters.claude.write_mcp_entry(tool_id, &saved)?;
                    println!("  ✓ Enabled {} for Claude Code", tool_entry.name);
                } else {
                    println!(
                        "  ⚠ {} is not installed for Claude Code (run 'kedvio setup')",
                        tool_entry.name
                    );
                }
            }
            "codex" => {
                if adapters.codex.read_mcp_entry(tool_id)?.is_some() {
                    adapters.codex.sync_mcp_guidance(tool_id)?;
                    adapters.codex.clear_mcp_disablement(tool_id)?;
                    println!("  • {} is already active for Codex CLI", tool_entry.name);
                } else if let Some(saved) = receipt
                    .as_ref()
                    .and_then(|r| r.clients.get("codex"))
                    .and_then(|c| serde_json::from_value(c.entry_content.clone()).ok())
                    .or_else(|| adapters.codex.load_receipt(tool_id))
                {
                    adapters.codex.write_mcp_entry(tool_id, &saved)?;
                    println!("  ✓ Enabled {} for Codex CLI", tool_entry.name);
                } else {
                    println!(
                        "  ⚠ {} is not installed for Codex CLI (run 'kedvio setup')",
                        tool_entry.name
                    );
                }
            }
            _ => {}
        }
    }

    Ok(())
}

fn disable_mcp_server(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    catalog: &crate::catalog::Catalog,
    tool_id: &str,
    target_client: Option<&str>,
) -> Result<(), KedvioError> {
    let tool_entry = catalog.tools.get(tool_id).ok_or_else(|| {
        KedvioError::Other(format!(
            "Tool '{tool_id}' is not in the catalogue. Run `kedvio tools` to see available tools."
        ))
    })?;

    if tool_entry.integration != "mcp" {
        return Err(KedvioError::Other(format!(
            "Tool '{tool_id}' is not an MCP server (integration: {})",
            tool_entry.integration
        )));
    }

    if let Some(client) = target_client {
        validate_client_id(client)?;
    }

    let clients_to_update = match target_client {
        Some(c) => vec![normalize_client_id(c)],
        None => vec![
            "opencode".to_string(),
            "claude".to_string(),
            "codex".to_string(),
        ],
    };

    // Only an installed server can be disabled; anything else would mark absence as a choice.
    let installed = installed_receipt(paths, tool_id, &tool_entry.version).is_some();
    let mut retained = Vec::new();
    for client_id in &clients_to_update {
        match client_id.as_str() {
            "opencode" if left_to_user(adapters, tool_id, &tool_entry.name)? => {}
            "opencode" => {
                if let Some(true) = adapters.opencode.is_mcp_enabled(tool_id)? {
                    adapters.opencode.set_mcp_enabled(tool_id, false)?;
                    println!(
                        "  ✓ Disabled {} for OpenCode CLI (context preserved)",
                        tool_entry.name
                    );
                } else if let Some(false) = adapters.opencode.is_mcp_enabled(tool_id)? {
                    println!(
                        "  • {} is already disabled for OpenCode CLI",
                        tool_entry.name
                    );
                } else {
                    println!("  • {} is not configured for OpenCode CLI", tool_entry.name);
                }
            }
            "claude" => {
                if adapters.claude.read_mcp_entry(tool_id)?.is_some() {
                    adapters.claude.disable_mcp_entry(tool_id)?;
                    if adapters.claude.read_mcp_entry(tool_id)?.is_none() {
                        println!("  ✓ Disabled {} for Claude Code", tool_entry.name);
                    } else {
                        retained.push("Claude Code");
                    }
                } else if installed || adapters.claude.load_receipt(tool_id).is_some() {
                    adapters.claude.disable_mcp_entry(tool_id)?;
                    println!("  • {} is disabled for Claude Code", tool_entry.name);
                } else {
                    println!("  • {} is not configured for Claude Code", tool_entry.name);
                }
            }
            "codex" => {
                if adapters.codex.read_mcp_entry(tool_id)?.is_some() {
                    adapters.codex.disable_mcp_entry(tool_id)?;
                    if adapters.codex.read_mcp_entry(tool_id)?.is_none() {
                        println!("  ✓ Disabled {} for Codex CLI", tool_entry.name);
                    } else {
                        retained.push("Codex CLI");
                    }
                } else if installed || adapters.codex.load_receipt(tool_id).is_some() {
                    adapters.codex.disable_mcp_entry(tool_id)?;
                    println!("  • {} is disabled for Codex CLI", tool_entry.name);
                } else {
                    println!("  • {} is not configured for Codex CLI", tool_entry.name);
                }
            }
            _ => {}
        }
    }

    if retained.is_empty() {
        Ok(())
    } else {
        Err(KedvioError::Other(format!(
            "{} is still configured for {}; Kedvio preserved entries it could not verify as managed",
            tool_entry.name,
            retained.join(", ")
        )))
    }
}

/// Compacts explicitly embedded tool metadata without claiming model-context savings.
///
/// # Errors
///
/// Returns [`KedvioError`] if client identification or file access fails.
pub fn compact_mcp_servers(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    target_client: Option<&str>,
    aggressive: bool,
) -> Result<(), KedvioError> {
    configuration_compaction(paths, adapters, target_client, Some(aggressive))
}

/// Restores unchanged compacted configuration from a verified backup.
///
/// # Errors
///
/// Returns [`KedvioError`] if client identification or file access fails.
pub fn uncompact_mcp_servers(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    target_client: Option<&str>,
) -> Result<(), KedvioError> {
    configuration_compaction(paths, adapters, target_client, None)
}

fn configuration_compaction(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    target: Option<&str>,
    compact: Option<bool>,
) -> Result<(), KedvioError> {
    if let Some(client) = target {
        validate_client_id(client)?;
    }
    let clients = target
        .map(|c| vec![normalize_client_id(c)])
        .unwrap_or_else(|| vec!["claude".into(), "codex".into(), "opencode".into()]);
    let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;
    for client in clients {
        let adapter: &dyn ClientAdapter = match client.as_str() {
            "claude" => &adapters.claude,
            "codex" => &adapters.codex,
            "opencode" => &adapters.opencode,
            _ => {
                return Err(KedvioError::UnsupportedOperation {
                    client,
                    operation: "embedded configuration compaction".into(),
                });
            }
        };
        if compact.is_some() && client == "codex" {
            println!(
                "  {}: skipped; TOML configuration is not supported",
                adapter.name()
            );
            continue;
        }
        let saved = adapter.compact_configuration(&paths.receipts, compact)?;
        if compact.is_none() {
            println!("  {}: restore check complete", adapter.name());
        } else if saved == 0 {
            println!(
                "  {}: config unchanged; no embedded tool metadata could be reduced",
                adapter.name()
            );
        } else {
            println!(
                "  {}: {saved} configuration bytes removed; model-context savings unverified",
                adapter.name()
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod list_tests {
    use super::{McpStatusItem, render};

    #[test]
    fn only_real_problems_are_marked_as_problems() {
        let item = |client: &str, name: &str, tool: &str, status: &str| McpStatusItem {
            client: client.into(),
            client_name: name.into(),
            tool: tool.to_lowercase(),
            tool_name: tool.into(),
            status: status.into(),
        };
        let text = render(&[
            item("claude_code", "Claude Code CLI", "Serena", "active"),
            item("codex", "Codex CLI", "Serena", "not_installed"),
            item("codex", "Codex CLI", "Scoped Kedvio (x)", "configured"),
            item("claude_desktop", "Claude Desktop", "Serena", "missing"),
        ]);
        let rows: Vec<_> = text.lines().skip(2).collect();
        assert_eq!(
            rows,
            [
                "  ✓ Claude Code     Serena         on",
                "  • Codex           Serena         not installed",
                "  ✓ Codex           Scoped Kedvio  on",
                "  ! Claude Desktop  Serena         missing",
            ]
        );
    }
}
