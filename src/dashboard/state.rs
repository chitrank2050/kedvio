//! State management and metrics aggregation for the interactive dashboard.

use std::collections::BTreeMap;
use std::path::Path;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::commands::savings::{
    DEFAULT_COST_PER_MILLION, RtkSummaryStatus, SavingsReport, load_rtk_summary,
};
use crate::core::error::KedvioError;
use crate::metrics::{MetricEvent, MetricsLedger};

/// Per-tool aggregated metrics for display in the dashboard.
#[derive(Debug, Clone, Default)]
pub struct DashboardToolMetrics {
    /// Identifier or name of the tool or optimization source.
    pub name: String,
    /// Total number of operations recorded.
    pub count: usize,
    /// Cumulative input bytes before optimization.
    pub input_bytes: u64,
    /// Cumulative output bytes after optimization.
    pub output_bytes: u64,
    /// Estimated tokens saved by this tool.
    pub tokens_saved: u64,
    /// Reduction percentage (0.0 to 100.0).
    pub reduction_pct: f64,
    /// Number of fail-open operations.
    pub fail_open_count: usize,
}

/// Active data model and view state for the interactive terminal dashboard.
#[derive(Debug)]
pub struct DashboardState {
    /// Separate provider cache snapshots; never refreshed from source logs by the UI.
    #[cfg(unix)]
    pub cache_reports: Vec<crate::commands::cache::ClientReport>,
    /// Aggregated overall context savings report.
    pub report: SavingsReport,
    /// Per-tool aggregated breakdown.
    pub tools: Vec<DashboardToolMetrics>,
    /// Recent raw metric events in reverse chronological order.
    pub recent_events: Vec<MetricEvent>,
    /// Status message displayed in the header or status bar.
    pub status_message: String,
    /// Active navigation tab (0 = Overview, 1 = Tools Breakdown, 2 = Live Activity).
    pub active_tab: usize,
    /// Selected index for table navigation.
    pub selected_index: usize,
    /// Custom pricing per million tokens used for cost calculations.
    pub cost_per_million: f64,
    /// Total ticks or refresh cycles elapsed.
    pub tick_count: u64,
    /// Path to the metrics ledger file.
    pub ledger_path: std::path::PathBuf,
    /// Optional path to the RTK binary for live CLI token compression metrics.
    pub rtk_path: Option<std::path::PathBuf>,
    /// Temporary flash feedback message with its creation timestamp.
    pub flash_message: Option<(String, std::time::Instant)>,
    /// Whether the in-dashboard reset confirmation prompt is active.
    pub confirming_reset: bool,
}

impl DashboardState {
    /// Sets a flash notification message that will be shown in the header.
    pub fn set_flash(&mut self, message: impl Into<String>) {
        self.flash_message = Some((message.into(), std::time::Instant::now()));
    }

    /// Returns the active flash message if it was set within the last 4 seconds.
    #[must_use]
    pub fn flash(&self) -> Option<&str> {
        if let Some((ref msg, instant)) = self.flash_message {
            if instant.elapsed() < std::time::Duration::from_secs(4) {
                return Some(msg);
            }
        }
        None
    }

