//! Offline aggregate savings reporting.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::core::bounded_output::output_within;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::metrics::{MetricEvent, MetricsLedger, instant};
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
    include_rtk_commands: bool,
    cost_per_million: f64,
) -> Result<(), KedvioError> {
    let since = normalize_filter_timestamp(since, "--since")?;
    let until = normalize_filter_timestamp(until, "--until")?;
    if matches!((&since, &until), (Some(start), Some(end)) if instant(start) > instant(end)) {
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
    let binary = paths.tools.join("rtk/current/rtk");
    let mut report = SavingsReport::from_events(&events)
        .with_ledger_status(ledger_status)
        .with_skipped_lines(ledger.skipped_lines)
        .with_rtk_summary(rtk_summary)
        .with_cost_per_million(cost_per_million);
    if include_rtk_commands {
        report.rtk_commands = Some(super::rtk_commands::load(
            &super::rtk_commands::databases(&binary),
            since.as_deref(),
            until.as_deref(),
            super::rtk_commands::input_limit(&binary),
        ));
    }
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
// The daily ledger grows by one entry (about 250 bytes) per active day.
const RTK_OUTPUT_LIMIT: u64 = 1024 * 1024;
/// Most recent RTK days a report carries.
const RTK_DAILY_LIMIT: usize = 366;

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
    /// RTK's own per-day estimates, oldest first, for at most the last [`RTK_DAILY_LIMIT`] days.
    /// Sandbox databases that were recreated contribute to the totals but not to these days.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) daily: Vec<RtkDay>,
    /// The daily rows do not cover the full totals.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) daily_incomplete: bool,
}

/// One local day of RTK savings, as RTK estimates it.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct RtkDay {
    /// Local calendar date, `YYYY-MM-DD`.
    pub date: String,
    /// Commands RTK filtered that day.
    pub commands: u64,
    /// Estimated tokens before filtering.
    pub input_tokens: u64,
    /// Estimated tokens after filtering.
    pub output_tokens: u64,
    /// Estimated tokens kept out of the model.
    pub saved_tokens: u64,
}

#[derive(Debug, Deserialize)]
struct RtkGainOutput {
    summary: RtkGainValues,
    #[serde(default)]
    daily: Vec<RtkDay>,
}

/// Adds `extra` into `days` by date and keeps the most recent [`RTK_DAILY_LIMIT`] days.
fn merge_days(mut days: Vec<RtkDay>, extra: Vec<RtkDay>) -> Vec<RtkDay> {
    for day in extra {
        match days.iter_mut().find(|existing| existing.date == day.date) {
            Some(existing) => {
                existing.commands = existing.commands.saturating_add(day.commands);
                existing.input_tokens = existing.input_tokens.saturating_add(day.input_tokens);
                existing.output_tokens = existing.output_tokens.saturating_add(day.output_tokens);
                existing.saved_tokens = existing.saved_tokens.saturating_add(day.saved_tokens);
            }
            None => days.push(day),
        }
    }
    days.retain(|day| is_calendar_date(&day.date));
    days.sort_by(|a, b| a.date.cmp(&b.date));
    let excess = days.len().saturating_sub(RTK_DAILY_LIMIT);
    days.drain(..excess);
    days
}

fn is_calendar_date(value: &str) -> bool {
    if value.len() != 10
        || !value.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        value[..4].parse(),
        value[5..7].parse::<u8>(),
        value[8..].parse(),
    ) else {
        return false;
    };
    time::Month::try_from(month)
        .is_ok_and(|month| time::Date::from_calendar_date(year, month, day).is_ok())
}

#[derive(Debug, Default, Clone, PartialEq, Deserialize, Serialize)]
struct RtkGainValues {
    total_commands: u64,
    total_input: u64,
    total_output: u64,
    total_saved: u64,
    avg_savings_pct: f64,
    /// Commands RTK recorded but leaves out of the totals above. Older releases counted them.
    #[serde(default)]
    oversized_excluded: u64,
}

pub(crate) fn load_rtk_summary(binary: &Path) -> RtkSummary {
    load_rtk_summary_with_checkpoint(binary, rtk_checkpoint(binary).as_deref())
}

