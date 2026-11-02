//! Passive versioned core inspection for terminal and native consumers.

use crate::core::{error::KedvioError, paths::KedvioPaths};

/// Prints inspected configuration without probing or launching coding clients.
///
/// # Errors
/// Returns an error if home, executable identity or serialization is unavailable.
pub fn run(paths: &KedvioPaths, json: bool) -> Result<(), KedvioError> {
    let home = directories::BaseDirs::new()
        .ok_or_else(|| KedvioError::Other("could not resolve user home directory".into()))?;
    let report = crate::management::inspect::inspect(paths, home.home_dir())?;
    if json {
        println!("{}", serde_json::to_string(&report)?);
    } else {
        println!(
            "Kedvio {} · {}",
            report.core_version,
            report.executable.display()
        );
        println!("State: {}", report.root.display());
        let marker = match report.integrations.first().and_then(|item| item.enabled) {
            Some(true) => "present (experimental)",
            Some(false) => "absent (disabled)",
            None => "unavailable",
        };
        println!("Output optimizer opt-in marker: {marker}");
        for item in report.integrations {
            println!(
                "{} / {}: {:?} · enablement: {} · {}",
                item.client,
                item.mechanism,
                item.status,
                item.enabled
                    .map(|enabled| if enabled { "enabled" } else { "disabled" })
                    .unwrap_or("unavailable"),
                item.reason
            );
        }
        println!("Configuration is not proof of activity. Collection consent is independent.");
    }
    Ok(())
}
