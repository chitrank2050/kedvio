//! Report aggregation and output-shape tests for local savings reporting.

#![allow(clippy::unwrap_used)]

use kedvio::commands::savings::{SavingsLedgerStatus, SavingsReport, matches_filters};
use kedvio::metrics::MetricEvent;

#[test]
fn json_report_reads_legacy_ledger_without_migrating_or_removing_it() {
    let temp = tempfile::tempdir().unwrap();
    let legacy = temp.path().join("metrics.json");
    let jsonl = temp.path().join("metrics.jsonl");
    let mut ledger = kedvio::metrics::MetricsLedger::default();
    ledger.events.push(event("test", "codex", 100, 40, false));
    let original = serde_json::to_vec(&ledger).unwrap();
    std::fs::write(&legacy, &original).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("KEDVIO_ROOT", temp.path())
        .args(["savings", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["event_count"], 1);
    assert_eq!(report["ledger_status"], "available");
    assert_eq!(std::fs::read(&legacy).unwrap(), original);
    assert!(!jsonl.exists());
}

#[test]
fn json_report_marks_a_busy_snapshot_unavailable_without_rewriting_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("metrics.jsonl");
    let original = b"{\"header\":{\"schema_version\":2}}\n";
    std::fs::write(&path, original).unwrap();
    let _lock = kedvio::state::lock::StateLock::acquire(&path.with_extension("lock")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("KEDVIO_ROOT", temp.path())
        .args(["savings", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["ledger_status"], "unavailable");
    assert_eq!(report["estimated_tokens_saved"], serde_json::Value::Null);
    assert_eq!(std::fs::read(&path).unwrap(), original);
}

fn event(source: &str, client: &str, input: u64, output: u64, failed_open: bool) -> MetricEvent {
    MetricEvent {
        timestamp: "2026-09-22T00:00:00Z".into(),
        client: client.into(),
        source: source.into(),
        tool: Some(source.into()),
        command_category: Some("test".into()),
        input_bytes: input,
        output_bytes: output,
        measured_input_tokens: Some(input / 2),
        measured_output_tokens: Some(output / 2),
        failed_open,
        duration_ms: None,
        tool_failed: None,
    }
}

#[test]
fn table_report_aggregates_bytes_tokens_and_fail_open_events() {
    let first = event("rtk", "codex", 100, 40, false);
    let second = event("markitdown", "claude", 80, 20, true);
    let report = SavingsReport::from_events(&[&first, &second]);
    assert_eq!(report.event_count, 2);
    assert_eq!(report.input_bytes, 80);
    assert_eq!(report.output_bytes, 20);
    assert_eq!(report.savings_ratio_percent, Some(75.0));
    assert_eq!(report.bytes_saved, None);
    assert_eq!(report.measured_input_tokens, Some(90));
    assert_eq!(report.measured_output_tokens, Some(30));
    assert_eq!(report.failed_open_events, 1);
    assert_eq!(report.ledger_status, SavingsLedgerStatus::Available);
}

#[test]
fn text_report_snapshot_covers_table_and_unavailable_measurements() {
    let mut measured = event("markitdown", "claude", 80, 20, true);
    measured.measured_input_tokens = None;
    measured.measured_output_tokens = None;
    let report = SavingsReport::from_events(&[&measured]);
    assert_eq!(
        report.render_text(),
        "Kedvio savings report\n  Metrics file: available\n  Events: 1\n  Recorded input bytes (excluding RTK): 80\n  Recorded output bytes (excluding RTK): 20\n  Savings ratio: 75.0%\n  Estimated tokens saved: 15\n  List price of those tokens: $0.0000 (@ $3.00/1M tokens; not a measured bill saving)\n  RTK: not requested (add --include-rtk)\n  Continued after an error: 1\n  Not measured: bytes saved (no validated output comparison), measured input tokens, measured output tokens\n"
    );
}

#[test]
fn text_events_line_explains_what_is_left_out() {
    let fold = event("outline", "claude", 80, 20, false);
    let call = event("mcp", "claude", 400, 0, false);
    let compact = event("schema_compact", "codex", 900, 300, false);
    let text = SavingsReport::from_events(&[&fold, &call, &compact]).render_text();
    assert!(
        text.contains("\n  Events: 1 counted of 3 recorded (MCP tool calls and configuration compaction aren't counted as savings)\n"),
        "{text}"
    );
}

#[test]
fn text_report_has_no_unavailable_lines() {
    let text = SavingsReport::from_events(&[]).render_text();
    assert!(
        !text.lines().any(|line| line.ends_with("unavailable")),
        "{text}"
    );
    assert_eq!(text.matches("Not measured:").count(), 1, "{text}");
    assert!(text.contains("savings ratio"), "{text}");
    assert_eq!(
        text.lines()
            .filter(|line| line.trim_start().starts_with("RTK"))
            .count(),
        1,
        "{text}"
    );
}

#[test]
fn json_report_keeps_its_fields() {
    let fold = event("outline", "claude", 80, 20, false);
    let call = event("mcp", "claude", 400, 0, false);
    let value = serde_json::to_value(SavingsReport::from_events(&[&fold, &call])).unwrap();
    assert_eq!(value["event_count"], 1);
    assert!(value.get("recorded_events").is_none());
    let keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
    let mut expected = [
        "ledger_status",
        "event_count",
        "input_bytes",
        "output_bytes",
        "savings_ratio_percent",
        "bytes_saved",
        "estimated_tokens_saved",
        "estimated_usd_saved",
        "cost_per_million",
        "measured_input_tokens",
        "measured_output_tokens",
        "failed_open_events",
        "rtk_bytes_saved",
        "rtk_summary",
    ];
    expected.sort_unstable();
    assert_eq!(keys, expected);
}

#[test]
fn json_report_has_stable_machine_readable_shape() {
    let report = SavingsReport::from_events(&[]);
    let value = serde_json::to_value(report).unwrap();
    assert_eq!(value["event_count"], 0);
    assert_eq!(value["savings_ratio_percent"], serde_json::Value::Null);
    assert_eq!(value["bytes_saved"], serde_json::Value::Null);
    assert_eq!(value["estimated_tokens_saved"], serde_json::Value::Null);
    assert_eq!(value["estimated_usd_saved"], serde_json::Value::Null);
    assert_eq!(value["cost_per_million"], 3.0);
    assert_eq!(value["failed_open_events"], 0);
    assert_eq!(value["ledger_status"], "empty");
}

#[test]
fn json_report_snapshot_covers_filtered_and_empty_states() {
    let matching = event("markitdown", "claude", 80, 20, true);
    let other = event("rtk", "codex", 100, 30, false);
    let filtered_events: Vec<_> = [&matching, &other]
        .into_iter()
        .filter(|observation| {
            matches_filters(
                observation,
                Some("markitdown"),
                Some("claude"),
                None,
                None,
                None,
                None,
            )
        })
        .collect();
    let filtered = SavingsReport::from_events(&filtered_events);
    assert_eq!(
        filtered.render_json().unwrap(),
        r#"{
  "ledger_status": "available",
  "event_count": 1,
  "input_bytes": 80,
  "output_bytes": 20,
  "savings_ratio_percent": 75.0,
  "bytes_saved": null,
  "estimated_tokens_saved": 30,
  "estimated_usd_saved": 0.00009,
  "cost_per_million": 3.0,
  "measured_input_tokens": 40,
  "measured_output_tokens": 10,
  "failed_open_events": 1,
  "rtk_bytes_saved": null,
  "rtk_summary": {
    "status": "not_requested",
    "total_commands": null,
    "estimated_input_tokens": null,
    "estimated_output_tokens": null,
    "estimated_tokens_saved": null,
    "average_savings_percent": null,
    "estimated_usd_saved": null
  }
}"#
    );

    let empty = SavingsReport::from_events(&[]);
    assert_eq!(
        empty.render_json().unwrap(),
        r#"{
  "ledger_status": "empty",
  "event_count": 0,
  "input_bytes": 0,
  "output_bytes": 0,
  "savings_ratio_percent": null,
  "bytes_saved": null,
  "estimated_tokens_saved": null,
  "estimated_usd_saved": null,
  "cost_per_million": 3.0,
  "measured_input_tokens": null,
  "measured_output_tokens": null,
  "failed_open_events": 0,
  "rtk_bytes_saved": null,
  "rtk_summary": {
    "status": "not_requested",
    "total_commands": null,
    "estimated_input_tokens": null,
    "estimated_output_tokens": null,
    "estimated_tokens_saved": null,
    "average_savings_percent": null,
    "estimated_usd_saved": null
  }
}"#
    );

    let error = SavingsReport::from_events(&[]).with_ledger_status(SavingsLedgerStatus::Corrupt);
    assert!(
        error
            .render_json()
            .unwrap()
            .contains("\"ledger_status\": \"corrupt\"")
    );
}

