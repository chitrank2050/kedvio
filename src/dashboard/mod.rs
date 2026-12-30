//! Interactive Terminal Dashboard for Kedvio.
//!
//! Provides zero-daemon, real-time context optimization telemetry powered by `ratatui`.

pub mod state;
pub mod ui;

use std::io::stdout;
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use self::state::DashboardState;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use time::OffsetDateTime;

/// RAII terminal cleanup guard ensuring raw mode and alternate screen are restored on exit.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(stdout(), DisableMouseCapture);
        let _ = execute!(stdout(), LeaveAlternateScreen, Show);
        let _ = disable_raw_mode();
    }
}

/// Runs the interactive terminal dashboard event loop.
///
/// Cleanly manages the terminal raw-mode lifecycle and terminates with zero resident background memory.
pub fn run(
    paths: &KedvioPaths,
    interval_ms: u64,
    cost_per_million: f64,
) -> Result<(), KedvioError> {
    run_with_rtk(paths, interval_ms, cost_per_million, true)
}

/// Runs the dashboard with a separately requested aggregate RTK summary.
///
/// The RTK option does not authorize command-history access or external reset.
pub fn run_with_rtk(
    paths: &KedvioPaths,
    interval_ms: u64,
    cost_per_million: f64,
    include_rtk: bool,
) -> Result<(), KedvioError> {
    // 1. Enter terminal raw mode and switch to alternate screen
    enable_raw_mode().map_err(|e| KedvioError::Other(format!("failed to enable raw mode: {e}")))?;
    let _guard = TerminalGuard;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture, Hide)
        .map_err(|e| KedvioError::Other(format!("failed to enter alternate screen: {e}")))?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)
        .map_err(|e| KedvioError::Other(format!("failed to initialize terminal backend: {e}")))?;

    // 2. Initialize state
    let mut state = initial_state(paths, cost_per_million, include_rtk);

    let refresh_interval = Duration::from_millis(interval_ms.max(100));
    let mut last_refresh = Instant::now();

    // 3. Interactive event loop
    loop {
        // Draw frame
        terminal
            .draw(|frame| ui::draw(frame, &state))
            .map_err(|e| KedvioError::Other(format!("terminal draw error: {e}")))?;

        // Poll for input events with short timeout
        let poll_timeout = Duration::from_millis(100);
        if event::poll(poll_timeout)
            .map_err(|e| KedvioError::Other(format!("event poll error: {e}")))?
        {
            let input =
                event::read().map_err(|e| KedvioError::Other(format!("event read error: {e}")))?;
            if let Event::Mouse(mouse) = input
                && !state.confirming_reset
            {
                match mouse.kind {
                    MouseEventKind::ScrollDown => state.next_row(),
                    MouseEventKind::ScrollUp => state.prev_row(),
                    _ => {}
                }
            }
            if let Event::Key(key) = input {
                if key.kind == KeyEventKind::Press {
                    if state.confirming_reset {
                        match key.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') => {
                                if let Err(e) = state.reset_all() {
                                    state.set_flash(format!("[Reset error: {e}]"));
                                }
                                state.confirming_reset = false;
                                last_refresh = Instant::now();
                            }
                            KeyCode::Char('n')
                            | KeyCode::Char('N')
                            | KeyCode::Enter
                            | KeyCode::Esc => {
                                state.confirming_reset = false;
                                state.set_flash("[Reset cancelled]");
                            }
                            KeyCode::Char('c')
                                if key.modifiers.contains(event::KeyModifiers::CONTROL) =>
                            {
                                state.confirming_reset = false;
                            }
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => break,
                            KeyCode::Char('c')
                                if key.modifiers.contains(event::KeyModifiers::CONTROL) =>
                            {
                                break;
                            }
                            KeyCode::Tab => state.next_tab(),
                            KeyCode::Char('f') => state.cycle_tool_filter(),
                            KeyCode::BackTab => state.prev_tab(),
                            KeyCode::Char('1') => state.select_tab(0),
                            KeyCode::Char('2') => state.select_tab(1),
                            KeyCode::Char('3') => state.select_tab(2),
                            KeyCode::Down | KeyCode::Char('j') => state.next_row(),
                            KeyCode::Up | KeyCode::Char('k') => state.prev_row(),
                            KeyCode::Char('r')
                                if !key.modifiers.contains(event::KeyModifiers::SHIFT) =>
                            {
                                state.reload();
                                let now = OffsetDateTime::now_utc();
                                state.set_flash(format!(
                                    "[Refreshed at {:02}:{:02}:{:02} UTC]",
                                    now.hour(),
                                    now.minute(),
                                    now.second()
                                ));
                                last_refresh = Instant::now();
                            }
                            KeyCode::Char('x') | KeyCode::Char('X') | KeyCode::Char('R') => {
                                state.confirming_reset = true;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        // Automatic periodic reload
        if last_refresh.elapsed() >= refresh_interval {
            state.reload();
            last_refresh = Instant::now();
        }
    }

    Ok(())
}

fn initial_state(paths: &KedvioPaths, cost_per_million: f64, include_rtk: bool) -> DashboardState {
    let rtk_path = include_rtk
        .then(|| paths.tools.join("rtk/current/rtk"))
        .filter(|path| path.is_file());
    DashboardState::new_with_rtk(&paths.metrics, rtk_path, cost_per_million)
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used, clippy::panic)]
mod consent_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn local_only_watch_does_not_invoke_rtk() {
        let dir = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(dir.path().join("state"));
        let rtk = paths.tools.join("rtk/current/rtk");
        std::fs::create_dir_all(rtk.parent().unwrap()).unwrap();
        let called = dir.path().join("rtk-called");
        std::fs::write(&rtk, format!("#!/bin/sh\nprintf called > '{}'\nprintf '%s' '{{\"summary\":{{\"total_commands\":1,\"total_input\":100,\"total_output\":20,\"total_saved\":80,\"avg_savings_pct\":80}}}}'\n", called.display())).unwrap();
        std::fs::set_permissions(&rtk, std::fs::Permissions::from_mode(0o700)).unwrap();
        let _ = initial_state(&paths, 3.0, false);
        assert!(!called.exists(), "local-only watch queried RTK");
    }

    #[test]
    fn dashboard_explicit_summary_does_not_authorize_external_reset() {
        let dir = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(dir.path().join("state"));
        let rtk = paths.tools.join("rtk/current/rtk");
        std::fs::create_dir_all(rtk.parent().unwrap()).unwrap();
        let external = dir.path().join("rtk-history.db");
        std::fs::write(&external, b"invented external history").unwrap();
        std::fs::write(&rtk, format!("#!/bin/sh\n[ \"$*\" = 'gain --daily --format json' ] || {{ printf erased > '{}'; exit 9; }}\nprintf '%s' '{{\"summary\":{{\"total_commands\":1,\"total_input\":100,\"total_output\":20,\"total_saved\":80,\"avg_savings_pct\":80}}}}'\n", external.display())).unwrap();
        std::fs::set_permissions(&rtk, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut state = initial_state(&paths, 3.0, true);
        assert!(state.rtk_path.is_some());
        assert!(state.recent_events.is_empty());
        assert!(matches!(
            state.report.rtk_summary.status,
            crate::commands::savings::RtkSummaryStatus::Available
        ));
        state.reset_all().unwrap();
        assert_eq!(
            std::fs::read(&external).unwrap(),
            b"invented external history"
        );
        assert!(state.recent_events.is_empty());
    }
}