fn load_rtk_summary_with_checkpoint(binary: &Path, checkpoint: Option<&Path>) -> RtkSummary {
    let Ok(_lock) = checkpoint
        .map(|path| {
            // Held while RTK runs, so another report waits its turn instead of failing.
            let file = crate::state::lock::StateLock::open(&path.with_extension("lock"))?;
            crate::state::lock::StateLock::wait_open_file(file, std::time::Duration::from_secs(2))
        })
        .transpose()
    else {
        return RtkSummary {
            status: RtkSummaryStatus::Unavailable,
            ..Default::default()
        };
    };
    let Some(output) = run_rtk_gain(binary) else {
        return RtkSummary {
            status: RtkSummaryStatus::Unavailable,
            ..RtkSummary::default()
        };
    };
    let Ok(mut gain) = serde_json::from_slice::<RtkGainOutput>(&output) else {
        return RtkSummary {
            status: RtkSummaryStatus::Unavailable,
            ..RtkSummary::default()
        };
    };
    let mut daily = std::mem::take(&mut gain.daily);
    if let Some(checkpoint) = checkpoint {
        match retained_sandbox_summary(binary, checkpoint) {
            Ok((extra, extra_days)) => {
                gain.summary.add(&extra);
                daily = merge_days(daily, extra_days);
            }
            Err(_) => {
                return RtkSummary {
                    status: RtkSummaryStatus::Unavailable,
                    ..Default::default()
                };
            }
        }
    }
    let daily = merge_days(daily, Vec::new());
    let mut covered = RtkGainValues::default();
    for day in &daily {
        covered.add(&RtkGainValues {
            total_commands: day.commands,
            total_input: day.input_tokens,
            total_output: day.output_tokens,
            total_saved: day.saved_tokens,
            ..Default::default()
        });
    }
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
        daily_incomplete: covered.total_commands != gain.summary.total_commands
            || covered.total_input != gain.summary.total_input
            || covered.total_output != gain.summary.total_output
            || covered.total_saved != gain.summary.total_saved,
        daily,
    }
}

pub(crate) fn reset_rtk_statistics(binary: &Path) -> bool {
    let args = ["gain", "--reset", "--yes"];
    let checkpoint = rtk_checkpoint(binary);
    let _lock = if let Some(path) = &checkpoint {
        match crate::state::lock::StateLock::acquire(&path.with_extension("lock")) {
            Ok(lock) => Some(lock),
            Err(_) => return false,
        }
    } else {
        None
    };
    run_rtk_command(binary, &args, None).is_some()
        && sandbox_rtk_database(binary)
            .is_none_or(|database| run_rtk_command(binary, &args, Some(&database)).is_some())
        && checkpoint.is_none_or(|path| match std::fs::remove_file(path) {
            Ok(()) => true,
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        })
}

impl RtkGainValues {
    /// Every command in the database, whether or not it counts towards the totals.
    fn recorded_commands(&self) -> u64 {
        self.total_commands.saturating_add(self.oversized_excluded)
    }

    /// What these totals hold on top of `other`.
    fn beyond(&self, other: &Self) -> Self {
        Self {
            total_commands: self.total_commands.saturating_sub(other.total_commands),
            total_input: self.total_input.saturating_sub(other.total_input),
            total_output: self.total_output.saturating_sub(other.total_output),
            total_saved: self.total_saved.saturating_sub(other.total_saved),
            oversized_excluded: self
                .oversized_excluded
                .saturating_sub(other.oversized_excluded),
            avg_savings_pct: 0.0,
        }
    }

    fn add(&mut self, other: &Self) {
        self.total_commands = self.total_commands.saturating_add(other.total_commands);
        self.total_input = self.total_input.saturating_add(other.total_input);
        self.total_output = self.total_output.saturating_add(other.total_output);
        self.total_saved = self.total_saved.saturating_add(other.total_saved);
        self.oversized_excluded = self
            .oversized_excluded
            .saturating_add(other.oversized_excluded);
        self.avg_savings_pct = if self.total_input == 0 {
            0.0
        } else {
            self.total_saved as f64 * 100.0 / self.total_input as f64
        };
    }
}

