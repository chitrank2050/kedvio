//! Client detection and adapters.

pub mod claude_code;
pub mod codex;
pub(crate) mod context7_guidance;
pub mod detection;
/// Scoped JSON editor MCP adapters.
pub mod editors;
pub mod instructions;
mod mcp_disabled;
mod native_plugin;
pub mod opencode;
pub mod shell;

pub use claude_code::ClaudeCodeAdapter;
pub use codex::CodexAdapter;
pub use detection::detect_all_clients;
pub use opencode::OpenCodeAdapter;
pub use shell::ShellManager;

pub use crate::config::hooks::HookState;
use crate::core::error::KedvioError;

/// Normalizes a client identifier string for consistent comparison.
pub fn normalize_client_id(id: &str) -> String {
    let lower = id.to_lowercase().replace('-', "_");
    match lower.as_str() {
        "claude_code" | "claudecode" => "claude".to_string(),
        "claude_desktop" | "claudedesktop" => "claude_desktop".to_string(),
        "open_code" => "opencode".to_string(),
        other => other.to_string(),
    }
}

/// "RTK (Rust Token Killer)" is just RTK in text output.
pub(crate) fn short_name(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

/// Client IDs as the names people know, for text output.
pub(crate) fn display_names(ids: &[String]) -> String {
    let names: Vec<_> = ids
        .iter()
        .map(|id| match id.as_str() {
            "claude" | "claude_code" => "Claude Code",
            "codex" => "Codex",
            "opencode" => "OpenCode",
            other => other,
        })
        .collect();
    names.join(", ")
}

/// Returns true if two client identifiers match after normalization.
pub fn matches_client(a: &str, b: &str) -> bool {
    normalize_client_id(a) == normalize_client_id(b)
}

/// Validates that a user-specified client name is recognized by Kedvio.
///
/// # Errors
///
/// Returns [`KedvioError::Other`] if the client is not recognized.
pub fn validate_client_id(client: &str) -> Result<(), KedvioError> {
    let norm = normalize_client_id(client);
    if matches!(norm.as_str(), "claude" | "codex" | "opencode") {
        Ok(())
    } else {
        Err(KedvioError::Other(format!(
            "Unknown client '{client}'. Supported CLI clients: claude, codex, opencode"
        )))
    }
}

/// A client capability (MCP, plugin, hook, instructions, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    /// Supports MCP servers via `~/.claude.json` or similar.
    Mcp,
    /// Supports Claude Code plugins / skills.
    Plugin,
    /// Supports hooks (command lifecycle).
    Hook,
    /// Supports AGENTS.md / CLAUDE.md instruction injection.
    Instructions,
}

impl std::fmt::Display for Capability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Mcp => "mcp",
            Self::Plugin => "plugin",
            Self::Hook => "hook",
            Self::Instructions => "instructions",
        };
        f.write_str(s)
    }
}

/// A detected client, including version info.
#[derive(Debug, Clone)]
pub struct DetectedClient {
    /// Stable client identifier (e.g. `claude`, `claude_desktop`, `codex`).
    pub id: &'static str,
    /// Human-readable display name (e.g. "Claude Code").
    pub name: &'static str,
    /// Detected version string (best effort; `"unknown"` if unavailable).
    pub version: String,
    /// Capabilities this client supports.
    pub capabilities: Vec<Capability>,
}

/// A plugin/hook addon spec read from the catalog.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PluginAddon {
    /// Stable addon identifier.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Pinned version (e.g. `1.2.3`).
    pub version: String,
    /// The client this addon targets (e.g. `claude`, `codex`).
    pub client: String,
    /// Marketplace owner/repo for marketplace installs.
    pub marketplace: Option<String>,
    /// Plugin reference within the marketplace.
    pub plugin_ref: Option<String>,
}

impl PluginAddon {
    /// The marketplace owner/repo, if any.
    pub fn marketplace(&self) -> Option<&str> {
        self.marketplace.as_deref()
    }

    /// The plugin reference within the marketplace, if any.
    pub fn plugin_ref(&self) -> Option<&str> {
        self.plugin_ref.as_deref()
    }
}

