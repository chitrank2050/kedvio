//! Catalog schema types.

use std::collections::BTreeMap;

/// Top-level catalog as parsed from `assets/catalog.toml`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Catalog {
    /// Catalog metadata.
    pub meta: Meta,
    /// Managed tools keyed by tool id.
    pub tools: BTreeMap<String, ToolEntry>,
}

/// Catalog metadata.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Meta {
    /// Schema version of the catalog file.
    pub schema_version: u32,
}

/// A single managed tool entry in the catalog.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ToolEntry {
    /// Stable tool identifier (e.g. `markitdown`).
    pub id: String,
    /// Human-readable tool name.
    pub name: String,
    /// Short, user-facing explanation of what the tool does.
    pub description: String,
    /// Exact pinned version (e.g. `1.2.3`).
    pub version: String,
    /// Tool type tag (`python`, `node`, `native`, `plugin`).
    pub r#type: ToolKind,
    /// Runtime required to run the tool.
    pub runtime: String,
    /// Clients this tool can be integrated with.
    pub supported_clients: Vec<String>,
    /// Integration strategy.
    pub integration: String,
    /// Install strategy description (e.g. `pip`, `npm`, `prebuilt_binary`).
    pub install_strategy: String,
    /// Health check command to verify a working install.
    #[serde(default)]
    pub health_check: Vec<String>,
    /// Python-only options.
    #[serde(default)]
    pub python: Option<PythonOptions>,
    /// Node-only options.
    #[serde(default)]
    pub node: Option<NodeOptions>,
    /// Native-only options.
    #[serde(default)]
    pub native: Option<NativeOptions>,
    /// Per-platform release archives to download (native tools).
    #[serde(default)]
    pub download_urls: BTreeMap<String, String>,
    /// Per-platform sha256 checksums, formatted `sha256:<hex>` (native tools).
    #[serde(default)]
    pub checksums: BTreeMap<String, String>,
    /// Plugin-only options.
    #[serde(default)]
    pub plugin: Option<PluginOptions>,
    /// Optional MCP server entry template written into client configs.
    #[serde(default)]
    pub mcp_entry: Option<McpEntry>,
}

/// Tool type tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// Python package installed into a venv.
    Python,
    /// npm package installed with node_modules.
    Node,
    /// Prebuilt native binary per platform.
    Native,
    /// Marketplace plugin (claude/codex plugins).
    Plugin,
}

impl std::fmt::Display for ToolKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Python => "python",
            Self::Node => "node",
            Self::Native => "native",
            Self::Plugin => "plugin",
        };
        f.write_str(s)
    }
}

/// Options for Python tools.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PythonOptions {
    /// Whether the tool gets its own isolated venv.
    pub isolated: bool,
    /// PyPI package name to install.
    pub pip_package: String,
}

/// Options for Node tools.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NodeOptions {
    /// npm package name to install.
    pub npm_package: String,
}

/// Options for native tools.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NativeOptions {
    /// Environment variable to set for the tool's cache directory.
    #[serde(default)]
    pub cache_env_var: Option<String>,
}

/// Options for marketplace plugins.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginOptions {
    /// Marketplace owner/repo.
    pub marketplace: String,
    /// Display name of the marketplace.
    pub marketplace_name: String,
    /// Plugin reference within the marketplace.
    pub plugin_ref: String,
}

/// MCP server entry template written into client configs.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct McpEntry {
    /// Executable path (may contain `{runtime_node}` / `{tool_dir}` templates).
    pub command: String,
    /// Arguments (may contain template placeholders).
    #[serde(default)]
    pub args: Vec<String>,
    /// Arguments prefixed before client-specific ones.
    #[serde(default)]
    pub base_args: Vec<String>,
    /// Environment variables with templated values.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Optional environment variable name for hook path injection (settings.json).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env_var: Option<String>,
}
