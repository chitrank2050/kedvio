//! Rendering engine and visual components for the Kedvio terminal dashboard.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Clear, Gauge, Paragraph, Row, Table, Tabs,
};

use super::state::DashboardState;

// High-aesthetic color palette for terminal truecolor displays
const COLOR_CYAN: Color = Color::Rgb(56, 189, 248); // #38bdf8 Sky Cyan
const COLOR_PURPLE: Color = Color::Rgb(168, 85, 247); // #a855f7 Neon Purple
const COLOR_EMERALD: Color = Color::Rgb(52, 211, 153); // #34d399 Emerald
const COLOR_AMBER: Color = Color::Rgb(251, 191, 36); // #fbbf24 Warm Gold
const COLOR_TEXT: Color = Color::Rgb(243, 244, 246); // Off-white
const COLOR_MUTED: Color = Color::Rgb(156, 163, 175); // Cool grey
const COLOR_BORDER: Color = Color::Rgb(75, 85, 99); // Dark border
const COLOR_BORDER_ACTIVE: Color = Color::Rgb(56, 189, 248);

/// Renders the complete dashboard interface for the current frame.
pub fn draw(frame: &mut Frame, state: &DashboardState) {
    let size = frame.area();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header banner
            Constraint::Length(3), // Navigation tabs
            Constraint::Min(12),   // Main content view
            Constraint::Length(1), // Footer status / shortcuts
        ])
        .split(size);

    render_header(frame, chunks[0], state);
    render_tabs(frame, chunks[1], state);

    match state.active_tab {
        0 => render_overview_tab(frame, chunks[2], state),
        1 => render_tools_tab(frame, chunks[2], state),
        _ => render_activity_tab(frame, chunks[2], state),
    }

    render_footer(frame, chunks[3], state);

    if state.confirming_reset {
        render_reset_modal(frame, size);
    }
}

/// Renders the top brand header.
fn render_header(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let header_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_BORDER));

    let title_line = Line::from(vec![
        Span::styled(
            "⚡ KEDVIO ",
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "CONTEXT POWERHOUSE",
            Style::default().fg(COLOR_TEXT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " │ Zero-Daemon • Offline Privacy",
            Style::default().fg(COLOR_MUTED),
        ),
    ]);

    let mut right_spans = Vec::new();
    if let Some(flash) = state.flash() {
        right_spans.push(Span::styled(
            format!("{flash}  "),
            Style::default()
                .fg(Color::Rgb(250, 204, 21))
                .add_modifier(Modifier::BOLD),
        ));
    }
    right_spans.push(Span::styled("Status: ", Style::default().fg(COLOR_MUTED)));
    right_spans.push(Span::styled(
        &state.status_message,
        Style::default()
            .fg(COLOR_EMERALD)
            .add_modifier(Modifier::BOLD),
    ));

    let right_status = Line::from(right_spans);

    let paragraph = Paragraph::new(title_line)
        .block(header_block)
        .alignment(Alignment::Left);

    frame.render_widget(paragraph, area);

    // Overlay right-aligned status
    let right_width = 80.min(area.width.saturating_sub(38));
    if right_width > 15 {
        let right_area = Rect {
            x: area.x + area.width.saturating_sub(right_width + 2),
            y: area.y + 1,
            width: right_width,
            height: 1,
        };
        let right_p = Paragraph::new(right_status).alignment(Alignment::Right);
        frame.render_widget(right_p, right_area);
    }
}

/// Renders top navigation tabs.
fn render_tabs(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let tab_titles = vec![
        "  1. Overview  ",
        "  2. Tools Breakdown  ",
        "  3. Live Activity Stream  ",
    ];

    let tabs = Tabs::new(tab_titles)
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(COLOR_BORDER)),
        )
        .select(state.active_tab)
        .style(Style::default().fg(COLOR_MUTED))
        .highlight_style(
            Style::default()
                .fg(COLOR_CYAN)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        )
        .divider("│");

    frame.render_widget(tabs, area);
}

