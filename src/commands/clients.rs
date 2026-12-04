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

    println!("Detected AI Coding Clients:");
    if reports.is_empty() {
        println!("  (none detected in default locations)");
    } else {
        for client in &reports {
            let caps = client.capabilities.join(", ");
            println!(
                "  ✓ {} ({}) [capabilities: {}]",
                client.name,
                crate::core::version::label(&client.version),
                caps
            );
        }
    }

    Ok(())
}
