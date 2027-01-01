//! Integration and headless rendering tests for the interactive terminal dashboard (`kedvio dashboard`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;

use kedvio::dashboard::state::DashboardState;
use kedvio::dashboard::ui;

#[test]
fn dashboard_refresh_preserves_legacy_ledger_contents() {
    let temp = TempDir::new().unwrap();
    let legacy = temp.path().join("metrics.json");
    let ledger = kedvio::metrics::MetricsLedger {
        events: DashboardState::mock_sample().recent_events,
        ..Default::default()
    };
    let original = serde_json::to_vec(&ledger).unwrap();
    std::fs::write(&legacy, &original).unwrap();
    let jsonl = temp.path().join("metrics.jsonl");
    let mut state = DashboardState::new(&jsonl, 3.0);
    state.reload();
    assert_eq!(state.report.event_count, ledger.events.len());
    assert_eq!(std::fs::read(&legacy).unwrap(), original);
    assert!(!jsonl.exists());
}

#[test]
fn test_dashboard_state_mock_and_metrics_calculation() {
    let state = DashboardState::mock_sample();

    assert_eq!(state.active_tab, 0);
    assert_eq!(state.recent_events.len(), 3);
    assert_eq!(state.tools.len(), 3);

    // Verify top stat calculations
    let tokens_saved = state.report.estimated_tokens_saved.unwrap();
    assert!(tokens_saved > 0);

    let usd_saved = state.report.estimated_usd_saved.unwrap();
    assert!(usd_saved > 0.0);

    let ratio_pct = state.report.savings_ratio_percent.unwrap();
    assert!(ratio_pct > 0.0);

    // Verify tool breakdown ordering (sorted by tokens saved descending)
    assert!(state.tools[0].tokens_saved >= state.tools[1].tokens_saved);
    assert!(state.tools[1].tokens_saved >= state.tools[2].tokens_saved);
}

#[test]
fn test_dashboard_navigation_transitions() {
    let mut state = DashboardState::mock_sample();
    assert_eq!(state.active_tab, 0);

    state.next_tab();
    assert_eq!(state.active_tab, 1);

    state.next_tab();
    assert_eq!(state.active_tab, 2);

    state.next_tab();
    assert_eq!(state.active_tab, 0);

    state.prev_tab();
    assert_eq!(state.active_tab, 2);

    // Test row navigation within tab 1 (3 tools)
    state.active_tab = 1;
    assert_eq!(state.selected_index, 0);

    state.next_row();
    assert_eq!(state.selected_index, 1);

    state.next_row();
    assert_eq!(state.selected_index, 2);

    state.next_row();
    assert_eq!(state.selected_index, 0);

    state.prev_row();
    assert_eq!(state.selected_index, 2);
}

#[test]
fn test_dashboard_headless_render_overview_tab() {
    let backend = TestBackend::new(120, 35);
    let mut terminal = Terminal::new(backend).unwrap();

    let state = DashboardState::mock_sample();
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();

    let buffer = terminal.backend().buffer();
    let rendered_text: String = buffer.content().iter().map(|c| c.symbol()).collect();

    assert!(rendered_text.contains("KEDVIO"));
    assert!(rendered_text.contains("Context dashboard"));
    assert!(rendered_text.contains("TOKENS SAVED"));
    assert!(rendered_text.contains("AT LIST PRICE"));
    assert!(rendered_text.contains("CONTEXT REDUCTION"));
    assert!(rendered_text.contains("OPTIMIZATION EVENTS"));
    assert!(rendered_text.contains("Recent Recorded Activity"));
    assert!(rendered_text.contains("[q / Esc]"));
}

#[test]
fn dashboard_renders_unknown_estimates_without_turning_them_into_zero() {
    let backend = TestBackend::new(120, 35);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut state = DashboardState::mock_sample();
    state.report.estimated_tokens_saved = None;
    state.report.estimated_usd_saved = None;
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .skip(6 * 120)
        .take(5 * 120)
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.matches("unavailable").count() >= 2);
    assert!(!text.contains("$0.00"));

    state.report.estimated_tokens_saved = Some(0);
    state.report.estimated_usd_saved = Some(0.0);
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .skip(6 * 120)
        .take(5 * 120)
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.contains("$0.00"));
    assert!(!text.contains("unavailable"));
}