/// Renders Tab 0: Overview (Summary Cards, Gauges, Recent Highlights).
fn render_overview_tab(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // 4 Stat Cards
            Constraint::Length(8), // Gauges & Summary
            Constraint::Length(4), // Provider prompt-cache snapshots
            Constraint::Min(6),    // Recent Activity Table
        ])
        .split(area);

    render_stat_cards(frame, rows[0], state);
    render_gauges_row(frame, rows[1], state);
    #[cfg(unix)]
    render_cache_gauges(frame, rows[2], state);
    render_recent_table(frame, rows[3], state);
}

/// Renders 4 high-level stat cards across the top.
fn render_stat_cards(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(area);

    let tokens_saved = [
        state.report.estimated_tokens_saved,
        state.report.rtk_summary.estimated_tokens_saved,
    ]
    .into_iter()
    .flatten()
    .reduce(u64::saturating_add);
    let usd_saved = [
        state.report.estimated_usd_saved,
        state.report.rtk_summary.estimated_usd_saved,
    ]
    .into_iter()
    .flatten()
    .reduce(|local, rtk| local + rtk);
    let rtk_only = state.report.estimated_tokens_saved.is_none()
        && state.report.rtk_summary.estimated_tokens_saved.is_some();
    let in_bytes =
        state.report.input_bytes + state.report.rtk_summary.estimated_input_tokens.unwrap_or(0) * 4;
    let out_bytes = state.report.output_bytes
        + state
            .report
            .rtk_summary
            .estimated_output_tokens
            .unwrap_or(0)
            * 4;
    let ratio_pct = if in_bytes > 0 {
        ((in_bytes.saturating_sub(out_bytes)) as f64 * 100.0) / in_bytes as f64
    } else {
        0.0
    };
    let event_count =
        state.report.event_count + state.report.rtk_summary.total_commands.unwrap_or(0) as usize;

    render_single_card(
        frame,
        cols[0],
        "EST. TOKENS SAVED",
        &tokens_saved.map_or_else(|| "unavailable".into(), format_number),
        if rtk_only {
            "RTK estimate only"
        } else {
            "estimated tokens"
        },
        COLOR_CYAN,
    );

    render_single_card(
        frame,
        cols[1],
        "EST. COST SAVED",
        &usd_saved.map_or_else(|| "unavailable".into(), |value| format!("${value:.2}")),
        &format!(
            "{} @ ${:.2}/1M",
            if rtk_only { "RTK" } else { "estimate" },
            state.cost_per_million
        ),
        COLOR_EMERALD,
    );
    render_single_card(
        frame,
        cols[2],
        "CONTEXT REDUCTION",
        &format!("{ratio_pct:.1}%"),
        &format!(
            "{} in → {} out",
            format_bytes(in_bytes),
            format_bytes(out_bytes)
        ),
        COLOR_PURPLE,
    );

    render_single_card(
        frame,
        cols[3],
        "OPTIMIZATION EVENTS",
        &format!("{event_count}"),
        &format!("{} fail-open", state.report.failed_open_events),
        COLOR_AMBER,
    );
}

/// Helper to render an individual styled stat card.
fn render_single_card(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    value: &str,
    subtext: &str,
    accent: Color,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_BORDER))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(COLOR_MUTED),
        ));

    let content = vec![
        Line::from(Span::styled(
            value,
            Style::default().fg(accent).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(subtext, Style::default().fg(COLOR_MUTED))),
    ];

    let p = Paragraph::new(content)
        .block(block)
        .alignment(Alignment::Center);

    frame.render_widget(p, area);
}