/// A hook spec read from the catalog.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HookSpec {
    /// Stable hook identifier.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Pinned version (e.g. `1.2.3`).
    pub version: String,
    /// The client this hook targets (e.g. `claude`, `codex`).
    pub client: String,
    /// Tool name matched by this hook.
    #[serde(default)]
    pub matcher: String,
    /// Claude hook lifecycle event; omitted catalog values use `PreToolUse`.
    #[serde(default = "default_hook_event")]
    pub event: String,
    /// Shell command used to invoke the hook.
    #[serde(default)]
    pub command: String,
    /// Optional client-enforced timeout in seconds for this hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
}

fn default_hook_event() -> String {
    "PreToolUse".into()
}

/// What a client's own files say about a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginState {
    /// Installed and switched on.
    Active,
    /// Installed, but switched off in the client.
    Disabled,
    /// Not installed, whatever Kedvio's receipt says.
    Missing,
}

/// Whether the client's entry is exactly the one in Kedvio's `receipt`. Without a receipt the
/// client's configuration is not read, so a broken file with nothing of Kedvio's stops nothing.
fn entry_is_ours(
    receipt: &std::path::Path,
    live: impl FnOnce() -> Result<Option<crate::catalog::schema::McpEntry>, KedvioError>,
) -> Result<bool, KedvioError> {
    if !receipt.try_exists()? {
        return Ok(false);
    }
    let Some(live) = live()? else {
        return Ok(false);
    };
    let recorded = serde_json::from_slice(&std::fs::read(receipt)?).map_err(|_| {
        KedvioError::Other(format!(
            "{} is damaged. Remove the MCP server it was for and run this again",
            receipt.display()
        ))
    })?;
    Ok(live == recorded)
}

/// Whether an agent uses `folder`: `variable` can point it to another one.
pub(crate) fn reads_folder(variable: &str, folder: &std::path::Path) -> bool {
    let Some(elsewhere) = std::env::var_os(variable).filter(|value| !value.is_empty()) else {
        return true;
    };
    let elsewhere = std::path::Path::new(&elsewhere);
    elsewhere == folder
        || matches!(
            (elsewhere.canonicalize(), folder.canonicalize()),
            (Ok(a), Ok(b)) if a == b
        )
}

/// Says that `adapter`'s agent reads another settings folder than the one Kedvio writes to.
pub(crate) fn unread_folder(adapter: &dyn ClientAdapter) -> Option<String> {
    let (variable, name) = match adapter.id() {
        "claude" => ("CLAUDE_CONFIG_DIR", ".claude"),
        "codex" => ("CODEX_HOME", ".codex"),
        _ => return None,
    };
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    let ours = adapter
        .managed_files()
        .iter()
        .any(|file| file.starts_with(&home));
    (ours && !reads_folder(variable, &home.join(name))).then(|| {
        format!(
            "{variable} points {} to another folder, but Kedvio writes to ~/{name}. What Kedvio sets up there has no effect while {variable} is set",
            adapter.name()
        )
    })
}

/// Trait for client-specific behavior (config read/write, detection, capabilities).
pub trait ClientAdapter {
    /// Reads whether the client itself still has a plugin installed and switched on.
    ///
    /// Reads the client's files only; it never starts the client.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the client's plugin files cannot be read.
    fn plugin_state(&self, _plugin_ref: &str) -> Result<PluginState, KedvioError> {
        Ok(PluginState::Missing)
    }