#[derive(Default, Serialize, Deserialize)]
struct SandboxRtkCheckpoint {
    generation: String,
    previous: RtkGainValues,
    current: RtkGainValues,
    /// Unix time in milliseconds just before `current` was read.
    #[serde(default)]
    read_at: Option<i64>,
}

impl SandboxRtkCheckpoint {
    /// `oldest` is the time of the database's first command and `now` when reading began, both as
    /// Unix time in milliseconds.
    fn observe(
        &mut self,
        generation: String,
        summary: RtkGainValues,
        oldest: Option<i64>,
        now: i64,
    ) {
        // Compare recorded commands: an RTK release that excludes oversized output lowers the
        // totals of the same database, which is not a reset.
        // A copy still holds commands from before the last read; a new database starts after it.
        let fewer = summary.recorded_commands() < self.current.recorded_commands();
        let separate = match (oldest, self.read_at) {
            (Some(oldest), Some(read_at)) if self.generation != generation => oldest > read_at,
            _ => fewer || self.generation != generation,
        };
        if separate {
            self.previous.add(&self.current);
        } else if fewer {
            // An older copy was put back: what it lacks was still saved.
            self.previous.add(&self.current.beyond(&summary));
        }
        self.read_at = Some(now);
        self.generation = generation;
        self.current = summary;
    }
    fn total(&self) -> RtkGainValues {
        let mut result = self.previous.clone();
        result.add(&self.current);
        result
    }
}

fn rtk_checkpoint(binary: &Path) -> Option<std::path::PathBuf> {
    if !cfg!(target_os = "macos")
        || ["RTK_DB_PATH", "KEDVIO_ROOT", "XDG_DATA_HOME"]
            .iter()
            .any(|k| std::env::var_os(k).is_some())
    {
        return None;
    }
    let paths = KedvioPaths::new().ok()?;
    (binary == paths.tools.join("rtk/current/rtk"))
        .then(|| paths.root.join("rtk-sandbox-totals.json"))
}

/// Totals across every sandbox database generation, and the live database's days.
fn retained_sandbox_summary(
    binary: &Path,
    checkpoint: &Path,
) -> std::io::Result<(RtkGainValues, Vec<RtkDay>)> {
    use std::io::{Error, ErrorKind};
    if !checkpoint.exists() && sandbox_rtk_database(binary).is_none() {
        return Ok(Default::default());
    }
    let mut days = Vec::new();
    let mut state: SandboxRtkCheckpoint = match std::fs::read(checkpoint) {
        Ok(data) => serde_json::from_slice(&data)?,
        Err(e) if e.kind() == ErrorKind::NotFound => Default::default(),
        Err(e) => return Err(e),
    };
    if let Some(database) = sandbox_rtk_database(binary) {
        #[cfg(unix)]
        if let Some(id) = super::rtk_commands::database_id(&database)
            && let Some(main) = super::rtk_commands::default_database()
            && super::rtk_commands::database_id(&main) == Some(id)
        {
            return Ok((state.previous, days));
        }
        let generation_of = || -> std::io::Result<String> {
            let meta = database.metadata()?;
            #[cfg(unix)]
            let inode = std::os::unix::fs::MetadataExt::ino(&meta);
            #[cfg(not(unix))]
            let inode = 0;
            Ok(format!(
                "{}-{inode}",
                meta.created()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(Error::other)?
                    .as_nanos()
            ))
        };
        let now = super::rtk_commands::milliseconds(time::OffsetDateTime::now_utc());
        let generation = generation_of()?;
        let oldest = super::rtk_commands::oldest_command(&database);
        let output = run_rtk_command(binary, RTK_GAIN_ARGS, Some(&database))
            .ok_or_else(|| Error::other("RTK sandbox summary unavailable"))?;
        if generation != generation_of()? {
            return Err(Error::other("RTK database changed during snapshot"));
        }
        let gain = serde_json::from_slice::<RtkGainOutput>(&output)?;
        let summary = gain.summary;
        days = gain.daily;
        if generation != state.generation || summary != state.current {
            state.observe(generation, summary, oldest, now);
            crate::config::atomic_write(checkpoint, &serde_json::to_vec(&state)?)?;
        }
    }
    Ok((state.total(), days))
}

