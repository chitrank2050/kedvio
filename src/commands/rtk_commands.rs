//! Read-only view of RTK's own per-command history for `kedvio savings --include-rtk-commands`.
//!
//! RTK records every command it filters in a local SQLite database. This module opens that
//! database read-only, reduces each command to a short label and drops everything else. A label
//! names only programs and subcommands from fixed lists below; any other word becomes `other`,
//! so arguments, script and alias names, file names, project paths and the original command text
//! never leave this module, and nothing is stored.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

use super::savings::RtkSummaryStatus;

/// Most recent commands a report lists; the ranking covers every command scanned.
pub const COMMAND_LIMIT: usize = 5000;
/// Rows in the window read from one database before the scan stops, newest first.
const SCAN_LIMIT: usize = 200_000;
/// Labels the ranking keeps, by tokens saved.
pub const RANKING_LIMIT: usize = 25;
/// How long a read waits for RTK to finish writing.
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(250);
/// RTK's `HEADLINE_INPUT_CAP_TOKENS`: commands with more input tokens than this stay in its
/// history but out of its totals. A command at exactly this size still counts.
const RTK_INPUT_LIMIT: u64 = 7_500;
/// First RTK release that applies [`RTK_INPUT_LIMIT`]; earlier ones count every command.
const RTK_INPUT_LIMIT_SINCE: semver::Version = semver::Version::new(1, 0, 0);

/// Programs a label may name. Anything else, including private tools and scripts, is `other`.
const PROGRAMS: &[&str] = &[
    "awk",
    "brew",
    "bun",
    "cargo",
    "cat",
    "curl",
    "diff",
    "docker",
    "dotnet",
    "eslint",
    "find",
    "gh",
    "git",
    "go",
    "gradle",
    "grep",
    "head",
    "jest",
    "jq",
    "kubectl",
    "less",
    "ls",
    "make",
    "mvn",
    "mypy",
    "next",
    "node",
    "npm",
    "npx",
    "pip",
    "pip3",
    "playwright",
    "pnpm",
    "poetry",
    "prettier",
    "prisma",
    "pytest",
    "python",
    "python3",
    "read",
    "rg",
    "ruff",
    "sed",
    "swift",
    "tail",
    "tree",
    "tsc",
    "uv",
    "vitest",
    "wc",
    "wget",
    "xcodebuild",
    "yarn",
];

/// Subcommands a label may name per tool; any other second word is dropped, because for these
/// tools it can be a script, alias or custom command name.
const SUBCOMMANDS: &[(&str, &[&str])] = &[
    (
        "brew",
        &[
            "info", "install", "list", "outdated", "search", "update", "upgrade",
        ],
    ),
    ("bun", &["add", "build", "install", "remove", "run", "test"]),
    (
        "cargo",
        &[
            "add", "bench", "build", "check", "clean", "clippy", "doc", "fmt", "install",
            "metadata", "nextest", "publish", "remove", "run", "test", "tree", "update",
        ],
    ),
    (
        "docker",
        &[
            "build", "compose", "exec", "images", "logs", "ps", "pull", "push", "run",
        ],
    ),
    ("dotnet", &["build", "restore", "run", "test"]),
    (
        "gh",
        &["api", "issue", "pr", "release", "repo", "run", "workflow"],
    ),
    (
        "git",
        &[
            "add",
            "blame",
            "branch",
            "checkout",
            "cherry-pick",
            "clone",
            "commit",
            "diff",
            "fetch",
            "grep",
            "log",
            "ls-files",
            "merge",
            "pull",
            "push",
            "rebase",
            "remote",
            "reset",
            "restore",
            "rev-parse",
            "revert",
            "show",
            "stash",
            "status",
            "switch",
            "tag",
            "worktree",
        ],
    ),
    (
        "go",
        &[
            "build", "fmt", "get", "install", "list", "mod", "run", "test", "vet",
        ],
    ),
    (
        "kubectl",
        &["apply", "delete", "describe", "exec", "get", "logs"],
    ),
    (
        "npm",
        &[
            "audit", "ci", "exec", "install", "list", "outdated", "run", "test", "update",
        ],
    ),
    ("pip", &["install", "list", "show", "uninstall"]),
    ("pip3", &["install", "list", "show", "uninstall"]),
    (
        "pnpm",
        &[
            "add", "exec", "install", "list", "outdated", "remove", "run", "test", "update",
        ],
    ),
    (
        "poetry",
        &["add", "install", "lock", "remove", "run", "show", "update"],
    ),
    ("swift", &["build", "package", "run", "test"]),
    ("uv", &["add", "lock", "pip", "remove", "run", "sync"]),
    (
        "yarn",
        &["add", "install", "remove", "run", "test", "upgrade"],
    ),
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
    /// Whether a database, or a record in one, could not be read.
    pub partial: bool,
    /// Whether the scan stopped before counting all commands.
    pub scan_truncated: bool,
}

