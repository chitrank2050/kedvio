//! Offline aggregate savings reporting.

use std::io::Read;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

/// Default estimated cost in USD per million tokens ($3.00 for Claude Sonnet input).
pub const DEFAULT_COST_PER_MILLION: f64 = 3.0;

/// Runs the local savings report with optional filters.
#[allow(clippy::too_many_arguments)]
pub fn run(
    paths: &KedvioPaths,
    json: bool,
    source: Option<&str>,
    client: Option<&str>,
    tool: Option<&str>,
    category: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
    include_rtk: bool,
    cost_per_million: f64,
) -> Result<(), KedvioError> {
    let since = normalize_filter_timestamp(since, "--since")?;
    let until = normalize_filter_timestamp(until, "--until")?;
    if matches!((&since, &until), (Some(start), Some(end)) if start > end) {
        return Err(KedvioError::Other(
            "--since must be earlier than or equal to --until".into(),
        ));
    }
    let (ledger_status, ledger) = load_report_ledger(&paths.metrics);
    let events: Vec<&MetricEvent> = ledger
        .events
        .iter()
        .filter(|event| {
            matches_filters(
                event,
                source,
                client,
                tool,
                category,
                since.as_deref(),
                until.as_deref(),
            )
        })
        .collect();
    let rtk_summary = if include_rtk {
        load_rtk_summary(&paths.tools.join("rtk/current/rtk"))
    } else {
        RtkSummary::default()
    };
    let report = SavingsReport::from_events(&events)
        .with_ledger_status(ledger_status)
        .with_rtk_summary(rtk_summary)
        .with_cost_per_million(cost_per_million);
    if json {
        println!("{}", report.render_json()?);
    } else {
        print!("{}", report.render_text());
    }
    use std::io::Write;
    let _ = std::io::stdout().flush();
    Ok(())
}

const RTK_COMMAND_TIMEOUT: Duration = Duration::from_secs(2);
const RTK_OUTPUT_LIMIT: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
/// Availability status of external RTK telemetry.
pub enum RtkSummaryStatus {
    /// RTK summary was not requested for this report.
    #[default]
    NotRequested,
    /// RTK summary was successfully queried from the local binary.
    Available,
    /// RTK binary was missing, failing, or returned invalid output.
    Unavailable,
}

/// Aggregate token savings summary from external RTK telemetry.
#[derive(Debug, Default, Serialize, Clone)]
pub struct RtkSummary {
    pub(crate) status: RtkSummaryStatus,
    pub(crate) total_commands: Option<u64>,
    pub(crate) estimated_input_tokens: Option<u64>,
    pub(crate) estimated_output_tokens: Option<u64>,
    pub(crate) estimated_tokens_saved: Option<u64>,
    pub(crate) average_savings_percent: Option<f64>,
    pub(crate) estimated_usd_saved: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct RtkGainOutput {
    summary: RtkGainValues,
}

#[derive(Debug, Deserialize)]
struct RtkGainValues {
    total_commands: u64,
    total_input: u64,
    total_output: u64,
    total_saved: u64,
    avg_savings_pct: f64,
}

pub(crate) fn load_rtk_summary(binary: &Path) -> RtkSummary {
    let Some(output) = run_rtk_gain(binary) else {
        return RtkSummary {
            status: RtkSummaryStatus::Unavailable,
            ..RtkSummary::default()
        };
    };
    let Ok(gain) = serde_json::from_slice::<RtkGainOutput>(&output) else {
        return RtkSummary {
            status: RtkSummaryStatus::Unavailable,
            ..RtkSummary::default()
        };
    };
    let estimated_usd_saved =
        Some((gain.summary.total_saved as f64 / 1_000_000.0) * DEFAULT_COST_PER_MILLION);
    RtkSummary {
        status: RtkSummaryStatus::Available,
        total_commands: Some(gain.summary.total_commands),
        estimated_input_tokens: Some(gain.summary.total_input),
        estimated_output_tokens: Some(gain.summary.total_output),
        estimated_tokens_saved: Some(gain.summary.total_saved),
        average_savings_percent: Some(gain.summary.avg_savings_pct),
        estimated_usd_saved,
    }
}

/// Individual command telemetry event recorded by RTK.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RtkCommandEvent {
    /// Internal row ID.
    pub id: i64,
    /// ISO-8601 / RFC-3339 timestamp.
    pub timestamp: String,
    /// Raw un-prefixed command.
    pub original_cmd: String,
    /// Rewritten RTK command.
    pub rtk_cmd: String,
    /// Pre-filtering input tokens.
    pub input_tokens: u64,
    /// Post-filtering output tokens.
    pub output_tokens: u64,
    /// Tokens saved by RTK compression.
    pub saved_tokens: u64,
    /// Percentage savings achieved.
    pub savings_pct: f64,
}