#[test]
fn dollar_savings_calculation_and_custom_pricing_rate() {
    let mut evt = event("markitdown", "claude", 4_000_000, 0, false);
    evt.measured_input_tokens = Some(1_000_000);
    evt.measured_output_tokens = Some(0);
    let report = SavingsReport::from_events(&[&evt]);
    assert_eq!(report.estimated_tokens_saved, Some(1_000_000));
    assert!((report.estimated_usd_saved.unwrap() - 3.0).abs() < 1e-6);

    let opus_report = report.with_cost_per_million(15.0);
    assert_eq!(opus_report.estimated_tokens_saved, Some(1_000_000));
    assert!((opus_report.estimated_usd_saved.unwrap() - 15.0).abs() < 1e-6);
}

#[test]
fn report_ledger_status_serializes_distinct_unavailable_states() {
    for (status, expected) in [
        (SavingsLedgerStatus::Missing, "missing"),
        (SavingsLedgerStatus::Corrupt, "corrupt"),
        (SavingsLedgerStatus::Incompatible, "incompatible"),
        (SavingsLedgerStatus::Unavailable, "unavailable"),
    ] {
        let report = SavingsReport::from_events(&[]).with_ledger_status(status);
        let value = serde_json::to_value(report).unwrap();
        assert_eq!(value["ledger_status"], expected);
    }
}

