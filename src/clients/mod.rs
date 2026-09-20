//! Client detection and adapter trait.

pub mod detection;
pub mod trait_def;

pub use detection::detect_all_clients;

use crate::core::error::KedvioError;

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
    /// Writes to global config file.
    GlobalConfig,
    /// Writes to project-local config.
    ProjectConfig,
}

impl std::fmt::Display for Capability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Mcp => "mcp",
            Self::Plugin => "plugin",
            Self::Hook => "hook",
            Self::Instructions => "instructions",
            Self::GlobalConfig => "global-config",
            Self::ProjectConfig => "project-config",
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
#[derive(Debug, Clone)]
pub struct PluginAddon {
    /// Stable addon identifier.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Pinned version (e.g. `1.2.3`).
    pub version: String,
    /// The client this addon targets (e.g. `claude`, `codex`).
    pub client: String,
}

/// A hook spec read from the catalog.
#[derive(Debug, Clone)]
pub struct HookSpec {
    /// Stable hook identifier.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Pinned version (e.g. `1.2.3`).
    pub version: String,
    /// The client this hook targets (e.g. `claude`, `codex`).
    pub client: String,
}

/// Trait for client-specific behavior (config read/write, detection, capabilities).
pub trait ClientAdapter {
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

    /// Verify the MCP entry for the given server ID matches expectations.
    fn verify_mcp_entry(&self, server_id: &str) -> Result<(), KedvioError>;

    /// Install a plugin (native CLI or marketplace).
    fn install_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError>;

    /// Remove a previously installed plugin.
    fn remove_plugin(&self, addon: &PluginAddon) -> Result<(), KedvioError>;

    /// Install a hook entry.
    fn install_hook(&self, hook: &HookSpec) -> Result<(), KedvioError>;

    /// Remove a previously installed hook.
    fn remove_hook(&self, hook: &HookSpec) -> Result<(), KedvioError>;
}