impl RtkCommandReport {
    /// The ranking as indented report lines; labels only, never arguments.
    pub fn render_text(&self) -> String {
        if self.status != RtkSummaryStatus::Available {
            return if self.partial {
                "  RTK commands: unavailable (partial history)\n".into()
            } else {
                "  RTK commands: unavailable\n".into()
            };
        }
        let mut text = format!(
            "  RTK commands in range: {}{}{}\n",
            if self.scan_truncated { "at least " } else { "" },
            self.total_commands,
            if self.scan_truncated {
                " (scan limit reached)"
            } else if self.truncated {
                " (list truncated)"
            } else {
                ""
            }
        );
        if self.partial {
            text.push_str("  Partial history. Some of RTK's records could not be read.\n");
        }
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
    /// RTK's estimate of tokens kept out of the model; zero when filtering made output larger.
    pub saved_tokens: u64,
    /// How long the command ran; missing when RTK did not record it.
    pub duration_ms: Option<u64>,
    /// Recorded in Kedvio's private Codex sandbox database rather than RTK's own.
    pub codex_sandbox: bool,
    /// The installed RTK leaves this command out of its totals, so the token sums in
    /// [`RtkCommandReport::by_command`] do too. The sizes above are still the recorded ones.
    pub excluded_from_totals: bool,
    #[serde(skip)]
    recorded: OffsetDateTime,
    /// Savings as RTK recorded them: negative when filtering made the output larger.
    #[serde(skip)]
    net_saved: i64,
}

/// Totals for one label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RtkCommandTotal {
    /// The label these commands share.
    pub label: String,
    /// Coarse category of the label.
    pub category: &'static str,
    /// Commands with this label, including those left out of the token sums.
    pub commands: u64,
    /// Summed input estimate, without commands RTK leaves out of its totals.
    pub input_tokens: u64,
    /// Summed output estimate, without commands RTK leaves out of its totals.
    pub output_tokens: u64,
    /// Summed tokens saved, without commands RTK leaves out of its totals.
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

/// The databases RTK writes for this user, in RTK's order: `RTK_DB_PATH`, else the
/// `[tracking] database_path` in RTK's config, else RTK's default data location; plus Kedvio's
/// private Codex sandbox database for the managed binary. An isolated Kedvio root reads only an
/// explicit `RTK_DB_PATH`. A symlinked database is not followed.
pub fn databases(binary: &Path) -> Vec<RtkDatabase> {
    if let Some(explicit) = std::env::var_os("RTK_DB_PATH") {
        return vec![RtkDatabase {
            path: PathBuf::from(explicit),
            codex_sandbox: false,
        }];
    }
    let mut found = Vec::new();
    if std::env::var_os("KEDVIO_ROOT").is_none()
        && let Some(path) = default_database()
    {
        found.push(RtkDatabase {
            path,
            codex_sandbox: false,
        });
    }
    if let Some(path) = super::savings::sandbox_rtk_database(binary) {
        found.push(RtkDatabase {
            path,
            codex_sandbox: true,
        });
    }
    found
}

/// Identifies a database even when two paths are hard links.
#[cfg(unix)]
pub(super) fn database_id(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = path.metadata().ok()?;
    meta.is_file().then(|| (meta.dev(), meta.ino()))
}

/// RTK's own database: its configured path, or `<data dir>/rtk/history.db`. On Linux the data
/// dir honours `XDG_DATA_HOME`; macOS always uses Application Support.
pub(super) fn default_database() -> Option<PathBuf> {
    let dirs = directories::BaseDirs::new()?;
    let config = if cfg!(target_os = "macos") {
        dirs.data_dir().join("rtk/config.toml")
    } else {
        dirs.config_dir().join("rtk/config.toml")
    };
    let configured = std::fs::read_to_string(config)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| {
            table
                .get("tracking")?
                .get("database_path")?
                .as_str()
                .map(PathBuf::from)
        })
        .filter(|path| path.is_absolute());
    if configured.is_some() {
        return configured;
    }
    let data = match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) if cfg!(target_os = "linux") => PathBuf::from(dir),
        _ => dirs.data_local_dir().to_path_buf(),
    };
    Some(data.join("rtk/history.db"))
}