#[test]
fn empty_report_is_useful_and_never_negative() {
    let report = SavingsReport::from_events(&[]);
    assert_eq!(report.input_bytes, 0);
    assert_eq!(report.output_bytes, 0);
    assert_eq!(report.savings_ratio_percent, None);
    assert_eq!(report.bytes_saved, None);
    assert_eq!(report.measured_input_tokens, None);
    assert_eq!(report.measured_output_tokens, None);
}

#[test]
fn report_preserves_measured_zero_separately_from_unavailable() {
    let unavailable = event("markitdown", "codex", 10, 5, false);
    let mut unavailable = unavailable;
    unavailable.measured_input_tokens = None;
    unavailable.measured_output_tokens = None;
    let mut measured_zero = unavailable.clone();
    measured_zero.measured_input_tokens = Some(0);
    measured_zero.measured_output_tokens = Some(0);

    let no_measurement = SavingsReport::from_events(&[&unavailable]);
    let zero_measurement = SavingsReport::from_events(&[&measured_zero]);
    assert_eq!(no_measurement.measured_input_tokens, None);
    assert_eq!(zero_measurement.measured_input_tokens, Some(0));

    let unavailable_json = serde_json::to_value(no_measurement).unwrap();
    let zero_json = serde_json::to_value(zero_measurement).unwrap();
    assert!(unavailable_json["measured_input_tokens"].is_null());
    assert_eq!(zero_json["measured_input_tokens"], 0);
}

#[test]
fn filters_match_source_client_and_date_range() {
    let event = event("rtk", "codex", 10, 5, false);
    assert!(matches_filters(
        &event,
        Some("rtk"),
        Some("codex"),
        Some("rtk"),
        Some("test"),
        Some("2026-01-01T00:00:00Z"),
        Some("2026-12-31T23:59:59Z")
    ));
    assert!(!matches_filters(
        &event,
        Some("markitdown"),
        None,
        None,
        None,
        None,
        None
    ));
}

