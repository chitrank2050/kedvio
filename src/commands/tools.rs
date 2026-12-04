//! Tools command: lists available tools in the embedded catalog.

use serde::{Deserialize, Serialize};

use crate::catalog::load_catalog;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// Serializable tool summary for JSON output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolReport {
    /// Stable tool identifier.
    pub id: String,
    /// Tool display name.
    pub name: String,
    /// Short description from the embedded catalogue.
    pub description: String,
    /// Version selected by the managed current link, if present.
    pub active_version: Option<String>,
    /// Pinned version.
    pub version: String,
    /// Tool runtime kind (e.g. `python`, `node`, `native`, `plugin`).
    pub kind: String,
    /// Installation strategy.
    pub install_strategy: String,
    /// Supported client identifiers.
    pub supported_clients: Vec<String>,
}

/// Executes the `kedvio tools` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if the catalogue, tool version links, or JSON output cannot be read or produced.
pub fn run(paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
    let catalog = load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;

    let mut reports: Vec<ToolReport> = catalog
        .tools
        .values()
        .map(|entry| {
            Ok(ToolReport {
                id: entry.id.clone(),
                name: entry.name.clone(),
                description: entry.description.clone(),
                active_version: if json {
                    super::rollback::current_version(paths, &entry.id)?
                } else {
                    None
                },
                version: entry.version.clone(),
                kind: entry.r#type.to_string(),
                install_strategy: entry.install_strategy.clone(),
                supported_clients: entry.supported_clients.clone(),
            })
        })
        .collect::<Result<_, KedvioError>>()?;

    reports.sort_by(|a, b| a.id.cmp(&b.id));

    if json {
        let json_output = serde_json::to_string_pretty(&reports)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize tools report: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    println!("Available Catalog Tools:");
    for tool in &reports {
        let clients = tool.supported_clients.join(", ");
        println!(
            "  • {} ({}) [{}] — clients: {}",
            tool.name,
            crate::core::version::label(&tool.version),
            tool.kind,
            clients
        );
    }

    Ok(())
}
