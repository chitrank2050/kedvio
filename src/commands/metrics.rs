//! Internal metrics recording command used by managed hooks.

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};

/// Runs a user-facing local metrics setting or ledger action.
pub fn manage(paths: &KedvioPaths, action: crate::cli::MetricsCommand) -> Result<(), KedvioError> {
    use std::io::IsTerminal;
    let is_interactive = std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && std::env::var_os("KEDVIO_NON_INTERACTIVE").is_none();
    manage_with_interactive(paths, action, is_interactive)
}

/// Runs a local metrics setting or ledger action with explicit interactive confirmation control.
///
/// # Errors
///
/// Returns a [`KedvioError`] if the ledger cannot be loaded or updated, or if non-interactive confirmation is denied.
pub fn manage_with_interactive(
    paths: &KedvioPaths,
    action: crate::cli::MetricsCommand,
    is_interactive: bool,
) -> Result<(), KedvioError> {
    match action {
        #[cfg(unix)]
        crate::cli::MetricsCommand::Transcripts { client, command } => {
            return manage_transcripts(paths, command, client, is_interactive);
        }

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
        crate::cli::MetricsCommand::Reset { yes, all } => {
            let rtk_bin = paths.tools.join("rtk/current/rtk");
            let rtk_available = rtk_bin.exists();

            let prompt = if rtk_available || all {
                "Delete all stored Kedvio metrics and reset RTK token statistics?"
            } else {
                "Delete all stored metrics events?"
            };

            if !confirm_action(yes, prompt, is_interactive)? {
                println!("Metrics reset cancelled.");
                return Ok(());
            }

            MetricsLedger::reset(&paths.metrics)?;
            println!("Stored Kedvio metrics events were deleted.");

            if (rtk_available || all) && rtk_bin.exists() {
                let _ = std::fs::remove_file("/tmp/rtk-history.db");
                let _ = std::fs::remove_file("/tmp/rtk-history.db-wal");
                let _ = std::fs::remove_file("/tmp/rtk-history.db-shm");
                let _ = std::process::Command::new(&rtk_bin)
                    .args(["gain", "--reset", "--yes"])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
                println!("RTK token statistics were reset to zero.");
            }
        }
        crate::cli::MetricsCommand::Prune { before, yes } => {
            let parsed_before = time::OffsetDateTime::parse(
                &before,
                &time::format_description::well_known::Rfc3339,
            )
            .map_err(|_| KedvioError::Other("--before must be an RFC 3339 timestamp".into()))?;
            let before = parsed_before
                .to_offset(time::UtcOffset::UTC)
                .format(&time::format_description::well_known::Rfc3339)
                .map_err(|error| {
                    KedvioError::Other(format!("invalid --before timestamp: {error}"))
                })?;
            if !confirm_action(
                yes,
                "Delete stored metrics events before this time?",
                is_interactive,
            )? {
                println!("Metrics prune cancelled.");
                return Ok(());
            }
            let mut ledger = MetricsLedger::default();
            let pruned = ledger.prune_before(&paths.metrics, &before)?;
            println!("Deleted {pruned} metrics events.");
        }
    }
    Ok(())
}

fn confirm_action(yes: bool, prompt: &str, is_interactive: bool) -> Result<bool, KedvioError> {
    if yes {
        return Ok(true);
    }
    if !is_interactive {
        return Err(KedvioError::Other(
            "metrics change requires confirmation; pass --yes in non-interactive use".into(),
        ));
    }
    dialoguer::Confirm::new()
        .with_prompt(prompt)
        .default(false)
        .interact()
        .map_err(|error| KedvioError::Other(format!("metrics confirmation failed: {error}")))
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
    let timestamp = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|error| KedvioError::Other(format!("clock error: {error}")))?;
    MetricsLedger::record_if_enabled(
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
    )?;
    Ok(())
}

#[cfg(unix)]
fn manage_transcripts(
    paths: &KedvioPaths,
    command: crate::cli::TranscriptCommand,
    client: crate::metrics::transcripts::Client,
    interactive: bool,
) -> Result<(), KedvioError> {
    use crate::{cli::TranscriptCommand as Action, metrics::transcripts};
    let (report, json) = match command {
        Action::Enable { root, history } => {
            // This is the explicit consent operation; ordinary enable never reaches it.
            println!("Transcript source root: {}", root.display());
            (
                transcripts::enable_for(paths, &root, history, client)
                    .map_err(KedvioError::Transcript)?,
                false,
            )
        }
        Action::Status { json } => (
            transcripts::status_for(paths, client).map_err(KedvioError::Transcript)?,
            json,
        ),
        Action::Refresh { root, json } => (
            transcripts::refresh_for(paths, &root, client).map_err(KedvioError::Transcript)?,
            json,
        ),
        Action::Disable => (
            transcripts::disable_for(paths, client).map_err(KedvioError::Transcript)?,
            false,
        ),
        Action::Reset { yes } => {
            if confirm_action(
                yes,
                "Delete transcript-derived state only (source logs and ordinary metrics are kept)?",
                interactive,
            )? {
                transcripts::reset_for(paths, client).map_err(KedvioError::Transcript)?;
                println!("Transcript-derived state deleted; consent disabled.");
            }
            return Ok(());
        }
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!(
            "Transcript ingestion: {}",
            if report.enabled {
                "enabled"
            } else {
                "disabled"
            }
        );
        println!(
            "Adapter: {} (best-effort observed records; billing completeness unknown)",
            report.adapter
        );
        println!(
            "Accepted responses: {}; conflicts: {}",
            report.accepted, report.conflicts
        );
        let show = |n: Option<u64>| n.map_or_else(|| "unknown".to_string(), |n| n.to_string());
        println!(
            "Input: {}; cache reads: {}; cache writes: {}; output: {}",
            show(report.counts.input),
            show(report.counts.read),
            show(report.counts.write),
            show(report.counts.output)
        );
        println!("Coverage: {}", serde_json::to_string(&report.coverage)?);
    }
    Ok(())
}
