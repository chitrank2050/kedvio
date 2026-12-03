//! Read-only view of RTK's own per-command history for `kedvio savings --include-rtk-commands`.
//!
//! RTK records every command it filters in a local SQLite database. This module opens that
//! database read-only, reduces each command to a short label (the program and, for a fixed set
//! of tools, its subcommand) and drops everything else: arguments, file names, project paths and
//! the original command text never leave this module and nothing is stored.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

use super::savings::RtkSummaryStatus;

/// Most recent commands a report lists; the ranking still covers every command in range.
pub const COMMAND_LIMIT: usize = 5000;
/// Rows read from one database before the scan stops, newest first.
const SCAN_LIMIT: usize = 200_000;
/// Labels the ranking keeps, by tokens saved.
pub const RANKING_LIMIT: usize = 25;
/// How long a read waits for RTK to finish writing.
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(250);

/// Tools whose second word is a subcommand worth naming (`git push`, `cargo test`).
const SUBCOMMAND_TOOLS: &[&str] = &[
    "brew", "bun", "cargo", "docker", "dotnet", "gh", "git", "go", "kubectl", "npm", "pip", "pip3",
    "pnpm", "poetry", "swift", "uv", "yarn",
];

/// RTK's commands in the report window, newest first, with a ranking by tokens saved.
#[derive(Debug, Default, Clone, Serialize)]
pub struct RtkCommandReport {
    /// Whether at least one RTK database could be read.
    pub status: RtkSummaryStatus,
    /// The most recent commands in range, newest first, at most [`COMMAND_LIMIT`].
    pub commands: Vec<RtkCommand>,
    /// Totals per label over every command in range, most tokens saved first.
    pub by_command: Vec<RtkCommandTotal>,
    /// Commands in range, including those past the list limit.
    pub total_commands: u64,
    /// Whether the list or the scan stopped at its limit.
    pub truncated: bool,
}

impl RtkCommandReport {
    /// The ranking as indented report lines; labels only, never arguments.
    pub fn render_text(&self) -> String {
        if self.status != RtkSummaryStatus::Available {
            return "  RTK commands: unavailable\n".into();
        }
        let mut text = format!(
            "  RTK commands in range: {}{}\n",
            self.total_commands,
            if self.truncated {
                " (list truncated)"
            } else {
                ""
            }
        );
        for total in self.by_command.iter().take(10) {
            text.push_str(&format!(
                "    {:<24} {:>6} runs  {:>10} tokens saved\n",
                total.label, total.commands, total.saved_tokens
            ));
        }
        text
    }
}

/// One command RTK filtered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RtkCommand {
    /// When RTK recorded the command, UTC RFC 3339.
    pub timestamp: String,
    /// Program and, for known tools, subcommand; never arguments.
    pub label: String,
    /// Coarse category of the label (`git`, `cargo`, `search` …).
    pub category: &'static str,
    /// RTK's estimate of tokens before filtering.
    pub input_tokens: u64,
    /// RTK's estimate of tokens after filtering.
    pub output_tokens: u64,
    /// RTK's estimate of tokens kept out of the model.
    pub saved_tokens: u64,
    /// How long the command ran, when RTK recorded it.
    pub duration_ms: u64,
    /// Recorded in Kedvio's private Codex sandbox database rather than RTK's own.
    pub codex_sandbox: bool,
}

/// Totals for one label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RtkCommandTotal {
    /// The label these commands share.
    pub label: String,
    /// Coarse category of the label.
    pub category: &'static str,
    /// Commands with this label.
    pub commands: u64,
    /// Summed input estimate.
    pub input_tokens: u64,
    /// Summed output estimate.
    pub output_tokens: u64,
    /// Summed tokens saved.
    pub saved_tokens: u64,
}

/// A database to read and whether it is the Codex sandbox one.
#[derive(Debug, Clone)]
pub struct RtkDatabase {
    /// Path to `history.db`.
    pub path: PathBuf,
    /// Kedvio's private Codex sandbox database.
    pub codex_sandbox: bool,
}