/// The summary and the per-day ledger. Per-command history is read separately, read-only and
/// only with `--include-rtk-commands`; see [`super::rtk_commands`].
const RTK_GAIN_ARGS: &[&str] = &["gain", "--daily", "--format", "json"];

fn run_rtk_gain(binary: &Path) -> Option<Vec<u8>> {
    run_rtk_command(binary, RTK_GAIN_ARGS, None)
}

#[cfg(target_os = "macos")]
pub(crate) fn sandbox_rtk_database(binary: &Path) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::MetadataExt;
    if ["RTK_DB_PATH", "KEDVIO_ROOT", "XDG_DATA_HOME"]
        .iter()
        .any(|key| std::env::var_os(key).is_some())
        || binary != KedvioPaths::new().ok()?.tools.join("rtk/current/rtk")
    {
        return None;
    }
    let output = Command::new("/usr/bin/getconf")
        .arg("DARWIN_USER_TEMP_DIR")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let root = Path::new(std::str::from_utf8(&output.stdout).ok()?.trim_end());
    let dir = root.join("kedvio-rtk");
    for path in [root, &dir] {
        let meta = std::fs::symlink_metadata(path).ok()?;
        if !meta.is_dir()
            || meta.mode() & 0o777 != 0o700
            || meta.uid() != rustix::process::getuid().as_raw()
        {
            return None;
        }
    }
    let db = dir.join("history.db");
    std::fs::symlink_metadata(&db).ok()?.is_file().then_some(db)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn sandbox_rtk_database(_: &Path) -> Option<std::path::PathBuf> {
    None
}

pub(crate) fn run_rtk_command(
    binary: &Path,
    args: &[&str],
    database: Option<&Path>,
) -> Option<Vec<u8>> {
    let mut command = Command::new(binary);
    if let Some(database) = database {
        command.env("RTK_DB_PATH", database);
    }
    command.args(args);
    output_within(&mut command, RTK_COMMAND_TIMEOUT, RTK_OUTPUT_LIMIT)
}

