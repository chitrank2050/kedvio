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
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::state::receipt::Receipt;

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
    /// Minify and compact registered MCP tool schemas to save context tokens.
    Compact {
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        client: Option<String>,
        /// Aggressive minification (strips tool descriptions as well as parameter descriptions).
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
    pub fn new(paths: &KedvioPaths) -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::with_home(home, paths)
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
    let adapters = McpClientAdapters::new(paths);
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
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    #[cfg(unix)]
    let _scoped_lock = if matches!(
        &action,
        McpAction::Connect { .. } | McpAction::Disconnect { .. }
    ) {
        Some(crate::state::lock::StateLock::acquire(&paths.lock)?)
    } else {
        None
    };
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
            disable_mcp_server(adapters, &catalog, &tool, client.as_deref())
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
            let status = get_tool_status(paths, adapters, client.id, &tool.id, &tool.version)?;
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

    println!("Managed MCP Servers:");
    println!(
        "  {:<14} {:<18} {:<14} Description",
        "Client", "Tool", "Status"
    );
    println!(
        "  {:<14} {:<18} {:<14} -----------",
        "------", "----", "------"
    );

    for item in &items {
        println!(
            "  {:<14} {:<18} {:<14} {}",
            item.client_name, item.tool, item.status, item.tool_name
        );
    }

    Ok(())
}

fn get_tool_status(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    client_id: &str,
    tool_id: &str,
    version: &str,
) -> Result<String, KedvioError> {
    let tool_installed = Receipt::load(&paths.receipts, tool_id, version).is_ok();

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
            } else if tool_installed || adapters.claude.load_receipt(tool_id).is_some() {
                Ok("disabled".to_string())
            } else {
                Ok("not_installed".to_string())
            }
        }
        "codex" => {
            if adapters.codex.read_mcp_entry(tool_id)?.is_some() {
                Ok("active".to_string())
            } else if tool_installed || adapters.codex.load_receipt(tool_id).is_some() {
                Ok("disabled".to_string())
            } else {
                Ok("not_installed".to_string())
            }
        }
        _ => Ok("unknown".to_string()),
    }
}

fn enable_mcp_server(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    catalog: &crate::catalog::Catalog,
    tool_id: &str,
    target_client: Option<&str>,
) -> Result<(), KedvioError> {
    let tool_entry = catalog
        .tools
        .get(tool_id)
        .ok_or_else(|| KedvioError::Other(format!("Unknown tool '{tool_id}' in catalog")))?;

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

    let receipt = Receipt::load(&paths.receipts, tool_id, &tool_entry.version).ok();

    for client_id in &clients_to_update {
        match client_id.as_str() {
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
                    println!("  • {} is already active for Claude Code", tool_entry.name);
                } else if let Some(saved) = adapters.claude.load_receipt(tool_id).or_else(|| {
                    receipt
                        .as_ref()
                        .and_then(|r| r.clients.get("claude"))
                        .and_then(|c| serde_json::from_value(c.entry_content.clone()).ok())
                }) {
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
                    println!("  • {} is already active for Codex CLI", tool_entry.name);
                } else if let Some(saved) = adapters.codex.load_receipt(tool_id).or_else(|| {
                    receipt
                        .as_ref()
                        .and_then(|r| r.clients.get("codex"))
                        .and_then(|c| serde_json::from_value(c.entry_content.clone()).ok())
                }) {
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
    adapters: &McpClientAdapters,
    catalog: &crate::catalog::Catalog,
    tool_id: &str,
    target_client: Option<&str>,
) -> Result<(), KedvioError> {
    let tool_entry = catalog
        .tools
        .get(tool_id)
        .ok_or_else(|| KedvioError::Other(format!("Unknown tool '{tool_id}' in catalog")))?;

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

    for client_id in &clients_to_update {
        match client_id.as_str() {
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
                    adapters.claude.remove_mcp_entry(tool_id)?;
                    println!("  ✓ Disabled {} for Claude Code", tool_entry.name);
                } else {
                    println!("  • {} is not active for Claude Code", tool_entry.name);
                }
            }
            "codex" => {
                if adapters.codex.read_mcp_entry(tool_id)?.is_some() {
                    adapters.codex.remove_mcp_entry(tool_id)?;
                    println!("  ✓ Disabled {} for Codex CLI", tool_entry.name);
                } else {
                    println!("  • {} is not active for Codex CLI", tool_entry.name);
                }
            }
            _ => {}
        }
    }

    Ok(())
}