/// The input size above which the RTK at `binary` leaves a command out of its totals, or `None`
/// when it counts every command or its version cannot be read. RTK applies the limit when it
/// reports, not when it records, so the installed release decides for old rows too.
pub fn input_limit(binary: &Path) -> Option<u64> {
    let output = super::savings::run_rtk_command(binary, &["--version"], None)?;
    let version = std::str::from_utf8(&output)
        .ok()?
        .split_whitespace()
        .find_map(|word| semver::Version::parse(word.trim_start_matches('v')).ok())?;
    (version >= RTK_INPUT_LIMIT_SINCE).then_some(RTK_INPUT_LIMIT)
}

/// Reads `databases` read-only and keeps commands recorded within `since..=until`
/// (RFC 3339, inclusive). A missing or unreadable database is skipped; the report is
/// unavailable only when none could be read. Commands above `input_limit` are marked as
/// excluded from RTK's totals; see [`input_limit`].
pub fn load(
    databases: &[RtkDatabase],
    since: Option<&str>,
    until: Option<&str>,
    input_limit: Option<u64>,
) -> RtkCommandReport {
    let bound =
        |value: Option<&str>| value.and_then(|text| OffsetDateTime::parse(text, &Rfc3339).ok());
    let (since, until) = (bound(since), bound(until));
    let mut read_any = false;
    let mut scan_truncated = false;
    let mut partial = false;
    #[cfg(unix)]
    let mut seen = std::collections::HashSet::new();
    let mut commands = Vec::new();
    for database in databases {
        #[cfg(unix)]
        let id = database_id(&database.path);
        #[cfg(unix)]
        if id.is_some_and(|id| seen.contains(&id)) {
            continue;
        }
        if let Ok((rows, stopped, unreadable)) = read_database(database, since, until, input_limit)
        {
            #[cfg(unix)]
            if let Some(id) = id {
                seen.insert(id);
            }
            read_any = true;
            scan_truncated |= stopped;
            partial |= unreadable;
            commands.extend(rows);
        } else if database.path.try_exists().unwrap_or(true) {
            partial = true;
        }
    }
    if !read_any {
        return RtkCommandReport {
            status: RtkSummaryStatus::Unavailable,
            partial,
            ..Default::default()
        };
    }
    commands.sort_by_key(|command| std::cmp::Reverse(command.recorded));
    let by_command = rank(&commands);
    let total_commands = commands.len() as u64;
    let truncated = scan_truncated || commands.len() > COMMAND_LIMIT;
    commands.truncate(COMMAND_LIMIT);
    RtkCommandReport {
        status: RtkSummaryStatus::Available,
        commands,
        by_command,
        total_commands,
        truncated,
        partial,
        scan_truncated,
    }
}

/// Opens `path` without writing anything beside it. A rollback-journal database is read with a
/// plain read-only connection. A write-ahead-log database whose `-wal` file is present is being
/// used by RTK, so the reader joins its existing shared-memory index; with no `-wal` file
/// everything is in the main file and it is read as immutable, which creates no `-wal`/`-shm`.
fn open_read_only(path: &Path) -> rusqlite::Result<Connection> {
    let invalid = || rusqlite::Error::InvalidPath(path.to_path_buf());
    if !std::fs::symlink_metadata(path)
        .map_err(|_| invalid())?
        .is_file()
    {
        return Err(invalid());
    }
    let mut header = [0u8; 20];
    let wal_mode = std::fs::File::open(path)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut header))
        .is_ok_and(|()| header[18] == 2 && header[19] == 2);
    let mut sidecar = path.as_os_str().to_os_string();
    sidecar.push("-wal");
    let live_log = Path::new(&sidecar).exists();
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let uri = |immutable: bool| -> rusqlite::Result<String> {
        let text = path.to_str().ok_or_else(invalid)?;
        let escaped: String = text
            .chars()
            .map(|c| match c {
                '?' => "%3f".to_string(),
                '#' => "%23".to_string(),
                '%' => "%25".to_string(),
                other => other.to_string(),
            })
            .collect();
        Ok(format!(
            "file:{escaped}?mode=ro{}",
            if immutable { "&immutable=1" } else { "" }
        ))
    };
    let connection = Connection::open_with_flags(uri(wal_mode && !live_log)?, flags)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "query_only", true)?;
    Ok(connection)
}