impl From<RtkCommandEvent> for MetricEvent {
    fn from(cmd: RtkCommandEvent) -> Self {
        MetricEvent {
            timestamp: cmd.timestamp,
            client: "rtk".to_string(),
            source: "rtk".to_string(),
            tool: Some(cmd.original_cmd),
            command_category: Some("cli_filter".to_string()),
            input_bytes: cmd.input_tokens.saturating_mul(4),
            output_bytes: cmd.output_tokens.saturating_mul(4),
            measured_input_tokens: Some(cmd.input_tokens),
            measured_output_tokens: Some(cmd.output_tokens),
            failed_open: false,
        }
    }
}

fn resolve_rtk_db_path() -> Option<std::path::PathBuf> {
    if let Ok(env_path) = std::env::var("RTK_DB_PATH") {
        let p = std::path::PathBuf::from(env_path);
        if p.exists() {
            return Some(p);
        }
    }
    let fallback = Path::new("/tmp/rtk-history.db");
    let base_dirs = directories::BaseDirs::new();
    let main_db = base_dirs
        .as_ref()
        .map(|b| b.data_dir().join("rtk/history.db"));

    if let Some(ref main) = main_db {
        if main.exists() {
            return Some(main.clone());
        }
    }
    if fallback.exists() {
        return Some(fallback.to_path_buf());
    }
    main_db
}

fn merge_rtk_fallback_if_present() {
    let fallback = std::path::Path::new("/tmp/rtk-history.db");
    if !fallback.is_file() {
        return;
    }
    let Some(base_dirs) = directories::BaseDirs::new() else {
        return;
    };
    let main_db = base_dirs.data_dir().join("rtk/history.db");
    if !main_db.exists() {
        if let Some(parent) = main_db.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::rename(fallback, &main_db);
        let _ = std::fs::remove_file("/tmp/rtk-history.db-wal");
        let _ = std::fs::remove_file("/tmp/rtk-history.db-shm");
        return;
    }
    let sql = format!(
        "PRAGMA wal_checkpoint(TRUNCATE);         ATTACH DATABASE '{}' AS fallback;         INSERT OR IGNORE INTO commands (timestamp, original_cmd, rtk_cmd, input_tokens, output_tokens, saved_tokens, savings_pct, exec_time_ms, project_path)         SELECT timestamp, original_cmd, rtk_cmd, input_tokens, output_tokens, saved_tokens, savings_pct, exec_time_ms, project_path         FROM fallback.commands;         DETACH DATABASE fallback;",
        fallback.display()
    );
    let sqlite_bin = if std::path::Path::new("/usr/bin/sqlite3").exists() {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    };
    let status = Command::new(sqlite_bin)
        .arg(&main_db)
        .arg(&sql)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if matches!(status, Ok(s) if s.success()) {
        let _ = std::fs::remove_file(fallback);
        let _ = std::fs::remove_file("/tmp/rtk-history.db-wal");
        let _ = std::fs::remove_file("/tmp/rtk-history.db-shm");
    }
}