/// Compacts registered MCP tool schemas across client configurations to save prompt tokens.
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

    let options = if aggressive {
        crate::integrations::schema::SchemaMinifyOptions::aggressive()
    } else {
        crate::integrations::schema::SchemaMinifyOptions::default()
    };

    let mut total_saved_bytes = 0;
    let mut total_saved_tokens = 0;

    for client_id in &clients_to_update {
        let (name, config_path) = match client_id.as_str() {
            "claude" => (
                "Claude Code CLI",
                adapters.claude.managed_files().into_iter().next(),
            ),
            "opencode" => (
                "OpenCode CLI",
                adapters.opencode.managed_files().into_iter().next(),
            ),
            "codex" => (
                "Codex CLI",
                adapters.codex.managed_files().into_iter().next(),
            ),
            _ => continue,
        };

        let Some(path) = config_path else {
            continue;
        };

        if !path.exists() {
            continue;
        }

        let raw = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(_) => continue,
        };

        let backup_path = paths
            .receipts
            .join(format!("{client_id}_compact_backup.bak"));
        if !backup_path.exists() {
            if let Some(parent) = backup_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&backup_path, &raw);
        }

        if client_id == "codex" {
            if let Ok(Some(mut doc)) = crate::config::toml::read_toml(&path) {
                let original_bytes = raw.len();
                crate::config::toml::canonicalize_toml_mcp_servers(&mut doc);
                let toml_str = doc.to_string();
                let minified_bytes = toml_str.len();
                if crate::config::toml::write_toml(&path, &doc, None).is_ok() {
                    println!("  ✓ Compacted and canonicalized {name} configuration");
                    if original_bytes > minified_bytes {
                        let saved = original_bytes - minified_bytes;
                        total_saved_bytes += saved;
                        total_saved_tokens += saved / 4;
                        let stats = crate::integrations::schema::MinificationStats {
                            original_bytes,
                            minified_bytes,
                            bytes_saved: saved,
                            reduction_percentage: ((saved as f64) / (original_bytes as f64) * 100.0)
                                .round() as u32,
                            estimated_tokens_saved: saved / 4,
                        };
                        record_schema_compaction_metric(paths, client_id, &stats);
                    }
                }
            }
        } else {
            match crate::integrations::schema::minify_json_string(&raw, &options) {
                Ok((minified, stats)) => {
                    if crate::config::atomic_write(&path, minified.as_bytes()).is_ok() {
                        total_saved_bytes += stats.bytes_saved;
                        total_saved_tokens += stats.estimated_tokens_saved;
                        println!(
                            "  ✓ Compacted {name}: saved {} bytes (~{} tokens, {}% reduction)",
                            stats.bytes_saved,
                            stats.estimated_tokens_saved,
                            stats.reduction_percentage
                        );
                        if stats.bytes_saved > 0 {
                            record_schema_compaction_metric(paths, client_id, &stats);
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to minify JSON for {name}: {e}");
                }
            }
        }
    }

    if total_saved_bytes > 0 {
        println!(
            "\nSuccessfully compacted schemas! Total savings: {} bytes (~{} base tokens per prompt).",
            total_saved_bytes, total_saved_tokens
        );
        println!("Run 'kedvio mcp uncompact' at any time to restore full schema definitions.");
    } else {
        println!("\nConfigurations aligned; no further schema bytes to compact.");
    }

    Ok(())
}

/// Restores original uncompacted MCP tool schemas from backup.
///
/// # Errors
///
/// Returns [`KedvioError`] if client identification or file access fails.
pub fn uncompact_mcp_servers(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    target_client: Option<&str>,
) -> Result<(), KedvioError> {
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

    let mut restored_count = 0;

    for client_id in &clients_to_update {
        let (name, config_path) = match client_id.as_str() {
            "claude" => (
                "Claude Code CLI",
                adapters.claude.managed_files().into_iter().next(),
            ),
            "opencode" => (
                "OpenCode CLI",
                adapters.opencode.managed_files().into_iter().next(),
            ),
            "codex" => (
                "Codex CLI",
                adapters.codex.managed_files().into_iter().next(),
            ),
            _ => continue,
        };

        let Some(path) = config_path else {
            continue;
        };

        let backup_path = paths
            .receipts
            .join(format!("{client_id}_compact_backup.bak"));
        if backup_path.exists() {
            if let Ok(raw) = std::fs::read_to_string(&backup_path) {
                if crate::config::atomic_write(&path, raw.as_bytes()).is_ok() {
                    let _ = std::fs::remove_file(&backup_path);
                    restored_count += 1;
                    println!("  ✓ Restored full uncompacted configuration for {name}");
                }
            }
        } else {
            println!("  • No compacted backup found for {name} (already uncompacted)");
        }
    }

    if restored_count > 0 {
        println!("\nRestored {restored_count} client configuration(s) from backup.");
    }

    Ok(())
}

fn record_schema_compaction_metric(
    paths: &KedvioPaths,
    client: &str,
    stats: &crate::integrations::schema::MinificationStats,
) {
    if let Ok(timestamp) =
        time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339)
    {
        let _ = crate::metrics::MetricsLedger::record_if_enabled(
            &paths.metrics,
            &paths.metrics_lock,
            crate::metrics::MetricEvent {
                timestamp,
                client: client.to_string(),
                source: "schema_compact".to_string(),
                tool: Some("mcp".to_string()),
                command_category: Some("schema".to_string()),
                input_bytes: stats.original_bytes as u64,
                output_bytes: stats.minified_bytes as u64,
                measured_input_tokens: None,
                measured_output_tokens: None,
                failed_open: false,
            },
        );
    }
}
