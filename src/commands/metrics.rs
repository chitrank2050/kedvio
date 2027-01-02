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

        crate::cli::MetricsCommand::ToolCalls { command } => {
            return crate::commands::tool_calls::manage(paths, command);
        }
        crate::cli::MetricsCommand::Status => {
            let enabled = MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock)?;
            let ledger = MetricsLedger::checkpoint_snapshot(&paths.metrics)?;
            println!(
                "Metrics recording: {}",
                if enabled { "enabled" } else { "disabled" }
            );
            println!("Stored events: {}", ledger.events.len());
            if ledger.skipped_lines > 0 {
                println!(
                    "Damaged metrics lines skipped: {} (see `kedvio doctor`)",
                    ledger.skipped_lines
                );
            }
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

            let prompt = if all {
                "Delete Kedvio's recorded metrics events and reset RTK's token statistics? Transcript measurements will be kept."
            } else {
                "Delete all stored metrics events?"
            };

            if !confirm_action(yes, prompt, is_interactive)? {
                println!("Metrics reset cancelled.");
                return Ok(());
            }

            MetricsLedger::reset(&paths.metrics)?;
            println!("Stored Kedvio metrics events were deleted.");

            if all {
                if !crate::commands::savings::reset_rtk_statistics(&rtk_bin) {
                    return Err(KedvioError::Other(
                        "Kedvio metrics were deleted, but RTK statistics could not be reset; RTK was unavailable, failed, exceeded its output limit or timed out".into(),
                    ));
                }
                println!("RTK token statistics were reset.");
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
                &format!("Delete all metrics events recorded before {before}?"),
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
    crate::commands::prompt::confirm(prompt, false)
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
            duration_ms: None,
            tool_failed: None,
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
        Action::Timeline { since, json } => {
            return print_timeline(paths, client, since.as_deref(), json);
        }
        Action::Refresh { root, all, json } => (refresh(paths, &root, client, all)?, json),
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
        if !report.versions.is_empty() {
            let mut versions: Vec<_> = report.versions.iter().collect();
            versions.sort_by(|a, b| b.1.accepted.cmp(&a.1.accepted).then(a.0.cmp(b.0)));
            let listed: Vec<String> = versions
                .iter()
                .map(|(version, tally)| {
                    let read = match tally.accepted {
                        1 => "1 record".to_string(),
                        n => format!("{n} records"),
                    };
                    match tally.rejected {
                        0 => format!("{version} ({read})"),
                        rejected => format!("{version} ({read}, {rejected} rejected)"),
                    }
                })
                .collect();
            println!(
                "Transcript records by client version: {}",
                listed.join(", ")
            );
        }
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

/// Reads new token counts once or, with `all`, until nothing is left to read.
#[cfg(unix)]
fn refresh(
    paths: &KedvioPaths,
    root: &std::path::Path,
    client: crate::metrics::transcripts::Client,
    all: bool,
) -> Result<crate::metrics::transcripts::Report, KedvioError> {
    use std::io::IsTerminal;
    // A long stretch of a file can hold nothing to count, so a few quiet reads aren't the end.
    const QUIET: u32 = 100;
    let read = || {
        crate::metrics::transcripts::refresh_for(paths, root, client)
            .map_err(KedvioError::Transcript)
    };
    let mut report = read()?;
    let mut quiet = 0;
    while all && report.coverage.backlog > 0 && quiet < QUIET {
        let next = read()?;
        if next.coverage.backlog != report.coverage.backlog && std::io::stderr().is_terminal() {
            eprintln!("{} files left to read", next.coverage.backlog);
        }
        let moved =
            next.coverage.backlog != report.coverage.backlog || next.accepted != report.accepted;
        quiet = if moved { 0 } else { quiet + 1 };
        report = next;
    }
    Ok(report)
}

/// Reads `--since`. Times are kept to the minute, so the cutoff is too: a response at 12:00:45
/// is kept for 12:00:30.
#[cfg(unix)]
pub(crate) fn cutoff(since: &str) -> Result<time::OffsetDateTime, KedvioError> {
    time::OffsetDateTime::parse(since, &time::format_description::well_known::Rfc3339)
        .ok()
        .and_then(|t| t.replace_second(0).ok())
        .and_then(|t| t.replace_nanosecond(0).ok())
        .ok_or_else(|| KedvioError::Other("--since needs an RFC 3339 time".into()))
}
#[cfg(unix)]
fn print_timeline(
    paths: &KedvioPaths,
    client: crate::metrics::transcripts::Client,
    since: Option<&str>,
    json: bool,
) -> Result<(), KedvioError> {
    let mut timeline = crate::metrics::transcripts::timeline_for(paths, client)
        .map_err(KedvioError::Transcript)?;
    if let Some(since) = since {
        let format = &time::format_description::well_known::Rfc3339;
        let cutoff = cutoff(since)?;
        let keep = |at: &str| time::OffsetDateTime::parse(at, format).is_ok_and(|t| t >= cutoff);
        timeline.points.retain(|p| keep(&p.point.at));
        timeline.compactions.retain(|c| keep(&c.at));
    }
    if json {
        println!("{}", serde_json::to_string(&timeline)?);
        return Ok(());
    }
    let sessions: std::collections::BTreeSet<_> =
        timeline.points.iter().map(|p| &p.point.session).collect();
    let peak = timeline.points.iter().filter_map(|p| p.counts.input).max();
    println!(
        "Transcript timeline ({}): {}",
        timeline.adapter,
        if timeline.enabled {
            "enabled"
        } else {
            "disabled"
        }
    );
    println!(
        "Responses: {} across {} sessions; compactions: {}",
        timeline.points.len(),
        sessions.len(),
        timeline.compactions.len()
    );
    println!(
        "Largest context: {}",
        peak.map_or_else(|| "unknown".to_string(), |n| format!("{n} tokens"))
    );
    Ok(())
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used, clippy::panic)]
mod reset_boundary_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn local_reset_does_not_invoke_installed_rtk() {
        let dir = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(dir.path().join("state"));
        let rtk = paths.tools.join("rtk/current/rtk");
        std::fs::create_dir_all(rtk.parent().unwrap()).unwrap();
        let called = dir.path().join("external-reset");
        std::fs::write(
            &rtk,
            format!("#!/bin/sh\nprintf called > '{}'\n", called.display()),
        )
        .unwrap();
        std::fs::set_permissions(&rtk, std::fs::Permissions::from_mode(0o700)).unwrap();
        manage_with_interactive(
            &paths,
            crate::cli::MetricsCommand::Reset {
                yes: true,
                all: false,
            },
            false,
        )
        .unwrap();
        assert!(!called.exists(), "local-only reset invoked external RTK");
    }

    #[test]
    fn all_reset_explicitly_invokes_rtk_and_reports_failure() {
        let dir = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(dir.path().join("state"));
        let rtk = paths.tools.join("rtk/current/rtk");
        std::fs::create_dir_all(rtk.parent().unwrap()).unwrap();
        let called = dir.path().join("requested-reset");
        std::fs::write(
            &rtk,
            format!("#!/bin/sh\n[ \"$*\" = 'gain --reset --yes' ] || exit 9\nprintf called > '{}'\nexit 1\n", called.display()),
        ).unwrap();
        std::fs::set_permissions(&rtk, std::fs::Permissions::from_mode(0o700)).unwrap();
        let error = manage_with_interactive(
            &paths,
            crate::cli::MetricsCommand::Reset {
                yes: true,
                all: true,
            },
            false,
        )
        .unwrap_err();
        assert!(called.exists());
        assert!(
            error
                .to_string()
                .contains("Kedvio metrics were deleted, but RTK statistics could not be reset")
        );
    }

    #[test]
    fn all_reset_missing_rtk_is_not_reported_as_success() {
        let dir = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(dir.path().join("state"));
        let result = manage_with_interactive(
            &paths,
            crate::cli::MetricsCommand::Reset {
                yes: true,
                all: true,
            },
            false,
        );
        assert!(result.is_err());
    }
}