/// Queries the most recent individual command telemetry events from RTK's SQLite store.
pub(crate) fn load_recent_rtk_commands(limit: usize) -> Vec<RtkCommandEvent> {
    merge_rtk_fallback_if_present();

    let Some(db_path) = resolve_rtk_db_path() else {
        return Vec::new();
    };
    if !db_path.exists() {
        return Vec::new();
    }

    let sqlite_bin = if std::path::Path::new("/usr/bin/sqlite3").exists() {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    };

    let query = format!(
        "SELECT id, timestamp, original_cmd, rtk_cmd, input_tokens, output_tokens, saved_tokens, savings_pct FROM commands ORDER BY id DESC LIMIT {limit};"
    );

    let output = Command::new(sqlite_bin)
        .arg(&db_path)
        .arg("-json")
        .arg(&query)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();

    match output {
        Ok(out) if out.status.success() => {
            serde_json::from_slice::<Vec<RtkCommandEvent>>(&out.stdout).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

fn run_rtk_gain(binary: &Path) -> Option<Vec<u8>> {
    merge_rtk_fallback_if_present();
    let mut command = Command::new(binary);
    command
        .args(["gain", "--format", "json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn().ok()?;
    let process_group_id = child.id();
    let Some(stdout) = child.stdout.take() else {
        stop_rtk_process(&mut child, process_group_id);
        return None;
    };
    let (sender, receiver) = mpsc::sync_channel(1);
    let _reader = thread::spawn(move || {
        let mut limited = stdout.take(RTK_OUTPUT_LIMIT + 1);
        let mut bytes = Vec::new();
        let result = limited.read_to_end(&mut bytes).map(|_| bytes);
        let _ = sender.send(result);
    });
    let deadline = Instant::now() + RTK_COMMAND_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                let Ok(Ok(output)) = receiver.recv_timeout(remaining) else {
                    stop_rtk_process(&mut child, process_group_id);
                    return None;
                };
                if !status.success() || output.len() as u64 > RTK_OUTPUT_LIMIT {
                    return None;
                }
                return Some(output);
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            Ok(None) | Err(_) => {
                stop_rtk_process(&mut child, process_group_id);
                return None;
            }
        }
    }
}

fn stop_rtk_process(child: &mut Child, process_group_id: u32) {
    #[cfg(unix)]
    {
        let process_group = format!("-{process_group_id}");
        let _ = Command::new("/bin/kill")
            .args(["-KILL", process_group.as_str()])
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn load_report_ledger(path: &std::path::Path) -> (SavingsLedgerStatus, MetricsLedger) {
    match MetricsLedger::load_snapshot(path) {
        Ok(ledger) if ledger.events.is_empty() && !path.exists() => {
            (SavingsLedgerStatus::Missing, ledger)
        }
        Ok(ledger) if ledger.events.is_empty() => (SavingsLedgerStatus::Empty, ledger),
        Ok(ledger) => (SavingsLedgerStatus::Available, ledger),
        Err(error) => {
            eprintln!("warning: savings ledger unavailable: {error}");
            let status = match error.kind() {
                std::io::ErrorKind::Unsupported => SavingsLedgerStatus::Incompatible,
                std::io::ErrorKind::InvalidData => SavingsLedgerStatus::Corrupt,
                _ => SavingsLedgerStatus::Unavailable,
            };
            (status, MetricsLedger::default())
        }
    }
}

fn format_optional_count(value: Option<u64>) -> String {
    value.map_or_else(|| "unavailable".into(), |count| count.to_string())
}

fn normalize_filter_timestamp(
    value: Option<&str>,
    flag: &str,
) -> Result<Option<String>, KedvioError> {
    value
        .map(|value| {
            let timestamp = OffsetDateTime::parse(value, &Rfc3339)
                .map_err(|_| KedvioError::Other(format!("{flag} must be an RFC 3339 timestamp")))?;
            timestamp
                .to_offset(UtcOffset::UTC)
                .format(&Rfc3339)
                .map_err(|error| KedvioError::Other(format!("invalid {flag} timestamp: {error}")))
        })
        .transpose()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use std::{thread, time::Duration};

    use super::{
        RtkSummaryStatus, SavingsLedgerStatus, load_report_ledger, load_rtk_summary,
        normalize_filter_timestamp,
    };

    #[test]
    fn date_filter_requires_rfc3339_and_normalizes_offset_to_utc() {
        assert_eq!(
            normalize_filter_timestamp(Some("2026-09-22T02:00:00+02:00"), "--since").unwrap(),
            Some("2026-09-22T00:00:00Z".into())
        );
        assert!(normalize_filter_timestamp(Some("not-a-date"), "--until").is_err());
    }

    #[test]
    fn ledger_loading_reports_missing_empty_corrupt_and_incompatible_states() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("metrics.json");
        assert_eq!(load_report_ledger(&path).0, SavingsLedgerStatus::Missing);

        std::fs::write(&path, r#"{"schema_version":2,"events":[]}"#).unwrap();
        assert_eq!(load_report_ledger(&path).0, SavingsLedgerStatus::Empty);

        std::fs::write(&path, "not json").unwrap();
        assert_eq!(load_report_ledger(&path).0, SavingsLedgerStatus::Corrupt);

        std::fs::write(&path, r#"{"schema_version":99,"events":[]}"#).unwrap();
        assert_eq!(
            load_report_ledger(&path).0,
            SavingsLedgerStatus::Incompatible
        );
    }

    #[cfg(unix)]
    #[test]
    fn rtk_import_reads_aggregate_summary_and_ignores_command_history() {
        let directory = tempfile::tempdir().unwrap();
        let binary = fake_rtk(
            directory.path(),
            r#"[ "$1" = gain ] && [ "$2" = --format ] && [ "$3" = json ] || exit 2
printf '%s' '{"summary":{"total_commands":12,"total_input":1000,"total_output":300,"total_saved":700,"avg_savings_pct":70.0},"by_command":[{"command":"private command text"}]}'"#,
        );

        let summary = load_rtk_summary(&binary);
        assert_eq!(summary.status, RtkSummaryStatus::Available);
        assert_eq!(summary.total_commands, Some(12));
        assert_eq!(summary.estimated_input_tokens, Some(1000));
        assert_eq!(summary.estimated_output_tokens, Some(300));
        assert_eq!(summary.estimated_tokens_saved, Some(700));
        assert_eq!(summary.average_savings_percent, Some(70.0));
        let serialized = serde_json::to_string(&summary).unwrap();
        assert!(!serialized.contains("private command text"));
    }

    #[cfg(unix)]
    #[test]
    fn savings_report_labels_imported_rtk_values_as_estimates() {
        let directory = tempfile::tempdir().unwrap();
        let binary = fake_rtk(
            directory.path(),
            r#"printf '%s' '{"summary":{"total_commands":12,"total_input":1000,"total_output":300,"total_saved":700,"avg_savings_pct":70.0}}'"#,
        );
        let report =
            super::SavingsReport::from_events(&[]).with_rtk_summary(load_rtk_summary(&binary));

        assert!(
            report
                .render_text()
                .contains("RTK estimated tokens saved: 700")
        );
        let json = report.render_json().unwrap();
        assert!(json.contains("\"estimated_tokens_saved\": 700"));
        assert!(!json.contains("\"tokens_saved\""));
    }

    #[cfg(unix)]
    #[test]
    fn rtk_import_is_unavailable_for_missing_binary_or_invalid_output() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(
            load_rtk_summary(&directory.path().join("missing-rtk")).status,
            RtkSummaryStatus::Unavailable
        );

        let binary = fake_rtk(directory.path(), "printf 'not-json'");
        assert_eq!(
            load_rtk_summary(&binary).status,
            RtkSummaryStatus::Unavailable
        );

        let failing = fake_rtk(directory.path(), "exit 13");
        assert_eq!(
            load_rtk_summary(&failing).status,
            RtkSummaryStatus::Unavailable
        );
    }

    #[cfg(unix)]
    #[test]
    fn rtk_import_rejects_output_larger_than_the_limit() {
        let directory = tempfile::tempdir().unwrap();
        let binary = fake_rtk(
            directory.path(),
            "dd if=/dev/zero bs=65537 count=1 2>/dev/null",
        );

        assert_eq!(
            load_rtk_summary(&binary).status,
            RtkSummaryStatus::Unavailable
        );
    }

    #[cfg(unix)]
    #[test]
    fn rtk_import_times_out_without_blocking_the_report() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("rtk-child-survived");
        let binary = fake_rtk(
            directory.path(),
            &format!(
                "sleep 5 & child=$!; printf '%s' \"$child\" > '{}'; exit 0",
                marker.display()
            ),
        );
        let started = std::time::Instant::now();

        let summary = load_rtk_summary(&binary);

        assert_eq!(summary.status, RtkSummaryStatus::Unavailable);
        assert!(started.elapsed() < std::time::Duration::from_secs(4));
        let child = std::fs::read_to_string(marker).unwrap();
        let mut child_alive = true;
        let reap_deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while child_alive && std::time::Instant::now() < reap_deadline {
            child_alive = std::process::Command::new("/bin/kill")
                .args(["-0", child.as_str()])
                .status()
                .is_ok_and(|status| status.success());
            if child_alive {
                thread::sleep(Duration::from_millis(10));
            }
        }
        assert!(
            !child_alive,
            "RTK child remained after the import timed out"
        );
    }

    #[cfg(unix)]
    #[test]
    fn savings_report_does_not_launch_rtk_without_explicit_opt_in() {
        let directory = tempfile::tempdir().unwrap();
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().join("kedvio"));
        let binary_dir = paths.tools.join("rtk/current");
        std::fs::create_dir_all(&binary_dir).unwrap();
        let marker = directory.path().join("rtk-was-run");
        fake_rtk(
            &binary_dir,
            &format!("printf called > '{}'", marker.display()),
        );

        super::run(
            &paths,
            false,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            super::DEFAULT_COST_PER_MILLION,
        )
        .unwrap();

        assert!(!marker.exists());
    }

    #[cfg(unix)]
    #[test]
    fn savings_report_invokes_managed_rtk_only_with_explicit_opt_in() {
        let directory = tempfile::tempdir().unwrap();
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().join("kedvio"));
        let binary_dir = paths.tools.join("rtk/current");
        std::fs::create_dir_all(&binary_dir).unwrap();
        let marker = directory.path().join("rtk-arguments");
        fake_rtk(
            &binary_dir,
            &format!(
                "printf '%s %s %s' \"$1\" \"$2\" \"$3\" > '{}'\nprintf '%s' '{{\"summary\":{{\"total_commands\":1,\"total_input\":4,\"total_output\":1,\"total_saved\":3,\"avg_savings_pct\":75.0}}}}'",
                marker.display()
            ),
        );

        super::run(
            &paths,
            false,
            None,
            None,
            None,
            None,
            None,
            None,
            true,
            super::DEFAULT_COST_PER_MILLION,
        )
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(marker).unwrap(),
            "gain --format json"
        );
    }

    #[cfg(unix)]
    fn fake_rtk(directory: &std::path::Path, body: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let binary = directory.join("rtk");
        std::fs::write(&binary, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
        binary
    }
}

/// Returns whether an event matches all supplied report filters.
pub fn matches_filters(
    event: &MetricEvent,
    source: Option<&str>,
    client: Option<&str>,
    tool: Option<&str>,
    category: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
) -> bool {
    source.is_none_or(|value| event.source == value)
        && client.is_none_or(|value| event.client == value)
        && tool.is_none_or(|value| event.tool.as_deref() == Some(value))
        && category.is_none_or(|value| event.command_category.as_deref() == Some(value))
        && since.is_none_or(|value| event.timestamp.as_str() >= value)
        && until.is_none_or(|value| event.timestamp.as_str() <= value)
}

/// Aggregate values displayed by the savings report.
#[derive(Debug, Serialize)]
pub struct SavingsReport {
    /// Availability of the local ledger used to build this report.
    pub ledger_status: SavingsLedgerStatus,
    /// Number of matching events.
    pub event_count: usize,
    /// Total input bytes.
    pub input_bytes: u64,
    /// Total output bytes.
    pub output_bytes: u64,
    /// Compression or savings ratio percentage when input and output bytes are available.
    pub savings_ratio_percent: Option<f64>,
    /// Validated output savings; unavailable until a comparable output producer exists.
    pub bytes_saved: Option<u64>,
    /// Estimated tokens saved based on measured token deltas or byte compression.
    pub estimated_tokens_saved: Option<u64>,
    /// Estimated dollar savings based on token savings and cost per million tokens.
    pub estimated_usd_saved: Option<f64>,
    /// Estimated cost in USD per million tokens used for savings calculation.
    pub cost_per_million: f64,
    /// Measured input tokens, when available.
    pub measured_input_tokens: Option<u64>,
    /// Measured output tokens, when available.
    pub measured_output_tokens: Option<u64>,
    /// Number of events that used fail-open behavior.
    pub failed_open_events: usize,
    /// Validated RTK output savings; command rewrite lengths are not output.
    pub rtk_bytes_saved: Option<u64>,
    /// Optional aggregate RTK summary. Token values are RTK estimates, not billing data.
    pub rtk_summary: RtkSummary,
}

/// State of the local savings ledger when a report was generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SavingsLedgerStatus {
    /// No ledger file exists.
    Missing,
    /// A valid ledger exists but has no events matching the filters.
    Empty,
    /// A valid ledger has matching events.
    Available,
    /// The ledger is malformed or violates its constraints.
    Corrupt,
    /// The ledger schema is newer than this Kedvio version supports.
    Incompatible,
    /// The ledger could not be read for another reason.
    Unavailable,
}

impl SavingsLedgerStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Empty => "empty",
            Self::Available => "available",
            Self::Corrupt => "corrupt",
            Self::Incompatible => "incompatible",
            Self::Unavailable => "unavailable",
        }
    }
}