    /// Wipes all local Kedvio and RTK metrics to zero and reloads state.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the ledger cannot be reset.
    pub fn reset_all(&mut self) -> Result<(), KedvioError> {
        // 1. Reset Kedvio metrics ledger
        MetricsLedger::reset(&self.ledger_path)
            .map_err(|e| KedvioError::Other(format!("failed to reset ledger: {e}")))?;

        // 2. Reset RTK metrics if available
        let _ = std::fs::remove_file("/tmp/rtk-history.db");
        let _ = std::fs::remove_file("/tmp/rtk-history.db-wal");
        let _ = std::fs::remove_file("/tmp/rtk-history.db-shm");
        if let Some(ref rtk_bin) = self.rtk_path {
            if rtk_bin.exists() {
                let _ = std::process::Command::new(rtk_bin)
                    .args(["gain", "--reset", "--yes"])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }

        // 3. Reload state from disk
        self.reload();

        let now = OffsetDateTime::now_utc();
        self.set_flash(format!(
            "[Metrics reset to 0 at {:02}:{:02}:{:02} UTC]",
            now.hour(),
            now.minute(),
            now.second()
        ));

        Ok(())
    }

    /// Creates a new dashboard state loaded from the specified metrics file.
    pub fn new(ledger_path: &Path, cost_per_million: f64) -> Self {
        Self::new_with_rtk(ledger_path, None, cost_per_million)
    }

    /// Creates a new dashboard state loaded from the specified metrics file and optional RTK binary.
    pub fn new_with_rtk(
        ledger_path: &Path,
        rtk_path: Option<std::path::PathBuf>,
        cost_per_million: f64,
    ) -> Self {
        let mut state = Self {
            #[cfg(unix)]
            cache_reports: Vec::new(),
            report: SavingsReport::from_events(&[]),
            tools: Vec::new(),
            recent_events: Vec::new(),
            status_message: "Initializing dashboard...".to_string(),
            active_tab: 0,
            selected_index: 0,
            cost_per_million,
            tick_count: 0,
            ledger_path: ledger_path.to_path_buf(),
            rtk_path,
            flash_message: None,
            confirming_reset: false,
        };
        state.reload();
        state
    }

    /// Creates a sample mock dashboard state for headless testing and verification.
    #[must_use]
    pub fn mock_sample() -> Self {
        let events = vec![
            MetricEvent {
                timestamp: "2026-09-28T08:00:00Z".to_string(),
                client: "claude".to_string(),
                source: "rtk".to_string(),
                tool: Some("rtk".to_string()),
                command_category: Some("cargo".to_string()),
                input_bytes: 40_000,
                output_bytes: 8_000,
                measured_input_tokens: Some(10_000),
                measured_output_tokens: Some(2_000),
                failed_open: false,
            },
            MetricEvent {
                timestamp: "2026-09-28T08:05:00Z".to_string(),
                client: "opencode".to_string(),
                source: "schema-minifier".to_string(),
                tool: Some("mcp-schema".to_string()),
                command_category: None,
                input_bytes: 25_000,
                output_bytes: 11_000,
                measured_input_tokens: Some(6_250),
                measured_output_tokens: Some(2_750),
                failed_open: false,
            },
            MetricEvent {
                timestamp: "2026-09-28T08:10:00Z".to_string(),
                client: "codex".to_string(),
                source: "toon-compact".to_string(),
                tool: Some("toon".to_string()),
                command_category: None,
                input_bytes: 18_000,
                output_bytes: 5_400,
                measured_input_tokens: Some(4_500),
                measured_output_tokens: Some(1_350),
                failed_open: false,
            },
        ];

        let event_refs: Vec<&MetricEvent> = events.iter().collect();
        let report =
            SavingsReport::from_events(&event_refs).with_cost_per_million(DEFAULT_COST_PER_MILLION);

        let tools = aggregate_tools(&events);

        Self {
            #[cfg(unix)]
            cache_reports: Vec::new(),
            report,
            tools,
            recent_events: events,
            status_message: "Mock Telemetry Loaded".to_string(),
            active_tab: 0,
            selected_index: 0,
            cost_per_million: DEFAULT_COST_PER_MILLION,
            tick_count: 1,
            ledger_path: std::path::PathBuf::from("/mock/metrics.jsonl"),
            rtk_path: None,
            flash_message: None,
            confirming_reset: false,
        }
    }

    /// Reloads metrics data from disk and refreshes aggregate calculations.
    pub fn reload(&mut self) {
        self.tick_count = self.tick_count.wrapping_add(1);
        #[cfg(unix)]
        if let Some(root) = self.ledger_path.parent() {
            let paths = crate::core::paths::KedvioPaths::from_root(root.to_path_buf());
            self.cache_reports = crate::commands::cache::load(&paths, None, None).clients;
        }

        let rtk_summary = if let Some(ref rtk_bin) = self.rtk_path {
            load_rtk_summary(rtk_bin)
        } else {
            crate::commands::savings::RtkSummary::default()
        };

        let rtk_events: Vec<MetricEvent> = if self.rtk_path.is_some() {
            crate::commands::savings::load_recent_rtk_commands(50)
                .into_iter()
                .map(MetricEvent::from)
                .collect()
        } else {
            Vec::new()
        };

        match MetricsLedger::load_snapshot(&self.ledger_path) {
            Ok(ledger) if ledger.events.is_empty() && !self.ledger_path.exists() => {
                self.report = SavingsReport::from_events(&[])
                    .with_rtk_summary(rtk_summary)
                    .with_cost_per_million(self.cost_per_million);
                self.tools.clear();

                let mut recent = rtk_events;
                recent.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
                recent.retain(|e| e.input_bytes > e.output_bytes || e.failed_open);
                if recent.len() > 50 {
                    recent.truncate(50);
                }
                self.recent_events = recent;

                if self.report.rtk_summary.status == RtkSummaryStatus::Available {
                    let cmds = self.report.rtk_summary.total_commands.unwrap_or(0);
                    self.status_message = format!("Active (RTK Telemetry: {cmds} commands)");
                    self.tools = vec![DashboardToolMetrics {
                        name: "rtk (CLI compression)".to_string(),
                        count: cmds as usize,
                        input_bytes: self.report.rtk_summary.estimated_input_tokens.unwrap_or(0)
                            * 4,
                        output_bytes: self.report.rtk_summary.estimated_output_tokens.unwrap_or(0)
                            * 4,
                        tokens_saved: self.report.rtk_summary.estimated_tokens_saved.unwrap_or(0),
                        reduction_pct: self
                            .report
                            .rtk_summary
                            .average_savings_percent
                            .unwrap_or(0.0),
                        fail_open_count: 0,
                    }];
                } else {
                    self.status_message = "No metrics ledger found (recording opt-in)".to_string();
                }
            }
            Ok(mut ledger) => {
                ledger
                    .events
                    .retain(|event| event.source != "schema_compact");
                let event_refs: Vec<&MetricEvent> = ledger.events.iter().collect();
                self.report = SavingsReport::from_events(&event_refs)
                    .with_rtk_summary(rtk_summary)
                    .with_cost_per_million(self.cost_per_million);
                self.tools = aggregate_tools(&ledger.events);

                if self.report.rtk_summary.status == RtkSummaryStatus::Available {
                    let cmds = self.report.rtk_summary.total_commands.unwrap_or(0);
                    self.tools.push(DashboardToolMetrics {
                        name: "rtk (CLI compression)".to_string(),
                        count: cmds as usize,
                        input_bytes: self.report.rtk_summary.estimated_input_tokens.unwrap_or(0)
                            * 4,
                        output_bytes: self.report.rtk_summary.estimated_output_tokens.unwrap_or(0)
                            * 4,
                        tokens_saved: self.report.rtk_summary.estimated_tokens_saved.unwrap_or(0),
                        reduction_pct: self
                            .report
                            .rtk_summary
                            .average_savings_percent
                            .unwrap_or(0.0),
                        fail_open_count: 0,
                    });
                    self.tools
                        .sort_by_key(|a| std::cmp::Reverse(a.tokens_saved));
                }

                // Merge Kedvio ledger events and RTK command events, sorted reverse chronologically
                let mut all_events = ledger.events.clone();
                all_events.extend(rtk_events);
                all_events.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
                all_events.retain(|e| e.input_bytes > e.output_bytes || e.failed_open);
                if all_events.len() > 50 {
                    all_events.truncate(50);
                }
                self.recent_events = all_events;

                let now_str = OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .unwrap_or_else(|_| "now".to_string());
                let total_event_count = ledger.events.len()
                    + self.report.rtk_summary.total_commands.unwrap_or(0) as usize;
                self.status_message = format!("Updated: {now_str} (Events: {total_event_count})");
            }
            Err(e) => {
                self.status_message = format!("Ledger read error: {e}");
            }
        }
    }

    /// Selects the next navigation tab.
    pub fn next_tab(&mut self) {
        self.active_tab = (self.active_tab + 1) % 3;
        self.selected_index = 0;
    }

    /// Selects the previous navigation tab.
    pub fn prev_tab(&mut self) {
        if self.active_tab == 0 {
            self.active_tab = 2;
        } else {
            self.active_tab -= 1;
        }
        self.selected_index = 0;
    }

    /// Advances table row selection downwards.
    pub fn next_row(&mut self) {
        let max_len = match self.active_tab {
            1 => self.tools.len(),
            2 => self.recent_events.len(),
            _ => 0,
        };
        if max_len > 0 {
            self.selected_index = (self.selected_index + 1) % max_len;
        }
    }

    /// Moves table row selection upwards.
    pub fn prev_row(&mut self) {
        let max_len = match self.active_tab {
            1 => self.tools.len(),
            2 => self.recent_events.len(),
            _ => 0,
        };
        if max_len > 0 {
            if self.selected_index == 0 {
                self.selected_index = max_len - 1;
            } else {
                self.selected_index -= 1;
            }
        }
    }
}

/// Aggregates a list of metric events by tool identifier.
fn aggregate_tools(events: &[MetricEvent]) -> Vec<DashboardToolMetrics> {
    let mut map: BTreeMap<String, DashboardToolMetrics> = BTreeMap::new();

    for event in events {
        let name = event.tool.clone().unwrap_or_else(|| event.source.clone());

        let entry = map
            .entry(name.clone())
            .or_insert_with(|| DashboardToolMetrics {
                name,
                count: 0,
                input_bytes: 0,
                output_bytes: 0,
                tokens_saved: 0,
                reduction_pct: 0.0,
                fail_open_count: 0,
            });

        entry.count += 1;
        entry.input_bytes = entry.input_bytes.saturating_add(event.input_bytes);
        entry.output_bytes = entry.output_bytes.saturating_add(event.output_bytes);
        if event.failed_open {
            entry.fail_open_count += 1;
        }

        let event_tokens = match (event.measured_input_tokens, event.measured_output_tokens) {
            (Some(in_tok), Some(out_tok)) if in_tok >= out_tok => in_tok - out_tok,
            _ if event.input_bytes > event.output_bytes => {
                (event.input_bytes - event.output_bytes) / 4
            }
            _ => 0,
        };
        entry.tokens_saved = entry.tokens_saved.saturating_add(event_tokens);
    }

    let mut result: Vec<DashboardToolMetrics> = map
        .into_values()
        .map(|mut m| {
            if m.input_bytes > 0 {
                let saved = m.input_bytes.saturating_sub(m.output_bytes);
                m.reduction_pct = (saved as f64 * 100.0) / m.input_bytes as f64;
            }
            m
        })
        .collect();

    // Sort by tokens saved descending
    result.sort_by_key(|a| std::cmp::Reverse(a.tokens_saved));
    result
}