/// The databases RTK writes for this user: `RTK_DB_PATH` when set, otherwise RTK's default
/// location, plus Kedvio's private Codex sandbox database for the managed binary. An isolated
/// Kedvio root without an explicit database reads nothing.
pub fn databases(binary: &Path) -> Vec<RtkDatabase> {
    if let Some(explicit) = std::env::var_os("RTK_DB_PATH") {
        return vec![RtkDatabase {
            path: PathBuf::from(explicit),
            codex_sandbox: false,
        }];
    }
    let mut found = Vec::new();
    if std::env::var_os("KEDVIO_ROOT").is_none() {
        let data = match std::env::var_os("XDG_DATA_HOME") {
            Some(dir) => Some(PathBuf::from(dir)),
            None => directories::BaseDirs::new().map(|dirs| dirs.data_dir().to_path_buf()),
        };
        if let Some(data) = data {
            found.push(RtkDatabase {
                path: data.join("rtk/history.db"),
                codex_sandbox: false,
            });
        }
    }
    if let Some(path) = super::savings::sandbox_rtk_database(binary) {
        found.push(RtkDatabase {
            path,
            codex_sandbox: true,
        });
    }
    found
}

/// Reads `databases` read-only and keeps commands recorded within `since..=until`
/// (RFC 3339, inclusive). A missing or unreadable database is skipped; the report is
/// unavailable only when none could be read.
pub fn load(
    databases: &[RtkDatabase],
    since: Option<&str>,
    until: Option<&str>,
) -> RtkCommandReport {
    let bound =
        |value: Option<&str>| value.and_then(|text| OffsetDateTime::parse(text, &Rfc3339).ok());
    let (since, until) = (bound(since), bound(until));
    let mut read_any = false;
    let mut truncated = false;
    let mut commands = Vec::new();
    for database in databases {
        match read_database(database, since, until) {
            Ok((rows, stopped)) => {
                read_any = true;
                truncated |= stopped;
                commands.extend(rows);
            }
            Err(_) => continue,
        }
    }
    if !read_any {
        return RtkCommandReport {
            status: RtkSummaryStatus::Unavailable,
            ..Default::default()
        };
    }
    commands.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    let by_command = rank(&commands);
    let total_commands = commands.len() as u64;
    truncated |= commands.len() > COMMAND_LIMIT;
    commands.truncate(COMMAND_LIMIT);
    RtkCommandReport {
        status: RtkSummaryStatus::Available,
        commands,
        by_command,
        total_commands,
        truncated,
    }
}

fn read_database(
    database: &RtkDatabase,
    since: Option<OffsetDateTime>,
    until: Option<OffsetDateTime>,
) -> rusqlite::Result<(Vec<RtkCommand>, bool)> {
    let meta = std::fs::symlink_metadata(&database.path)
        .map_err(|_| rusqlite::Error::InvalidPath(database.path.clone()))?;
    if !meta.is_file() {
        return Err(rusqlite::Error::InvalidPath(database.path.clone()));
    }
    let connection = Connection::open_with_flags(
        &database.path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "query_only", true)?;
    // Older RTK databases predate the duration column.
    let has_duration = connection
        .prepare("SELECT 1 FROM pragma_table_info('commands') WHERE name = 'exec_time_ms'")?
        .exists([])?;
    let duration = if has_duration {
        "COALESCE(exec_time_ms, 0)"
    } else {
        "0"
    };
    let mut statement = connection.prepare(&format!(
        "SELECT timestamp, rtk_cmd, input_tokens, output_tokens, saved_tokens, {duration} \
         FROM commands ORDER BY timestamp DESC"
    ))?;
    let mut rows = statement.query([])?;
    let mut commands = Vec::new();
    let mut scanned = 0;
    while let Some(row) = rows.next()? {
        scanned += 1;
        if scanned > SCAN_LIMIT {
            return Ok((commands, true));
        }
        let Ok(recorded) = row.get::<_, String>(0) else {
            continue;
        };
        let Ok(at) = OffsetDateTime::parse(&recorded, &Rfc3339) else {
            continue;
        };
        if until.is_some_and(|end| at > end) {
            continue;
        }
        if since.is_some_and(|start| at < start) {
            continue;
        }
        let command: String = row.get(1).unwrap_or_default();
        let count = |index: usize| {
            row.get::<_, i64>(index)
                .ok()
                .and_then(|v| u64::try_from(v).ok())
                .unwrap_or(0)
        };
        let label = command_label(&command);
        let Ok(timestamp) = at.to_offset(UtcOffset::UTC).format(&Rfc3339) else {
            continue;
        };
        commands.push(RtkCommand {
            timestamp,
            category: crate::metrics::command_category(&label),
            label,
            input_tokens: count(2),
            output_tokens: count(3),
            saved_tokens: count(4),
            duration_ms: count(5),
            codex_sandbox: database.codex_sandbox,
        });
    }
    Ok((commands, false))
}