fn load_report_ledger(path: &std::path::Path) -> (SavingsLedgerStatus, MetricsLedger) {
    match MetricsLedger::checkpoint_snapshot(path) {
        Ok(ledger) if ledger.events.is_empty() && !path.exists() => {
            (SavingsLedgerStatus::Missing, ledger)
        }
        // Nothing readable is left, which isn't the same as a ledger without events.
        Ok(ledger) if ledger.events.is_empty() && ledger.skipped_lines > 0 => {
            (SavingsLedgerStatus::Corrupt, ledger)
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
    fn text_lists_rtk_estimates_and_names_the_missing_one() {
        let report = super::SavingsReport::from_events(&[]).with_rtk_summary(super::RtkSummary {
            status: RtkSummaryStatus::Available,
            estimated_input_tokens: Some(1_000),
            estimated_output_tokens: Some(200),
            estimated_tokens_saved: Some(800),
            average_savings_percent: None,
            ..super::RtkSummary::default()
        });
        let text = report.render_text();
        assert!(
            text.contains("\n  RTK estimated tokens saved: 800\n"),
            "{text}"
        );
        assert!(
            text.contains("\n  List price of RTK's tokens: $0.0024\n"),
            "{text}"
        );
        assert!(!text.contains("RTK estimated average savings:"), "{text}");
        assert!(text.contains(", RTK estimated average savings"), "{text}");
    }

    #[test]
    fn text_says_why_rtk_is_unavailable() {
        let report = super::SavingsReport::from_events(&[]).with_rtk_summary(super::RtkSummary {
            status: RtkSummaryStatus::Unavailable,
            ..super::RtkSummary::default()
        });
        let text = report.render_text();
        assert!(
            text.contains(
                "\n  RTK: unavailable (rtk gain failed or returned output Kedvio can't read)\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("RTK bytes saved (the rewrite hook has no output)"),
            "{text}"
        );
    }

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
            r#"[ "$*" = "gain --daily --format json" ] || exit 2
printf '%s' '{"summary":{"total_commands":12,"total_input":1000,"total_output":300,"total_saved":700,"avg_savings_pct":70.0},"daily":[{"date":"2026-12-02","commands":5,"input_tokens":400,"output_tokens":100,"saved_tokens":300,"savings_pct":75.0},{"date":"2026-12-01","commands":7,"input_tokens":600,"output_tokens":200,"saved_tokens":400,"savings_pct":66.7}],"by_command":[{"command":"private command text"}]}'"#,
        );

        let summary = load_rtk_summary(&binary);
        assert_eq!(summary.status, RtkSummaryStatus::Available);
        assert_eq!(summary.total_commands, Some(12));
        assert_eq!(summary.estimated_input_tokens, Some(1000));
        assert_eq!(summary.estimated_output_tokens, Some(300));
        assert_eq!(summary.estimated_tokens_saved, Some(700));
        assert_eq!(summary.average_savings_percent, Some(70.0));
        let dates: Vec<_> = summary.daily.iter().map(|day| day.date.as_str()).collect();
        assert_eq!(dates, ["2026-12-01", "2026-12-02"]);
        assert_eq!(summary.daily[1].saved_tokens, 300);
        let serialized = serde_json::to_string(&summary).unwrap();
        assert!(!serialized.contains("private command text"));
        assert!(!serialized.contains("daily_incomplete"));
    }

    #[cfg(unix)]
    #[test]
    fn checkpoint_lock_precedes_gain_and_missing_days_are_marked() {
        let directory = tempfile::tempdir().unwrap();
        let checkpoint = directory.path().join("checkpoint.json");
        let binary = fake_rtk(
            directory.path(),
            r#"touch "$0.called"
echo '{"summary":{"total_commands":1,"total_input":5,"total_output":2,"total_saved":3,"avg_savings_pct":60}}'"#,
        );
        let load = || super::load_rtk_summary_with_checkpoint(&binary, Some(&checkpoint));
        let lock =
            crate::state::lock::StateLock::acquire(&checkpoint.with_extension("lock")).unwrap();
        assert_eq!(load().status, RtkSummaryStatus::Unavailable);
        assert!(!binary.with_extension("called").exists());
        drop(lock);
        let state = super::SandboxRtkCheckpoint::default();
        std::fs::write(&checkpoint, serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(load()).unwrap()["daily_incomplete"],
            true
        );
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
            "dd if=/dev/zero bs=1048577 count=1 2>/dev/null",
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
                "printf '%s' \"$*\" > '{}'\nprintf '%s' '{{\"summary\":{{\"total_commands\":1,\"total_input\":4,\"total_output\":1,\"total_saved\":3,\"avg_savings_pct\":75.0}}}}'",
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
            false,
            super::DEFAULT_COST_PER_MILLION,
        )
        .unwrap();

        assert_eq!(
            std::fs::read_to_string(marker).unwrap(),
            "gain --daily --format json"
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
        && since.is_none_or(|value| instant(&event.timestamp) >= instant(value))
        && until.is_none_or(|value| instant(&event.timestamp) <= instant(value))
}

/// Aggregate values displayed by the savings report.
#[derive(Debug, Serialize)]
pub struct SavingsReport {
    /// Availability of the local ledger used to build this report.
    pub ledger_status: SavingsLedgerStatus,
    /// Damaged ledger lines left out of this report, whatever its filters; absent when zero.
    #[serde(skip_serializing_if = "is_zero")]
    pub ledger_skipped_lines: usize,
    /// Number of matching events.
    pub event_count: usize,
    /// Matching events before MCP tool calls and configuration compaction are left out; text
    /// output only, so the JSON shape doesn't change.
    #[serde(skip)]
    pub recorded_events: usize,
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
    /// Input the estimate is based on, for a percentage of it; not in the JSON.
    #[serde(skip)]
    pub estimated_input_tokens: Option<u64>,
    /// List price of the estimated tokens. Not a measured saving: caching and extra turns change a bill.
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
    /// RTK's own commands in the report window, labelled without arguments; only with
    /// `--include-rtk-commands`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtk_commands: Option<super::rtk_commands::RtkCommandReport>,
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
        let recorded_events = events.len();
        // Older configuration compaction records measured disk bytes, not model input, and MCP
        // tool calls record what a response added, not a saving. Keep both in the ledger while
        // excluding them from savings estimates.
        let events: Vec<_> = events
            .iter()
            .copied()
            .filter(|event| {
                event.source != "schema_compact"
                    && event.source != crate::metrics::tool_calls::SOURCE
            })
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
        let (estimated_input_tokens, estimated_tokens_saved) =
            estimate_tokens(events.iter().copied()).unzip();
        let estimated_usd_saved = estimated_tokens_saved
            .map(|tokens| (tokens as f64 / 1_000_000.0) * DEFAULT_COST_PER_MILLION);

        Self {
            ledger_status: if events.is_empty() {
                SavingsLedgerStatus::Empty
            } else {
                SavingsLedgerStatus::Available
            },
            ledger_skipped_lines: 0,
            event_count: events.len(),
            recorded_events,
            input_bytes,
            output_bytes,
            savings_ratio_percent,
            bytes_saved: None,
            estimated_tokens_saved,
            estimated_input_tokens,
            estimated_usd_saved,
            cost_per_million: DEFAULT_COST_PER_MILLION,
            measured_input_tokens,
            measured_output_tokens,
            failed_open_events: events.iter().filter(|event| event.failed_open).count(),
            rtk_bytes_saved: None,
            rtk_summary: RtkSummary::default(),
            rtk_commands: None,
        }
    }

    /// Sets the ledger availability classification attached to this report.
    pub fn with_ledger_status(mut self, status: SavingsLedgerStatus) -> Self {
        self.ledger_status = status;
        self
    }

    /// Sets how many damaged ledger lines were left out of this report.
    pub fn with_skipped_lines(mut self, lines: usize) -> Self {
        self.ledger_skipped_lines = lines;
        self
    }

    /// Overrides the cost per million tokens used for the list price.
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
        let mut text = self.render_summary_text();
        if let Some(report) = &self.rtk_commands {
            text.push_str(&report.render_text());
        }
        text
    }

    fn render_summary_text(&self) -> String {
        let mut lines = vec![
            "Kedvio savings report".to_string(),
            format!("Metrics file: {}", self.ledger_status.as_str()),
        ];
        if self.ledger_skipped_lines > 0 {
            lines.push(format!(
                "Damaged metrics lines skipped: {} (see `kedvio doctor`)",
                self.ledger_skipped_lines
            ));
        }
        lines.push(if self.recorded_events > self.event_count {
            format!(
                "Events: {} counted of {} recorded (MCP tool calls and configuration compaction aren't counted as savings)",
                self.event_count, self.recorded_events
            )
        } else {
            format!("Events: {}", self.event_count)
        });
        lines.push(format!(
            "Recorded input bytes (excluding RTK): {}",
            self.input_bytes
        ));
        lines.push(format!(
            "Recorded output bytes (excluding RTK): {}",
            self.output_bytes
        ));
        // Values that weren't measured are named once at the end instead of a line each.
        let mut missing = Vec::new();
        let mut line = |label: &str, value: Option<String>, lines: &mut Vec<String>| match value {
            Some(value) => lines.push(format!("{label}: {value}")),
            // Lower-case the first word for the list, but keep an acronym such as RTK or USD.
            None => missing.push(match label.split_once(' ') {
                Some((first, rest)) if first.chars().all(|c| c.is_ascii_uppercase()) => {
                    format!("{first} {rest}")
                }
                _ => {
                    let mut chars = label.chars();
                    chars.next().map_or_else(String::new, |first| {
                        first.to_lowercase().chain(chars).collect()
                    })
                }
            }),
        };
        line(
            "Savings ratio",
            self.savings_ratio_percent
                .map(|value| format!("{value:.1}%")),
            &mut lines,
        );
        line(
            "Estimated tokens saved",
            self.estimated_tokens_saved.map(|value| value.to_string()),
            &mut lines,
        );
        line(
            "List price of those tokens",
            self.estimated_usd_saved.map(|value| {
                format!(
                    "${value:.4} (@ ${:.2}/1M tokens; not a measured bill saving)",
                    self.cost_per_million
                )
            }),
            &mut lines,
        );
        match self.rtk_summary.status {
            RtkSummaryStatus::NotRequested => {
                lines.push("RTK: not requested (add --include-rtk)".into());
            }
            RtkSummaryStatus::Unavailable => lines.push(
                "RTK: unavailable (rtk gain failed or returned output Kedvio can't read)".into(),
            ),
            RtkSummaryStatus::Available => {
                lines.push("RTK summary (global; independent of Kedvio filters): available".into());
                let rtk = &self.rtk_summary;
                let count = |value: Option<u64>| value.map(|value| value.to_string());
                line(
                    "RTK estimated input tokens",
                    count(rtk.estimated_input_tokens),
                    &mut lines,
                );
                line(
                    "RTK estimated output tokens",
                    count(rtk.estimated_output_tokens),
                    &mut lines,
                );
                line(
                    "RTK estimated tokens saved",
                    count(rtk.estimated_tokens_saved),
                    &mut lines,
                );
                line(
                    "List price of RTK's tokens",
                    rtk.estimated_usd_saved.map(|value| format!("${value:.4}")),
                    &mut lines,
                );
                line(
                    "RTK estimated average savings",
                    rtk.average_savings_percent
                        .map(|value| format!("{value:.1}%")),
                    &mut lines,
                );
            }
        }
        let count = |value: Option<u64>| value.map(|value| value.to_string());
        line(
            "Measured input tokens",
            count(self.measured_input_tokens),
            &mut lines,
        );
        line(
            "Measured output tokens",
            count(self.measured_output_tokens),
            &mut lines,
        );
        lines.push(format!(
            "Continued after an error: {}",
            self.failed_open_events
        ));
        let mut not_measured = vec!["bytes saved (no validated output comparison)".to_string()];
        if self.rtk_summary.status != RtkSummaryStatus::NotRequested {
            not_measured.push("RTK bytes saved (the rewrite hook has no output)".into());
        }
        not_measured.extend(missing);
        lines.push(format!("Not measured: {}", not_measured.join(", ")));
        let mut text = lines[0].clone();
        for line in &lines[1..] {
            text.push_str("\n  ");
            text.push_str(line);
        }
        text.push('\n');
        text
    }

    /// Renders the machine-readable offline report as pretty JSON.
    pub fn render_json(&self) -> Result<String, KedvioError> {
        serde_json::to_string_pretty(self).map_err(|error| {
            KedvioError::Other(format!("failed to serialize savings report: {error}"))
        })
    }
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// Estimates the input tokens of these events and how many were saved: measured counts where an
/// event has both, and a quarter of the bytes for the rest. RTK events count only when measured.
pub(crate) fn estimate_tokens<'a>(
    events: impl IntoIterator<Item = &'a MetricEvent>,
) -> Option<(u64, u64)> {
    let (mut tokens, mut bytes) = (None, (0_u64, 0_u64));
    for event in events {
        if let (Some(input), Some(output)) =
            (event.measured_input_tokens, event.measured_output_tokens)
        {
            let (total_in, total_out) = tokens.unwrap_or((0_u64, 0_u64));
            tokens = Some((
                total_in.saturating_add(input),
                total_out.saturating_add(output),
            ));
        } else if event.source != "rtk" {
            bytes.0 = bytes.0.saturating_add(event.input_bytes);
            bytes.1 = bytes.1.saturating_add(event.output_bytes);
        }
    }
    if tokens.is_none() && bytes == (0, 0) {
        return None;
    }
    let (input, output) = tokens.unwrap_or_default();
    Some((
        input.saturating_add(bytes.0 / 4),
        input
            .saturating_sub(output)
            .saturating_add(bytes.0.saturating_sub(bytes.1) / 4),
    ))
}

