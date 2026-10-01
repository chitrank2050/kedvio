//! Interactive Terminal Dashboard for Kedvio.
//!
//! Provides zero-daemon, real-time context optimization telemetry powered by `ratatui`.

pub mod state;
pub mod ui;

use std::io::stdout;
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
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
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, Show);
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
    // 1. Enter terminal raw mode and switch to alternate screen
    enable_raw_mode().map_err(|e| KedvioError::Other(format!("failed to enable raw mode: {e}")))?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen, Hide)
        .map_err(|e| KedvioError::Other(format!("failed to enter alternate screen: {e}")))?;

    // Guard will automatically restore the terminal if any error or panic occurs
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)
        .map_err(|e| KedvioError::Other(format!("failed to initialize terminal backend: {e}")))?;

    // 2. Initialize state
    let rtk_path = paths.tools.join("rtk/current/rtk");
    let mut state = DashboardState::new_with_rtk(&paths.metrics, Some(rtk_path), cost_per_million);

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
            if let Event::Key(key) =
                event::read().map_err(|e| KedvioError::Other(format!("event read error: {e}")))?
            {
                if key.kind == KeyEventKind::Press {
                    if state.confirming_reset {
                        match key.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                                if let Err(e) = state.reset_all() {
                                    state.set_flash(format!("[Reset error: {e}]"));
                                }
                                state.confirming_reset = false;
                                last_refresh = Instant::now();
                            }
                            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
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
                            KeyCode::BackTab => state.prev_tab(),
                            KeyCode::Char('1') => state.active_tab = 0,
                            KeyCode::Char('2') => state.active_tab = 1,
                            KeyCode::Char('3') => state.active_tab = 2,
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
