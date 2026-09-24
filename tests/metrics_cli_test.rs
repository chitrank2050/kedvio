//! Public CLI behavior for local metrics recording controls.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::cli::MetricsCommand;
use kedvio::commands::metrics::manage;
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
    manage(&paths, MetricsCommand::Reset { yes: true }).unwrap();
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

    let result = manage(&paths, MetricsCommand::Reset { yes: false });
    assert!(result.is_err());
    assert_eq!(MetricsLedger::load(&paths.metrics).unwrap().events.len(), 1);
}