fn aggregate_optional_counts(values: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    let mut measured = false;
    let total = values
        .flatten()
        .inspect(|_| measured = true)
        .fold(0_u64, u64::saturating_add);
    measured.then_some(total)
}

#[cfg(test)]
mod sandbox_checkpoint_tests {
    use super::*;
    #[test]
    fn repeated_reads_and_recreated_database_preserve_totals_once() -> serde_json::Result<()> {
        let mut checkpoint = SandboxRtkCheckpoint::default();
        for (generation, count) in [("one", 2), ("one", 2), ("one", 4), ("two", 1), ("two", 3)] {
            checkpoint.observe(
                generation.into(),
                RtkGainValues {
                    total_commands: count,
                    ..Default::default()
                },
                None,
                0,
            );
        }
        let saved = serde_json::to_vec(&checkpoint)?;
        let restored: SandboxRtkCheckpoint = serde_json::from_slice(&saved)?;
        assert_eq!(restored.total().total_commands, 7);
        Ok(())
    }

    #[test]
    fn a_copy_continues_history_and_a_new_database_adds_to_it() {
        let mut state = SandboxRtkCheckpoint::default();
        let mut seen = |generation: &str, commands, saved, oldest, now| {
            state.observe(
                generation.into(),
                RtkGainValues {
                    total_commands: commands,
                    total_saved: saved,
                    ..Default::default()
                },
                Some(oldest),
                now,
            );
            (state.total().total_commands, state.total().total_saved)
        };
        assert_eq!(seen("a", 10, 500, 100, 200), (10, 500));
        // A copy counts once, even when RTK now leaves large output out of its totals.
        assert_eq!(seen("b", 10, 400, 100, 300), (10, 400));
        // A new database counts on top, even when it is already the larger one.
        assert_eq!(seen("c", 15, 800, 310, 400), (25, 1_200));
        assert_eq!(seen("c", 16, 810, 310, 500), (26, 1_210));
        // An older copy put back loses nothing.
        assert_eq!(seen("d", 6, 300, 310, 600), (26, 1_210));
        assert_eq!(seen("d", 7, 310, 310, 700), (27, 1_220));
    }

