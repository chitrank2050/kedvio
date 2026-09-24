//! Internal metrics recording command used by managed hooks.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};

/// Runs a user-facing local metrics setting or ledger action.
pub fn manage(paths: &KedvioPaths, action: crate::cli::MetricsCommand) -> Result<(), KedvioError> {
    match action {
        crate::cli::MetricsCommand::Status => {
            let enabled = MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock)?;
            let ledger = MetricsLedger::load(&paths.metrics)?;
            println!(
                "Metrics recording: {}",
                if enabled { "enabled" } else { "disabled" }
            );
            println!("Stored events: {}", ledger.events.len());
        }
        crate::cli::MetricsCommand::Enable => {
            MetricsLedger::set_recording_enabled(&paths.metrics, &paths.metrics_lock, true)?;
            println!("Local metrics recording enabled.");
        }
        crate::cli::MetricsCommand::Disable => {
            MetricsLedger::set_recording_enabled(&paths.metrics, &paths.metrics_lock, false)?;
            println!("Local metrics recording disabled; stored events were kept.");
        }
        crate::cli::MetricsCommand::Reset { yes } => {
            if !confirm_reset(yes)? {
                println!("Metrics reset cancelled.");
                return Ok(());
            }
            MetricsLedger::reset(&paths.metrics)?;
            println!("Stored metrics events were deleted.");
        }
    }
    Ok(())
}

fn confirm_reset(yes: bool) -> Result<bool, KedvioError> {
    use std::io::IsTerminal;
    if yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err(KedvioError::Other(
            "metrics reset requires confirmation; pass --yes in non-interactive use".into(),
        ));
    }
    dialoguer::Confirm::new()
        .with_prompt("Delete all stored metrics events?")
        .default(false)
        .interact()
        .map_err(|error| KedvioError::Other(format!("metrics reset confirmation failed: {error}")))
}

/// Records one aggregate event for a managed hook.
#[allow(clippy::too_many_arguments)]
pub fn record(
    paths: &KedvioPaths,
    source: &str,
    tool: &str,
    client: &str,
    category: &str,
    input_bytes: u64,
    output_bytes: u64,
    failed_open: bool,
) -> Result<(), KedvioError> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| KedvioError::Other(format!("clock error: {error}")))?
        .as_secs()
        .to_string();
    MetricsLedger::record_best_effort_if_enabled(
        &paths.metrics,
        &paths.metrics_lock,
        MetricEvent {
            timestamp,
            client: client.to_string(),
            source: source.to_string(),
            tool: Some(tool.to_string()),
            command_category: Some(category.to_string()),
            input_bytes,
            output_bytes,
            measured_input_tokens: None,
            measured_output_tokens: None,
            failed_open,
        },
    );
    Ok(())
}