fn rank(commands: &[RtkCommand]) -> Vec<RtkCommandTotal> {
    let mut totals: Vec<RtkCommandTotal> = Vec::new();
    for command in commands {
        let total = match totals.iter_mut().find(|total| total.label == command.label) {
            Some(total) => total,
            None => {
                totals.push(RtkCommandTotal {
                    label: command.label.clone(),
                    category: command.category,
                    commands: 0,
                    input_tokens: 0,
                    output_tokens: 0,
                    saved_tokens: 0,
                });
                let last = totals.len() - 1;
                &mut totals[last]
            }
        };
        total.commands += 1;
        total.input_tokens = total.input_tokens.saturating_add(command.input_tokens);
        total.output_tokens = total.output_tokens.saturating_add(command.output_tokens);
        total.saved_tokens = total.saved_tokens.saturating_add(command.saved_tokens);
    }
    totals.sort_by(|a, b| {
        b.saved_tokens
            .cmp(&a.saved_tokens)
            .then_with(|| a.label.cmp(&b.label))
    });
    totals.truncate(RANKING_LIMIT);
    totals
}

/// Reduces a recorded command to its program and, for a fixed set of tools, subcommand.
/// Anything that is not a plain lowercase word (paths, flags, file names, quoted text) is
/// dropped, so arguments never appear; an unrecognisable program becomes `other`.
pub fn command_label(command: &str) -> String {
    let mut words = command.split_whitespace();
    let mut program = words.next().unwrap_or_default();
    if program == "rtk" || program.ends_with("/rtk") || program.ends_with("/rtk-bin") {
        program = words.next().unwrap_or_default();
    }
    if !is_word(program, 32) {
        return "other".into();
    }
    if SUBCOMMAND_TOOLS.contains(&program)
        && let Some(sub) = words.next().filter(|sub| is_word(sub, 24))
    {
        return format!("{program} {sub}");
    }
    program.to_string()
}

fn is_word(text: &str, max: usize) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && text.len() <= max
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::command_label;

    #[test]
    fn labels_keep_program_and_known_subcommand_only() {
        assert_eq!(command_label("rtk git push -q origin main"), "git push");
        assert_eq!(command_label("rtk cargo test --locked"), "cargo test");
        assert_eq!(command_label("rtk cat secrets.txt"), "cat");
        assert_eq!(command_label("rtk read /Users/me/project/notes.md"), "read");
        assert_eq!(command_label("rtk ./deploy.sh --prod"), "other");
        assert_eq!(command_label("rtk git /tmp/x"), "git");
        assert_eq!(command_label("rtk cargo +nightly test"), "cargo");
        assert_eq!(command_label("rtk npm run build:prod"), "npm run");
        assert_eq!(command_label("rtk mytool subcommand"), "mytool");
        assert_eq!(command_label(""), "other");
        assert_eq!(command_label("rtk"), "other");
        assert_eq!(command_label("rtk GIT status"), "other");
    }
}