/// Renders the middle row with visual progress gauges.
fn render_gauges_row(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    // Left: Context Reduction Gauge (weighted average across all engines)
    let gauge_in =
        state.report.input_bytes + state.report.rtk_summary.estimated_input_tokens.unwrap_or(0) * 4;
    let gauge_out = state.report.output_bytes
        + state
            .report
            .rtk_summary
            .estimated_output_tokens
            .unwrap_or(0)
            * 4;
    let ratio = if gauge_in > 0 {
        ((gauge_in.saturating_sub(gauge_out)) as f64 * 100.0 / gauge_in as f64).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let ratio_gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(COLOR_BORDER))
                .title(" Context Reduction Ratio "),
        )
        .gauge_style(Style::default().fg(COLOR_PURPLE).bg(Color::Rgb(31, 41, 55)))
        .percent(ratio.round() as u16)
        .label(format!("{ratio:.1}% reduction"));

    frame.render_widget(ratio_gauge, cols[0]);

    // Right: Token Economy Efficiency Gauge
    let tokens_saved = state.report.estimated_tokens_saved.unwrap_or(0)
        + state.report.rtk_summary.estimated_tokens_saved.unwrap_or(0);
    let in_tokens = state
        .report
        .rtk_summary
        .estimated_input_tokens
        .or(state.report.measured_input_tokens)
        .unwrap_or(tokens_saved.saturating_mul(2));
    let token_ratio = if in_tokens > 0 {
        ((tokens_saved as f64 * 100.0) / in_tokens as f64).clamp(0.0, 100.0)
    } else {
        ratio
    };

    let token_gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(COLOR_BORDER))
                .title(" Prompt Token Economy "),
        )
        .gauge_style(Style::default().fg(COLOR_CYAN).bg(Color::Rgb(31, 41, 55)))
        .percent(token_ratio.round() as u16)
        .label(format!("{token_ratio:.1}% context saved"));

    frame.render_widget(token_gauge, cols[1]);
}

/// Displays client-separated covered token shares without source scans or inferred prices.
#[cfg(unix)]
fn render_cache_gauges(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let columns =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(area);
    if state.cache_reports.is_empty() {
        frame.render_widget(
            Paragraph::new("Prompt cache: unavailable (no snapshots)"),
            area,
        );
        return;
    }
    for (report, column) in state.cache_reports.iter().zip(columns.iter()) {
        let rows = Layout::vertical([Constraint::Length(3), Constraint::Length(1)]).split(*column);
        let label = match report.cache_read_share_percent {
            Some(_) => format!("{} best effort", report.share_label()),
            None => "unavailable".into(),
        };
        let ratio = report
            .cache_read_share_percent
            .unwrap_or(0.0)
            .clamp(0.0, 100.0)
            / 100.0;
        let gauge = Gauge::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(format!(
                        " {:?} prompt cache ({}) ",
                        report.client, report.status
                    )),
            )
            .gauge_style(Style::default().fg(COLOR_EMERALD))
            .ratio(ratio)
            .label(label);
        frame.render_widget(gauge, rows[0]);
        let status = match &report.observations {
            Some(observations) => {
                let c = &observations.coverage;
                let flags = [
                    c.rejected,
                    c.unsupported,
                    c.oversized,
                    c.partial,
                    c.uncertain,
                    c.skipped,
                    observations.conflicts as u64,
                ]
                .into_iter()
                .fold(0_u64, u64::saturating_add);
                format!(
                    "Snapshot; flags:{flags} backlog:{}; USD unavailable",
                    c.backlog
                )
            }
            None => "Snapshot unavailable; USD unavailable".into(),
        };
        frame.render_widget(
            Paragraph::new(status).style(Style::default().fg(COLOR_MUTED)),
            rows[1],
        );
    }
}

/// Renders recent optimization events table on the overview tab.
fn render_recent_table(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_BORDER))
        .title(" Recent Optimization Activity ");

    let header_cells = [
        "Time (UTC)",
        "Client",
        "Tool / Source",
        "In",
        "Out",
        "Saved",
        "Status",
    ]
    .into_iter()
    .map(|h| {
        Cell::from(Span::styled(
            h,
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ))
    });
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    let mut all_rows: Vec<Row> = Vec::new();

    for event in state.recent_events.iter().take(8) {
        let time_raw = event
            .timestamp
            .split('T')
            .nth(1)
            .unwrap_or(&event.timestamp)
            .trim_end_matches('Z');
        let time_clean = time_raw.split('+').next().unwrap_or(time_raw);
        let time_part = if time_clean.len() > 12 {
            &time_clean[..12]
        } else {
            time_clean
        };

        let tool_name = event.tool.as_deref().unwrap_or(&event.source);

        let saved_bytes = event.input_bytes.saturating_sub(event.output_bytes);
        let status_span = if event.failed_open {
            Span::styled("FAIL-OPEN", Style::default().fg(COLOR_AMBER))
        } else {
            Span::styled("ACTIVE", Style::default().fg(COLOR_EMERALD))
        };

        all_rows.push(Row::new(vec![
            Cell::from(time_part.to_string()),
            Cell::from(event.client.clone()),
            Cell::from(tool_name.to_string()),
            Cell::from(format_bytes(event.input_bytes)),
            Cell::from(format_bytes(event.output_bytes)),
            Cell::from(Span::styled(
                format_bytes(saved_bytes),
                Style::default().fg(COLOR_PURPLE),
            )),
            Cell::from(status_span),
        ]));
    }

    let widths = [
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(20),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(12),
    ];

    let table = Table::new(all_rows, widths).header(header).block(block);

    frame.render_widget(table, area);
}