#[test]
fn test_dashboard_headless_render_tools_tab() {
    let backend = TestBackend::new(120, 35);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut state = DashboardState::mock_sample();
    state.active_tab = 1;

    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();

    let buffer = terminal.backend().buffer();
    let rendered_text: String = buffer.content().iter().map(|c| c.symbol()).collect();

    assert!(rendered_text.contains("Per-Tool Context Optimization Telemetry"));
    assert!(rendered_text.contains("Tool / Engine"));
    assert!(rendered_text.contains("Calls"));
    assert!(rendered_text.contains("Reduction %"));
    assert!(rendered_text.contains("Est. Tokens Saved"));
    assert!(rendered_text.contains("rtk"));
    assert!(rendered_text.contains("mcp-schema"));
    assert!(rendered_text.contains("toon"));
}

#[test]
fn test_dashboard_headless_render_activity_tab() {
    let backend = TestBackend::new(130, 35);
    let mut terminal = Terminal::new(backend).unwrap();

    let mut state = DashboardState::mock_sample();
    state.active_tab = 2;

    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();

    let buffer = terminal.backend().buffer();
    let rendered_text: String = buffer.content().iter().map(|c| c.symbol()).collect();

    assert!(rendered_text.contains("Recent Recorded Events"));
    assert!(rendered_text.contains("Timestamp (UTC)"));
    assert!(rendered_text.contains("Client"));
    assert!(rendered_text.contains("Source"));
    assert!(rendered_text.contains("schema-minifier"));
    assert!(rendered_text.contains("toon-compact"));
}

#[test]
fn test_dashboard_empty_ledger_state_graceful_render() {
    let temp = TempDir::new().unwrap();
    let missing_ledger = temp.path().join("missing-metrics.jsonl");

    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();

    let state = DashboardState::new(&missing_ledger, 3.0);
    assert_eq!(state.recent_events.len(), 0);
    assert_eq!(state.tools.len(), 0);

    // Drawing empty state must succeed without panicking
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();

    let buffer = terminal.backend().buffer();
    let rendered_text: String = buffer.content().iter().map(|c| c.symbol()).collect();
    assert!(rendered_text.contains("No metrics ledger found"));
}

#[test]
fn test_dashboard_flash_message_and_reset_state() {
    let mut state = DashboardState::mock_sample();
    assert_eq!(state.flash(), None);
    assert!(!state.confirming_reset);

    // Test flash message
    state.set_flash("[Refreshed at 21:35:10 UTC]");
    assert_eq!(state.flash(), Some("[Refreshed at 21:35:10 UTC]"));

    // Test reset confirmation toggle
    state.confirming_reset = true;
    assert!(state.confirming_reset);

    // Test headless rendering with confirmation modal
    let backend = TestBackend::new(100, 30);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal
        .draw(|frame| {
            ui::draw(frame, &state);
        })
        .unwrap();

    let buffer = terminal.backend().buffer();
    let content = format!("{:?}", buffer);
    assert!(content.contains("Confirm Metrics Reset"));
    assert!(content.contains("Reset Kedvio metrics only? [y/N]"));
    assert!(content.contains("MCP call history"));
    assert!(content.contains("Refreshed at 21:35:10 UTC"));
}

#[test]
fn test_dashboard_reset_all_execution() {
    let temp_dir = TempDir::new().unwrap();
    let ledger_path = temp_dir.path().join("metrics.jsonl");

    // Write a dummy event to the ledger
    std::fs::write(&ledger_path, "{\"timestamp\":\"2026-10-01T00:00:00Z\",\"client\":\"claude\",\"source\":\"rtk\",\"input_bytes\":1000,\"output_bytes\":200,\"failed_open\":false}\n").unwrap();
    assert!(ledger_path.exists());

    let mut state = DashboardState::new_with_rtk(&ledger_path, None, 3.0);
    assert_eq!(state.recent_events.len(), 1);

    // Run in-dashboard reset
    state.reset_all().unwrap();
    assert_eq!(state.recent_events.len(), 0);
    assert!(state.flash().unwrap().contains("Metrics reset to 0"));
}

