//! Tool integrations for AI agent clients.
//!
//! Handles installation, configuration, health checks, updates, and removal
//! for managed tools such as Context7, MarkItDown, Serena, etc.

pub mod codebase_memory;
pub mod context7;
pub mod markitdown;
pub mod ponytail;
pub mod rtk;
pub mod schema;
pub mod serena;

pub use codebase_memory::CodebaseMemoryIntegration;
pub use context7::Context7Integration;
pub use markitdown::MarkItDownIntegration;
pub use ponytail::PonytailIntegration;
pub use rtk::RtkIntegration;
pub use schema::{
    MinificationStats, SchemaMinifyOptions, minify_client_config, minify_json_string,
    minify_tool_definition, minify_tools_collection,
};
pub use serena::SerenaIntegration;

use crate::catalog::schema::McpEntry;
use crate::clients::{Capability, ClientAdapter, HookSpec, HookState};
use crate::core::error::KedvioError;

/// What an installation does for a client where the user switched the MCP server off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SwitchedOff {
    /// Register it again: the user selected the tool in setup.
    #[default]
    Enable,
    /// Leave the client alone: an update or repair is not a request to switch the tool on.
    Keep,
}

impl SwitchedOff {
    /// Registers `tool` with the client unless it is off there and must stay off. Returns
    /// whether the client was written.
    ///
    /// OpenCode keeps its own off switch in the entry, so its entry is still refreshed.
    pub(crate) fn register(
        self,
        adapter: &dyn ClientAdapter,
        tool: &str,
        entry: &McpEntry,
    ) -> Result<bool, KedvioError> {
        if self == Self::Keep && adapter.is_mcp_disabled(tool)? {
            tracing::info!(
                client = adapter.id(),
                tool,
                "Leaving MCP server switched off"
            );
            return Ok(false);
        }
        adapter.write_mcp_entry(tool, entry)?;
        Ok(true)
    }

    /// Installs `hook`, unless the user deleted it and it must stay off. It stays recorded, so
    /// repair can restore it.
    pub(crate) fn install_hook(
        self,
        adapter: &dyn ClientAdapter,
        hook: &HookSpec,
    ) -> Result<(), KedvioError> {
        if self == Self::Keep && adapter.hook_state(hook)? == HookState::Missing {
            tracing::info!(client = adapter.id(), hook = %hook.id, "Leaving deleted hook out");
            return Ok(());
        }
        adapter.install_hook(hook)
    }
}

/// Removes `hook` during an uninstall. One the user edited stays and is named.
pub(crate) fn remove_hook(adapter: &dyn ClientAdapter, hook: &HookSpec) -> Result<(), KedvioError> {
    adapter.remove_hook(hook)?;
    if adapter.hook_state(hook)? == HookState::Customized {
        println!(
            "{}: the {} hook was changed after Kedvio added it, so it was kept in the settings. Remove it there; what it runs is being uninstalled.",
            adapter.name(),
            hook.name
        );
    }
    Ok(())
}

/// Fails when a client's record of whether `tool` is switched off cannot be read, so that an
/// update stops before it changes anything.
///
/// # Errors
///
/// Returns [`KedvioError`] naming the client whose configuration or record is unreadable.
pub fn check_switched_off_records(
    adapters: &[&dyn ClientAdapter],
    tool: &str,
) -> Result<(), KedvioError> {
    for adapter in adapters {
        if adapter.capabilities().contains(&Capability::Mcp) {
            adapter.is_mcp_disabled(tool).map_err(|error| {
                KedvioError::Other(format!(
                    "Cannot tell whether {tool} is switched off for {}: {error}. Nothing was changed; run `kedvio mcp enable {tool}` or `kedvio mcp disable {tool}` for that client, then retry",
                    adapter.name()
                ))
            })?;
        }
    }
    Ok(())
}
