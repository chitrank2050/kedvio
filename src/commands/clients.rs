//! Clients command: detects and reports installed AI coding clients.

use serde::{Deserialize, Serialize};

use crate::clients::detection::detect_all_clients;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// Serializable client summary for JSON output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientReport {
    /// Client identifier (e.g. `claude`, `codex`).
    pub id: String,
    /// Client display name.
    pub name: String,
    /// Detected client version.
    pub version: String,
    /// Supported capabilities.
    pub capabilities: Vec<String>,
}

/// Executes the `kedvio clients` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if client detection encounters a filesystem or environment error.
pub fn run(_paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
    let detected = detect_all_clients()?;

    let reports: Vec<ClientReport> = detected
        .iter()
        .map(|c| ClientReport {
            id: c.id.to_string(),
            name: c.name.to_string(),
            version: c.version.clone(),
            capabilities: c.capabilities.iter().map(|cap| cap.to_string()).collect(),
        })
        .collect();

    if json {
        let json_output = serde_json::to_string_pretty(&reports)
            .map_err(|e| KedvioError::Other(format!("Failed to serialize client report: {e}")))?;
        println!("{json_output}");
        return Ok(());
    }

    if reports.is_empty() {
        println!("No coding agents found. Kedvio works with Claude Code, Codex and OpenCode.");
        return Ok(());
    }
    println!("Coding agents found\n");
    for client in &reports {
        let name = crate::clients::display_names(std::slice::from_ref(&client.id));
        let version = match client.version.as_str() {
            "" | "unknown" => "version unknown",
            version => version,
        };
        println!("  ✓ {name:<11}  {version}");
    }

    Ok(())
}