    #[test]
    fn excluding_oversized_commands_is_not_a_database_reset() -> serde_json::Result<()> {
        // A checkpoint written before RTK reported `oversized_excluded`.
        let mut checkpoint: SandboxRtkCheckpoint = serde_json::from_str(
            r#"{"generation":"one","previous":{"total_commands":0,"total_input":0,"total_output":0,"total_saved":0,"avg_savings_pct":0.0},"current":{"total_commands":11,"total_input":500330,"total_output":1226,"total_saved":499104,"avg_savings_pct":99.7}}"#,
        )?;
        let after_upgrade = RtkGainValues {
            total_commands: 10,
            total_input: 330,
            total_output: 226,
            total_saved: 104,
            avg_savings_pct: 31.5,
            oversized_excluded: 1,
        };
        checkpoint.observe("one".into(), after_upgrade, None, 0);
        assert_eq!(checkpoint.total().total_commands, 10);
        assert_eq!(checkpoint.total().total_saved, 104);

        // Fewer recorded commands in the same file still means RTK's history was reset.
        checkpoint.observe(
            "one".into(),
            RtkGainValues {
                total_commands: 2,
                ..Default::default()
            },
            None,
            0,
        );
        assert_eq!(checkpoint.total().total_commands, 12);
        Ok(())
    }

    #[test]
    fn days_merge_by_date_drop_malformed_dates_and_keep_the_most_recent() {
        assert!(is_calendar_date("2024-02-29"));
        assert!(!is_calendar_date("2026-02-29"));
        assert!(!is_calendar_date("2026-04-31"));
        let day = |date: &str, saved| RtkDay {
            date: date.into(),
            commands: 1,
            saved_tokens: saved,
            ..Default::default()
        };
        let merged = merge_days(
            vec![day("2026-12-02", 5), day("not a date", 9)],
            vec![day("2026-12-02", 3), day("2026-12-01", 1)],
        );
        assert_eq!(
            merged,
            vec![
                RtkDay {
                    commands: 1,
                    ..day("2026-12-01", 1)
                },
                RtkDay {
                    commands: 2,
                    ..day("2026-12-02", 8)
                },
            ]
        );
        let many = (0..400)
            .map(|n| day(&format!("{:04}-01-01", 1600 + n), 1))
            .collect();
        let kept = merge_days(many, Vec::new());
        assert_eq!(kept.len(), RTK_DAILY_LIMIT);
        assert_eq!(kept[0].date, "1634-01-01");
    }
}