/// Unix time in milliseconds.
pub(super) fn milliseconds(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

/// When the first command `database` still holds ran, as Unix time in milliseconds.
pub(super) fn oldest_command(database: &Path) -> Option<i64> {
    let connection = open_read_only(database).ok()?;
    let oldest: String = connection
        .query_row("SELECT MIN(timestamp) FROM commands", [], |row| row.get(0))
        .ok()?;
    Some(milliseconds(OffsetDateTime::parse(&oldest, &Rfc3339).ok()?))
}

/// The commands, whether the scan stopped at its limit, and whether a row could not be read.
fn read_database(
    database: &RtkDatabase,
    since: Option<OffsetDateTime>,
    until: Option<OffsetDateTime>,
    input_limit: Option<u64>,
) -> rusqlite::Result<(Vec<RtkCommand>, bool, bool)> {
    let connection = open_read_only(&database.path)?;
    // Older RTK databases predate the duration column.
    let has_duration = connection
        .prepare("SELECT 1 FROM pragma_table_info('commands') WHERE name = 'exec_time_ms'")?
        .exists([])?;
    let duration = if has_duration { "exec_time_ms" } else { "NULL" };
    // RTK writes UTC timestamps, so a text range uses its index; a day's margin keeps rows
    // written with another offset, and the exact window is applied after parsing.
    let margin = time::Duration::days(1);
    let text = |at: Option<OffsetDateTime>, shift: time::Duration, fallback: &str| {
        at.and_then(|at| (at + shift).to_offset(UtcOffset::UTC).format(&Rfc3339).ok())
            .unwrap_or_else(|| fallback.to_string())
    };
    let low = text(since, -margin, "");
    let high = text(until, margin, "\u{10FFFF}");
    let mut statement = connection.prepare(&format!(
        "SELECT timestamp, rtk_cmd, input_tokens, output_tokens, saved_tokens, {duration} \
         FROM commands WHERE timestamp >= ?1 AND timestamp <= ?2 ORDER BY timestamp DESC"
    ))?;
    let mut rows = statement.query([low, high])?;
    let mut commands = Vec::new();
    let mut kept = 0;
    let mut unreadable = false;
    while let Some(row) = rows.next()? {
        let Ok(recorded) = row.get::<_, String>(0) else {
            unreadable = true;
            continue;
        };
        let Ok(at) = OffsetDateTime::parse(&recorded, &Rfc3339) else {
            unreadable = true;
            continue;
        };
        if until.is_some_and(|end| at > end) || since.is_some_and(|start| at < start) {
            continue;
        }
        if (2..=4).any(|column| row.get::<_, i64>(column).is_err()) {
            unreadable = true;
            continue;
        }
        kept += 1;
        if kept > SCAN_LIMIT {
            return Ok((commands, true, unreadable));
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
        let input_tokens = count(2);
        commands.push(RtkCommand {
            timestamp,
            category: crate::metrics::command_category(&label),
            label,
            input_tokens,
            output_tokens: count(3),
            saved_tokens: count(4),
            duration_ms: row
                .get::<_, i64>(5)
                .ok()
                .and_then(|v| u64::try_from(v).ok()),
            codex_sandbox: database.codex_sandbox,
            excluded_from_totals: input_limit.is_some_and(|limit| input_tokens > limit),
            recorded: at,
            net_saved: row.get(4).unwrap_or(0),
        });
    }
    Ok((commands, false, unreadable))
}

/// Sums commands per label. Like RTK's daily totals, savings are net of commands whose output
/// grew, and a label that is negative overall shows zero.
fn rank(commands: &[RtkCommand]) -> Vec<RtkCommandTotal> {
    let mut totals: Vec<RtkCommandTotal> = Vec::new();
    let mut net_saved: Vec<i64> = Vec::new();
    for command in commands {
        let index = match totals.iter().position(|total| total.label == command.label) {
            Some(index) => index,
            None => {
                totals.push(RtkCommandTotal {
                    label: command.label.clone(),
                    category: command.category,
                    commands: 0,
                    input_tokens: 0,
                    output_tokens: 0,
                    saved_tokens: 0,
                });
                net_saved.push(0);
                totals.len() - 1
            }
        };
        let total = &mut totals[index];
        total.commands += 1;
        if command.excluded_from_totals {
            continue;
        }
        total.input_tokens = total.input_tokens.saturating_add(command.input_tokens);
        total.output_tokens = total.output_tokens.saturating_add(command.output_tokens);
        net_saved[index] = net_saved[index].saturating_add(command.net_saved);
    }
    for (total, net) in totals.iter_mut().zip(net_saved) {
        total.saved_tokens = u64::try_from(net).unwrap_or(0);
    }
    totals.sort_by(|a, b| {
        b.saved_tokens
            .cmp(&a.saved_tokens)
            .then_with(|| a.label.cmp(&b.label))
    });
    totals.truncate(RANKING_LIMIT);
    totals
}

/// Reduces a recorded command to a label from fixed lists: a known program, plus a known
/// subcommand for tools that have them. RTK's own prefixes (`rtk`, `rtk:<kind>`, `fallback:`)
/// are skipped. Any other program is `other`, and any other second word is dropped.
pub fn command_label(command: &str) -> String {
    let mut words = command.split_whitespace().peekable();
    while let Some(word) = words.peek() {
        let rtk = *word == "rtk"
            || word.starts_with("rtk:")
            || word.ends_with("/rtk")
            || word.ends_with("/rtk-bin");
        if rtk || *word == "fallback:" {
            words.next();
        } else {
            break;
        }
    }
    let Some(program) = words
        .next()
        .and_then(|word| PROGRAMS.iter().find(|known| **known == word))
    else {
        return "other".into();
    };
    let sub = SUBCOMMANDS
        .iter()
        .find(|(tool, _)| tool == program)
        .and_then(|(_, subs)| {
            let next = words.next()?;
            subs.iter().find(|known| **known == next)
        });
    match sub {
        Some(sub) => format!("{program} {sub}"),
        None => (*program).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::command_label;

    #[test]
    fn labels_keep_known_programs_and_subcommands_only() {
        assert_eq!(command_label("rtk git push -q origin main"), "git push");
        assert_eq!(command_label("rtk cargo test --locked"), "cargo test");
        assert_eq!(command_label("rtk cat secrets.txt"), "cat");
        assert_eq!(command_label("rtk read /Users/me/project/notes.md"), "read");
        assert_eq!(command_label("rtk ./deploy.sh --prod"), "other");
        assert_eq!(command_label("rtk git /tmp/x"), "git");
        assert_eq!(command_label("rtk cargo +nightly test"), "cargo");
        assert_eq!(command_label("rtk npm run build:prod"), "npm run");
        assert_eq!(command_label("rtk yarn deploy-acme-prod"), "yarn");
        assert_eq!(command_label("rtk pnpm private-script"), "pnpm");
        assert_eq!(command_label("rtk git ghp_abcdef1234567890abcd"), "git");
        assert_eq!(command_label("rtk cargo my-custom-cmd"), "cargo");
        assert_eq!(command_label("rtk acme-secret-tool x"), "other");
        assert_eq!(command_label("rtk FOO=secret git push"), "other");
        assert_eq!(
            command_label("rtk fallback: git status --short"),
            "git status"
        );
        assert_eq!(command_label("rtk:toml swift build"), "swift build");
        assert_eq!(command_label("/opt/bin/rtk ls -la"), "ls");
        assert_eq!(command_label(""), "other");
        assert_eq!(command_label("rtk"), "other");
        assert_eq!(command_label("rtk GIT status"), "other");
    }
}