#[test]
#[cfg(unix)]
fn cache_gauges_read_snapshots_without_scanning_sources() {
    use kedvio::{
        core::paths::KedvioPaths,
        metrics::transcripts::{self, Client, History},
    };
    let tmp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(tmp.path().join("state"));
    let logs = tmp.path().join("invented");
    std::fs::create_dir(&logs).unwrap();
    std::fs::write(logs.join("a.jsonl"), r#"{"type":"assistant","version":"2.1.285","message":{"id":"dashboard-private","stop_reason":"end_turn","usage":{"input_tokens":100,"cache_read_input_tokens":60,"cache_creation_input_tokens":20,"output_tokens":10}}}
"#).unwrap();
    transcripts::enable_for(&paths, &logs, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &logs, Client::Claude).unwrap();
    let snapshot = paths.root.join("transcripts-claude/snapshot.json");
    let before = std::fs::read(&snapshot).unwrap();
    std::fs::remove_dir_all(&logs).unwrap();
    let mut state = DashboardState::new(&paths.metrics, 3.0);
    state.reload();
    assert_eq!(std::fs::read(snapshot).unwrap(), before);
    assert_eq!(state.cache_reports.len(), 2);
    assert_eq!(state.cache_reports[1].share_label(), "33.3%");
    assert_eq!(state.cache_reports[0].status, "not_enabled");
    let backend = TestBackend::new(140, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("Claude prompt cache"));
    assert!(text.contains("33.3% best effort"));
    assert!(text.contains("USD unavailable"));
    assert!(!text.contains("dashboard-private"));
}

#[test]
fn dashboard_activity_keeps_selected_row_visible_in_short_view() {
    let mut state = DashboardState::mock_sample();
    state.active_tab = 2;
    let template = state.recent_events[0].clone();
    state.recent_events = (0..20)
        .map(|index| {
            let mut event = template.clone();
            event.tool = Some(format!("event-{index:02}"));
            event
        })
        .collect();
    state.selected_index = 19;

    let mut terminal = Terminal::new(TestBackend::new(130, 16)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.contains("event-19"));
    assert!(!text.contains("event-00"));
}

#[test]
fn dashboard_shows_recorded_outline_even_without_savings() {
    let temp = TempDir::new().unwrap();
    let ledger_path = temp.path().join("metrics.jsonl");
    let lock = temp.path().join("metrics.lock");
    let mut event = DashboardState::mock_sample().recent_events.remove(0);
    event.source = "outline".into();
    event.output_bytes = event.input_bytes + 10;
    kedvio::metrics::MetricsLedger::set_recording_enabled(&ledger_path, &lock, true).unwrap();
    kedvio::metrics::MetricsLedger::record_if_enabled(&ledger_path, &lock, event).unwrap();

    let state = DashboardState::new(&ledger_path, 3.0);
    assert_eq!(state.recent_events.len(), 1);
    assert_eq!(state.recent_events[0].source, "outline");
}

#[test]
fn dashboard_combines_byte_savings_and_orders_fractional_seconds() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("metrics.jsonl");
    let mut event = DashboardState::mock_sample().recent_events.remove(1);
    event.input_bytes = 5;
    event.output_bytes = 2;
    event.measured_input_tokens = None;
    event.measured_output_tokens = None;
    let mut later = event.clone();
    later.timestamp = "2026-09-28T08:05:00.5Z".into();
    kedvio::metrics::MetricsLedger {
        events: vec![event, later.clone()],
        ..Default::default()
    }
    .save(&path)
    .unwrap();
    let mut state = DashboardState::new(&path, 3.0);
    state.reload();
    assert_eq!(state.recent_events[0].timestamp, later.timestamp);
    assert_eq!(state.tools[0].tokens_saved, 1);
    assert_eq!(state.report.estimated_tokens_saved, Some(1));

    // Measured and unmeasured events of one tool both count.
    let mut measured = later.clone();
    measured.measured_input_tokens = Some(150);
    measured.measured_output_tokens = Some(50);
    later.input_bytes = 4_000;
    kedvio::metrics::MetricsLedger {
        events: vec![measured, later],
        ..Default::default()
    }
    .save(&path)
    .unwrap();
    state.reload();
    assert_eq!(state.tools[0].tokens_saved, 1_099);
    assert_eq!(state.report.estimated_tokens_saved, Some(1_099));
}

/// One event measured in tokens (50 of 100 saved) and one only in bytes (200 of 400).
#[test]
fn token_gauge_counts_the_input_of_every_event() {
    let temp = TempDir::new().unwrap();
    let ledger = temp.path().join("metrics.jsonl");
    std::fs::write(
        &ledger,
        r#"{"timestamp":"2026-10-01T00:00:00Z","client":"claude","source":"optimizer","input_bytes":400,"output_bytes":200,"measured_input_tokens":100,"measured_output_tokens":50,"failed_open":false}
{"timestamp":"2026-10-01T00:00:01Z","client":"claude","source":"optimizer","input_bytes":400,"output_bytes":200,"failed_open":false}
"#,
    )
    .unwrap();
    let state = DashboardState::new_with_rtk(&ledger, None, 3.0);
    assert_eq!(state.report.event_count, 2);
    let mut terminal = Terminal::new(TestBackend::new(140, 40)).unwrap();
    terminal.draw(|frame| ui::draw(frame, &state)).unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("50.0% context saved"), "{text}");
}