/// Renders Tab 1: Detailed Tools Breakdown.
fn render_tools_tab(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_BORDER_ACTIVE))
        .title(" Per-Tool Context Optimization Telemetry ");

    let header_cells = [
        "Tool / Engine",
        "Calls",
        "Input Data",
        "Output Data",
        "Reduction %",
        "Est. Tokens Saved",
        "Fail-Open",
    ]
    .into_iter()
    .map(|h| {
        Cell::from(Span::styled(
            h,
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ))
    });
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    let rows = state.tools.iter().enumerate().map(|(idx, tool)| {
        let is_selected = idx == state.selected_index;
        let base_style = if is_selected {
            Style::default().bg(Color::Rgb(31, 41, 55)).fg(COLOR_TEXT)
        } else {
            Style::default().fg(COLOR_TEXT)
        };

        Row::new(vec![
            Cell::from(Span::styled(
                tool.name.clone(),
                Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
            )),
            Cell::from(tool.count.to_string()),
            Cell::from(format_bytes(tool.input_bytes)),
            Cell::from(format_bytes(tool.output_bytes)),
            Cell::from(Span::styled(
                format!("{:.1}%", tool.reduction_pct),
                Style::default()
                    .fg(COLOR_PURPLE)
                    .add_modifier(Modifier::BOLD),
            )),
            Cell::from(Span::styled(
                format!("{:.0}", tool.tokens_saved),
                Style::default().fg(COLOR_EMERALD),
            )),
            Cell::from(tool.fail_open_count.to_string()),
        ])
        .style(base_style)
    });

    let widths = [
        Constraint::Length(22),
        Constraint::Length(10),
        Constraint::Length(14),
        Constraint::Length(14),
        Constraint::Length(14),
        Constraint::Length(20),
        Constraint::Length(12),
    ];

    let table = Table::new(rows, widths).header(header).block(block);

    frame.render_widget(table, area);
}

/// Renders Tab 2: Full Live Activity Stream.
fn render_activity_tab(frame: &mut Frame, area: Rect, state: &DashboardState) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(COLOR_BORDER_ACTIVE))
        .title(" Full Optimization Event Ledger (Reverse Chronological) ");

    let header_cells = [
        "Timestamp (UTC)",
        "Client",
        "Source",
        "Tool",
        "Category",
        "In Bytes",
        "Out Bytes",
        "Reduction",
        "Fail-Open",
    ]
    .into_iter()
    .map(|h| {
        Cell::from(Span::styled(
            h,
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ))
    });
    let header = Row::new(header_cells).height(1).bottom_margin(1);

    let rows = state.recent_events.iter().enumerate().map(|(idx, event)| {
        let is_selected = idx == state.selected_index;
        let base_style = if is_selected {
            Style::default().bg(Color::Rgb(31, 41, 55)).fg(COLOR_TEXT)
        } else {
            Style::default().fg(COLOR_TEXT)
        };

        let reduction_pct = if event.input_bytes > 0 {
            let saved = event.input_bytes.saturating_sub(event.output_bytes);
            (saved as f64 * 100.0) / event.input_bytes as f64
        } else {
            0.0
        };

        let display_ts = if event.timestamp.len() >= 19 {
            event.timestamp.replace('T', " ")[..19].to_string()
        } else {
            event.timestamp.clone()
        };

        Row::new(vec![
            Cell::from(display_ts),
            Cell::from(event.client.clone()),
            Cell::from(event.source.clone()),
            Cell::from(event.tool.clone().unwrap_or_else(|| "-".to_string())),
            Cell::from(
                event
                    .command_category
                    .clone()
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::from(format_bytes(event.input_bytes)),
            Cell::from(format_bytes(event.output_bytes)),
            Cell::from(Span::styled(
                format!("{reduction_pct:.1}%"),
                Style::default().fg(COLOR_PURPLE),
            )),
            Cell::from(if event.failed_open { "YES" } else { "NO" }),
        ])
        .style(base_style)
    });

    let widths = [
        Constraint::Length(20),
        Constraint::Length(10),
        Constraint::Length(16),
        Constraint::Length(16),
        Constraint::Length(16),
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(10),
    ];

    let table = Table::new(rows, widths).header(header).block(block);

    frame.render_widget(table, area);
}

