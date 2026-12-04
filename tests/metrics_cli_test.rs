//! Public CLI behavior for local metrics recording controls.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::cli::MetricsCommand;
use kedvio::commands::metrics::{manage, manage_with_interactive};
use kedvio::core::paths::KedvioPaths;
use kedvio::metrics::{MetricEvent, MetricsLedger};
use tempfile::TempDir;

fn event() -> MetricEvent {
    MetricEvent {
        timestamp: "2026-09-22T00:00:00Z".into(),
        client: "codex".into(),
        source: "markitdown".into(),
        tool: Some("markitdown".into()),
        command_category: Some("document".into()),
        input_bytes: 12,
        output_bytes: 8,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: None,
        tool_failed: None,
    }
}

#[test]
fn metrics_controls_toggle_consent_and_reset_preserves_preference() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));

    manage(&paths, MetricsCommand::Enable).unwrap();
    assert!(MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock).unwrap());
    MetricsLedger::record(&paths.metrics, &paths.metrics_lock, event()).unwrap();

    manage(&paths, MetricsCommand::Disable).unwrap();
    assert!(!MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock).unwrap());
    assert_eq!(MetricsLedger::load(&paths.metrics).unwrap().events.len(), 1);

    manage(&paths, MetricsCommand::Enable).unwrap();
    manage(
        &paths,
        MetricsCommand::Reset {
            yes: true,
            all: false,
        },
    )
    .unwrap();
    assert!(MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock).unwrap());
    assert!(
        MetricsLedger::load(&paths.metrics)
            .unwrap()
            .events
            .is_empty()
    );
}

#[test]
fn reset_requires_yes_when_running_without_a_terminal() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    MetricsLedger::record(&paths.metrics, &paths.metrics_lock, event()).unwrap();

    let result = manage_with_interactive(
        &paths,
        MetricsCommand::Reset {
            yes: false,
            all: false,
        },
        false,
    );
    assert!(result.is_err());
    assert_eq!(MetricsLedger::load(&paths.metrics).unwrap().events.len(), 1);
}

#[test]
fn prune_uses_normalized_utc_cutoff_and_requires_noninteractive_confirmation() {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    let mut ledger = MetricsLedger::default();
    ledger
        .append(&paths.metrics, event_with_time("2026-09-21T23:00:00Z"))
        .unwrap();
    ledger
        .append(&paths.metrics, event_with_time("2026-09-22T00:00:00Z"))
        .unwrap();

    let cancelled = manage_with_interactive(
        &paths,
        MetricsCommand::Prune {
            before: "2026-09-22T00:00:00Z".into(),
            yes: false,
        },
        false,
    );
    assert!(cancelled.is_err());
    assert_eq!(MetricsLedger::load(&paths.metrics).unwrap().events.len(), 2);

    manage(
        &paths,
        MetricsCommand::Prune {
            before: "2026-09-22T02:00:00+02:00".into(),
            yes: true,
        },
    )
    .unwrap();
    let remaining = MetricsLedger::load(&paths.metrics).unwrap();
    assert_eq!(remaining.events.len(), 1);
    assert_eq!(remaining.events[0].timestamp, "2026-09-22T00:00:00Z");
}

fn event_with_time(timestamp: &str) -> MetricEvent {
    MetricEvent {
        timestamp: timestamp.into(),
        ..event()
    }
}