impl SavingsReport {
    /// Builds a report from matching ledger events.
    pub fn from_events(events: &[&MetricEvent]) -> Self {
        // Older configuration compaction records measured disk bytes, not model input.
        // Keep their source ledger intact while excluding them from savings estimates.
        let events: Vec<_> = events
            .iter()
            .copied()
            .filter(|event| event.source != "schema_compact")
            .collect();
        let input_bytes: u64 = events
            .iter()
            .filter(|event| event.source != "rtk")
            .map(|event| event.input_bytes)
            .sum();
        let output_bytes: u64 = events
            .iter()
            .filter(|event| event.source != "rtk")
            .map(|event| event.output_bytes)
            .sum();
        let savings_ratio_percent = if input_bytes > 0 {
            let reduced = input_bytes.saturating_sub(output_bytes);
            Some((reduced as f64 * 100.0) / input_bytes as f64)
        } else {
            None
        };
        let measured_input_tokens =
            aggregate_optional_counts(events.iter().map(|event| event.measured_input_tokens));
        let measured_output_tokens =
            aggregate_optional_counts(events.iter().map(|event| event.measured_output_tokens));
        let estimated_tokens_saved = match (measured_input_tokens, measured_output_tokens) {
            (Some(in_tok), Some(out_tok)) if in_tok >= out_tok => Some(in_tok - out_tok),
            _ if input_bytes > output_bytes => Some((input_bytes - output_bytes) / 4),
            _ if !events.is_empty() && (input_bytes > 0 || output_bytes > 0) => Some(0),
            _ => None,
        };
        let estimated_usd_saved = estimated_tokens_saved
            .map(|tokens| (tokens as f64 / 1_000_000.0) * DEFAULT_COST_PER_MILLION);

        Self {
            ledger_status: if events.is_empty() {
                SavingsLedgerStatus::Empty
            } else {
                SavingsLedgerStatus::Available
            },
            event_count: events.len(),
            input_bytes,
            output_bytes,
            savings_ratio_percent,
            bytes_saved: None,
            estimated_tokens_saved,
            estimated_usd_saved,
            cost_per_million: DEFAULT_COST_PER_MILLION,
            measured_input_tokens,
            measured_output_tokens,
            failed_open_events: events.iter().filter(|event| event.failed_open).count(),
            rtk_bytes_saved: None,
            rtk_summary: RtkSummary::default(),
        }
    }