    /// Files this adapter may modify, for transactional rollback.
    fn managed_files(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    /// Compacts embedded configuration metadata or restores an unchanged owned snapshot.
    /// `Some` selects compaction aggressiveness; `None` requests restoration.
    fn compact_configuration(
        &self,
        _receipts: &std::path::Path,
        _compact: Option<bool>,
    ) -> Result<usize, KedvioError> {
        Err(KedvioError::UnsupportedOperation {
            client: self.id().into(),
            operation: "embedded configuration compaction".into(),
        })
    }

    /// Stable client identifier (e.g. `"claude"`, `"codex"`).
    fn id(&self) -> &str;

    /// Human-readable display name (e.g. `"Claude Code"`).
    fn name(&self) -> &str;

    /// Detect whether this client is installed and return version info.
    fn detect(&self) -> Option<DetectedClient>;

    /// Capabilities supported by this client.
    fn capabilities(&self) -> Vec<Capability>;

    /// Read an existing MCP entry for the given server ID.
    fn read_mcp_entry(
        &self,
        server_id: &str,
    ) -> Result<Option<crate::catalog::schema::McpEntry>, KedvioError>;

    /// Write an MCP entry for the given server ID.
    fn write_mcp_entry(
        &self,
        server_id: &str,
        entry: &crate::catalog::schema::McpEntry,
    ) -> Result<(), KedvioError>;

    /// Remove an MCP entry for the given server ID.
    fn remove_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError>;

    /// Kedvio's record of adding this MCP entry, if there is one.
    fn mcp_record(&self, _server_id: &str) -> Option<std::path::PathBuf> {
        None
    }

    /// Disables a managed MCP entry, retaining explicit user intent where supported.
    fn disable_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError> {
        self.remove_mcp_entry(server_id)
    }

    /// Clears recorded disablement after an explicit successful enable operation.
    fn clear_mcp_disablement(&self, _server_id: &str) -> Result<(), KedvioError> {
        Ok(())
    }

    /// Returns whether an absent registration is explicitly disabled.
    fn is_mcp_disabled(&self, _server_id: &str) -> Result<bool, KedvioError> {
        Ok(false)
    }

    /// Whether the server is switched off for this client: a recorded disablement, or the
    /// client's own off switch where it has one. Reporting only; checks still compare entries.
    fn mcp_switched_off(&self, server_id: &str) -> Result<bool, KedvioError> {
        self.is_mcp_disabled(server_id)
    }

    /// Verify the MCP entry for the given server ID matches expectations.
    fn verify_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError>;

    /// Synchronizes optional tool-specific guidance without changing other instruction blocks.
    fn sync_mcp_guidance(&self, _server_id: &str) -> Result<(), KedvioError> {
        Ok(())
    }

    /// Returns whether optional tool-specific guidance is present for this client.
    fn verify_mcp_guidance(&self, _server_id: &str) -> Result<bool, KedvioError> {
        Ok(true)
    }

    /// Install a plugin (native CLI or marketplace).
    fn install_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError>;

    /// Remove a previously installed plugin. A plugin file the user edited is left in place.
    fn remove_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError>;

    /// Remove a native plugin through an explicitly selected command with bounded cancellation.
    /// Adapters without a qualified native lifecycle return an explicit unsupported error.
    fn remove_plugin_with_executable(
        &self,
        _addon: &PluginAddon,
        _executable: &std::path::Path,
        _should_stop: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Result<(), KedvioError> {
        Err(KedvioError::Other(
            "Native plugin removal is unavailable for this client".into(),
        ))
    }

    /// Install a hook entry.
    fn install_hook(&self, hook: &HookSpec) -> Result<(), KedvioError>;

    /// Remove a previously installed hook.
    fn remove_hook(&self, hook: &HookSpec) -> Result<(), KedvioError>;

    /// Compare a hook in the client's settings with what Kedvio recorded writing there.
    fn hook_state(&self, _hook: &HookSpec) -> Result<HookState, KedvioError> {
        Ok(HookState::NotInstalled)
    }

    /// Write a fenced managed block into the client's instructions file.
    fn write_managed_instructions(&self, body: &str) -> Result<(), KedvioError>;

    /// Read the managed block from the client's instructions file, if present.
    fn read_managed_instructions(&self) -> Option<String>;

    /// Remove the managed block from the client's instructions file.
    fn remove_managed_instructions(&self) -> Result<(), KedvioError>;
    /// Returns the instructions file for integrations requiring adjacent owned guidance.
    fn instructions_file_path(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// Writes only this tool's owned guidance, preserving other tools and legacy custom text.
    fn write_tool_instructions(&self, tool: &str, body: &str) -> Result<(), KedvioError> {
        let existing = self.read_managed_instructions().unwrap_or_default();
        let updated = instructions::update_tool_instructions(&existing, tool, body, false)?;
        self.write_managed_instructions(&updated)
    }

    /// Removes only an unchanged named section or exact legacy tool body.
    fn remove_tool_instructions(&self, tool: &str, expected: &str) -> Result<(), KedvioError> {
        let existing = self.read_managed_instructions().unwrap_or_default();
        let updated = instructions::update_tool_instructions(&existing, tool, expected, true)?;
        if updated.trim().is_empty() {
            self.remove_managed_instructions()
        } else if updated != existing {
            self.write_managed_instructions(&updated)
        } else {
            Ok(())
        }
    }
}