/// Helper to allocate a centered rectangle for popup dialogs.
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

/// Renders a centered confirmation popup for resetting metrics.
fn render_reset_modal(frame: &mut Frame, area: Rect) {
    let modal_area = centered_rect(60, 28, area);
    frame.render_widget(Clear, modal_area);

    let block = Block::default()
        .title(" ⚠️  Confirm Metrics Reset ")
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(
            Style::default()
                .fg(Color::Rgb(239, 68, 68))
                .add_modifier(Modifier::BOLD),
        );

    let content = vec![
        Line::from(""),
        Line::from(vec![Span::styled(
            "Reset Kedvio metrics only? [y/N]",
            Style::default().fg(COLOR_TEXT).add_modifier(Modifier::BOLD),
        )]),
        Line::from(vec![Span::styled(
            "This resets compression metrics; provider cache snapshots are retained.",
            Style::default().fg(COLOR_MUTED),
        )]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "  [y / Enter] ",
                Style::default()
                    .fg(Color::Rgb(34, 197, 94))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("Yes, reset to zero", Style::default().fg(COLOR_TEXT)),
            Span::styled(
                "       [n / Esc] ",
                Style::default()
                    .fg(Color::Rgb(239, 68, 68))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("Cancel", Style::default().fg(COLOR_MUTED)),
        ]),
    ];

    let p = Paragraph::new(content)
        .block(block)
        .alignment(Alignment::Center);
    frame.render_widget(p, modal_area);
}

/// Renders bottom keybinding and status footer.
fn render_footer(frame: &mut Frame, area: Rect, state: &DashboardState) {
    if state.confirming_reset {
        let confirm_line = Line::from(vec![
            Span::styled(
                " ⚠️  Reset Kedvio metrics only? [y/N] ",
                Style::default()
                    .fg(Color::Rgb(239, 68, 68))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " [y / Enter] Confirm  ",
                Style::default()
                    .fg(Color::Rgb(34, 197, 94))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " [n / Esc] Cancel ",
                Style::default()
                    .fg(COLOR_MUTED)
                    .add_modifier(Modifier::BOLD),
            ),
        ]);
        let p = Paragraph::new(confirm_line).alignment(Alignment::Center);
        frame.render_widget(p, area);
        return;
    }

    let shortcuts = Line::from(vec![
        Span::styled(
            " [q / Esc] ",
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Quit  ", Style::default().fg(COLOR_MUTED)),
        Span::styled(
            " [Tab] ",
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Next Tab  ", Style::default().fg(COLOR_MUTED)),
        Span::styled(
            " [r] ",
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Refresh  ", Style::default().fg(COLOR_MUTED)),
        Span::styled(
            " [x / Shift+R] ",
            Style::default()
                .fg(Color::Rgb(239, 68, 68))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Reset  ", Style::default().fg(COLOR_MUTED)),
        Span::styled(
            " [↑ / ↓] ",
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Select Row  ", Style::default().fg(COLOR_MUTED)),
        Span::styled(
            " [1-3] ",
            Style::default().fg(COLOR_CYAN).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Direct Tab", Style::default().fg(COLOR_MUTED)),
    ]);

    let p = Paragraph::new(shortcuts).alignment(Alignment::Center);
    frame.render_widget(p, area);
}

/// Formats raw byte counts into human-readable strings (B, KB, MB).
fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Formats a large number with comma thousands separators.
fn format_number(val: u64) -> String {
    let s = val.to_string();
    let mut result = String::with_capacity(s.len() + s.len() / 3);
    let chars: Vec<char> = s.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(*ch);
    }
    result
}