    /// Sets the ledger availability classification attached to this report.
    pub fn with_ledger_status(mut self, status: SavingsLedgerStatus) -> Self {
        self.ledger_status = status;
        self
    }

    /// Overrides the cost per million tokens used for dollar savings calculations.
    pub fn with_cost_per_million(mut self, cost_per_million: f64) -> Self {
        self.cost_per_million = cost_per_million;
        self.estimated_usd_saved = self
            .estimated_tokens_saved
            .map(|tokens| (tokens as f64 / 1_000_000.0) * cost_per_million);
        if let Some(rtk_tokens) = self.rtk_summary.estimated_tokens_saved {
            self.rtk_summary.estimated_usd_saved =
                Some((rtk_tokens as f64 / 1_000_000.0) * cost_per_million);
        }
        self
    }

    /// Attaches an external RTK summary to this report.
    pub fn with_rtk_summary(mut self, mut summary: RtkSummary) -> Self {
        if let Some(tokens) = summary.estimated_tokens_saved {
            summary.estimated_usd_saved =
                Some((tokens as f64 / 1_000_000.0) * self.cost_per_million);
        }
        self.rtk_summary = summary;
        self
    }

    /// Renders the human-readable offline report.
    pub fn render_text(&self) -> String {
        format!(
            "Kedvio Savings Report\n  Ledger: {}\n  Events: {}\n  Recorded input bytes (excluding RTK): {}\n  Recorded output bytes (excluding RTK): {}\n  Savings ratio: {}\n  Bytes saved: unavailable (no validated output comparison)\n  Estimated tokens saved: {}\n  Estimated USD saved: {} (@ ${:.2}/1M tokens)\n  RTK bytes saved: unavailable (rewrite hook has no output)\n  RTK summary (global; independent of Kedvio filters): {}\n  RTK estimated input tokens: {}\n  RTK estimated output tokens: {}\n  RTK estimated tokens saved: {}\n  RTK estimated USD saved: {}\n  RTK estimated average savings: {}\n  Measured input tokens: {}\n  Measured output tokens: {}\n  Failed open: {}\n",
            self.ledger_status.as_str(),
            self.event_count,
            self.input_bytes,
            self.output_bytes,
            self.savings_ratio_percent
                .map_or_else(|| "unavailable".into(), |value| format!("{value:.1}%")),
            format_optional_count(self.estimated_tokens_saved),
            self.estimated_usd_saved
                .map_or_else(|| "unavailable".into(), |val| format!("${val:.4}")),
            self.cost_per_million,
            match self.rtk_summary.status {
                RtkSummaryStatus::NotRequested => "not requested",
                RtkSummaryStatus::Available => "available",
                RtkSummaryStatus::Unavailable => "unavailable",
            },
            format_optional_count(self.rtk_summary.estimated_input_tokens),
            format_optional_count(self.rtk_summary.estimated_output_tokens),
            format_optional_count(self.rtk_summary.estimated_tokens_saved),
            self.rtk_summary
                .estimated_usd_saved
                .map_or_else(|| "unavailable".into(), |val| format!("${val:.4}")),
            self.rtk_summary
                .average_savings_percent
                .map_or_else(|| "unavailable".into(), |value| format!("{value:.1}%")),
            format_optional_count(self.measured_input_tokens),
            format_optional_count(self.measured_output_tokens),
            self.failed_open_events,
        )
    }

    /// Renders the machine-readable offline report as pretty JSON.
    pub fn render_json(&self) -> Result<String, KedvioError> {
        serde_json::to_string_pretty(self).map_err(|error| {
            KedvioError::Other(format!("failed to serialize savings report: {error}"))
        })
    }
}

fn aggregate_optional_counts(values: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    let mut measured = false;
    let total = values
        .flatten()
        .inspect(|_| measured = true)
        .fold(0_u64, u64::saturating_add);
    measured.then_some(total)
}