#[test]
fn legacy_rewrite_lengths_and_document_sizes_do_not_claim_savings() {
    let rtk = event("rtk", "claude", 1000, 2, false);
    let document = event("markitdown", "claude", 10000, 10, false);
    for events in [vec![&rtk], vec![&document], vec![&rtk, &document]] {
        let report = SavingsReport::from_events(&events);
        assert_eq!(report.bytes_saved, None);
        assert_eq!(report.rtk_bytes_saved, None);
        let json = serde_json::to_value(report).unwrap();
        assert!(json["bytes_saved"].is_null());
        assert!(json["rtk_bytes_saved"].is_null());
    }
    let report = SavingsReport::from_events(&[&rtk]);
    assert_eq!(report.input_bytes, 0);
    assert_eq!(report.output_bytes, 0);
}

#[test]
fn date_filters_accept_recorder_produced_utc_timestamps() {
    let temp = tempfile::TempDir::new().unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(temp.path().join("kedvio"));
    kedvio::metrics::MetricsLedger::set_recording_enabled(
        &paths.metrics,
        &paths.metrics_lock,
        true,
    )
    .unwrap();
    kedvio::commands::metrics::record(
        &paths,
        "markitdown",
        "markitdown",
        "codex",
        "document",
        20,
        10,
        false,
    )
    .unwrap();

    let ledger = kedvio::metrics::MetricsLedger::load(&paths.metrics).unwrap();
    let recorded = &ledger.events[0];
    assert!(recorded.timestamp.contains('T'));
    assert!(matches_filters(
        recorded,
        Some("markitdown"),
        Some("codex"),
        Some("markitdown"),
        Some("document"),
        Some(&recorded.timestamp),
        Some(&recorded.timestamp)
    ));
}

#[test]
fn legacy_configuration_events_remain_filterable_but_do_not_count_as_savings() {
    let temp = tempfile::TempDir::new().unwrap();
    let paths = kedvio::core::paths::KedvioPaths::from_root(temp.path().join("kedvio"));
    kedvio::metrics::MetricsLedger::set_recording_enabled(
        &paths.metrics,
        &paths.metrics_lock,
        true,
    )
    .unwrap();

    // 1. Record schema compaction event
    kedvio::commands::metrics::record(
        &paths,
        "schema_compact",
        "mcp",
        "claude",
        "schema",
        5000,
        2000,
        false,
    )
    .unwrap();

    // 2. Record TOON compaction event
    kedvio::commands::metrics::record(
        &paths,
        "optimizer",
        "bash",
        "claude",
        "toon",
        8000,
        3200,
        false,
    )
    .unwrap();

    let ledger = kedvio::metrics::MetricsLedger::load(&paths.metrics).unwrap();
    assert_eq!(ledger.events.len(), 2);

    let event_refs: Vec<&MetricEvent> = ledger.events.iter().collect();
    let report = SavingsReport::from_events(&event_refs);
    assert_eq!(report.event_count, 1);
    assert_eq!(report.input_bytes, 8000);
    assert_eq!(report.output_bytes, 3200);
    assert_eq!(report.bytes_saved, None);
    assert_eq!(report.estimated_tokens_saved, Some(4800 / 4));
    assert_eq!(report.savings_ratio_percent, Some(60.0));

    // Verify filter matching
    let schema_only: Vec<&MetricEvent> = ledger
        .events
        .iter()
        .filter(|e| matches_filters(e, Some("schema_compact"), None, None, None, None, None))
        .collect();
    assert_eq!(schema_only.len(), 1);
    assert_eq!(schema_only[0].input_bytes, 5000);

    let toon_only: Vec<&MetricEvent> = ledger
        .events
        .iter()
        .filter(|e| matches_filters(e, None, None, None, Some("toon"), None, None))
        .collect();
    assert_eq!(toon_only.len(), 1);
    assert_eq!(toon_only[0].output_bytes, 3200);
}
