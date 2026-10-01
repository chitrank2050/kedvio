//! Integration and headless rendering tests for the interactive terminal dashboard (`kedvio dashboard`).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use tempfile::TempDir;

use kedvio::dashboard::state::DashboardState;
use kedvio::dashboard::ui;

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
    assert!(rendered_text.contains("CONTEXT POWERHOUSE"));
    assert!(rendered_text.contains("TOKENS SAVED"));
    assert!(rendered_text.contains("COST SAVED"));
    assert!(rendered_text.contains("CONTEXT REDUCTION"));
    assert!(rendered_text.contains("OPTIMIZATION EVENTS"));
    assert!(rendered_text.contains("Recent Optimization Activity"));
    assert!(rendered_text.contains("[q / Esc]"));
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

    assert!(rendered_text.contains("Full Optimization Event Ledger"));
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
    assert!(content.contains("Reset all metrics and RTK stats? [y/N]"));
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
