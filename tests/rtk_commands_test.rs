//! `kedvio savings --include-rtk-commands`: RTK's command history read-only, labelled without
//! arguments, bounded by the report window and fail-open.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

fn fixture(path: &Path, with_duration: bool) {
    let connection = rusqlite::Connection::open(path).unwrap();
    let duration = if with_duration {
        ", exec_time_ms INTEGER DEFAULT 0"
    } else {
        ""
    };
    connection
        .execute_batch(&format!(
            "CREATE TABLE commands (id INTEGER PRIMARY KEY, timestamp TEXT NOT NULL, \
             original_cmd TEXT NOT NULL, rtk_cmd TEXT NOT NULL, input_tokens INTEGER NOT NULL, \
             output_tokens INTEGER NOT NULL, saved_tokens INTEGER NOT NULL, \
             savings_pct REAL NOT NULL{duration}, project_path TEXT DEFAULT '');"
        ))
        .unwrap();
    let rows: &[(&str, &str, i64, i64, i64)] = &[
        (
            "2026-12-01T10:00:00.5+00:00",
            "rtk cargo test --test secret_suite",
            1000,
            100,
            900,
        ),
        ("2026-12-01T11:00:00+00:00", "rtk cargo test", 500, 100, 400),
        (
            "2026-12-02T09:00:00+00:00",
            "rtk cat /Users/someone/private/notes.txt",
            80,
            40,
            40,
        ),
        (
            "2026-12-02T09:30:00+00:00",
            "rtk git commit -m 'token=hunter2'",
            30,
            20,
            10,
        ),
        (
            "2026-12-02T10:00:00+00:00",
            "rtk ./deploy.sh --prod",
            10,
            10,
            0,
        ),
        ("2026-11-01T00:00:00+00:00", "rtk ls", 50, 10, 40),
        ("not a time", "rtk ls", 50, 10, 40),
        ("2026-12-02T11:00:00+00:00", "rtk grep x", -5, 3, -2),
    ];
    for (at, command, input, output, saved) in rows {
        let columns = if with_duration { ", exec_time_ms" } else { "" };
        let values = if with_duration { ", 1500" } else { "" };
        connection
            .execute(
                &format!(
                    "INSERT INTO commands (timestamp, original_cmd, rtk_cmd, input_tokens, \
                     output_tokens, saved_tokens, savings_pct, project_path{columns}) \
                     VALUES (?1, ?2, ?2, ?3, ?4, ?5, 0, '/Users/someone/project'{values})"
                ),
                rusqlite::params![at, command, input, output, saved],
            )
            .unwrap();
    }
}

fn savings(root: &Path, database: Option<&Path>, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
    command
        .env("KEDVIO_ROOT", root)
        .env_remove("RTK_DB_PATH")
        .env_remove("XDG_DATA_HOME");
    if let Some(database) = database {
        command.env("RTK_DB_PATH", database);
    }
    command.arg("savings").args(args).output().unwrap()
}

fn json(output: &std::process::Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn lists_commands_in_range_with_labels_only_and_ranks_them() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    fixture(&database, true);
    let output = savings(
        temp.path(),
        Some(&database),
        &[
            "--json",
            "--include-rtk-commands",
            "--since",
            "2026-11-30T00:00:00Z",
        ],
    );
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    for secret in [
        "secret_suite",
        "hunter2",
        "notes.txt",
        "/Users/someone",
        "deploy.sh",
        "--prod",
    ] {
        assert!(!stdout.contains(secret), "{secret} leaked: {stdout}");
    }
    let report = json(&output)["rtk_commands"].clone();
    assert_eq!(report["status"], "available");
    assert_eq!(report["total_commands"], 6);
    assert_eq!(report["truncated"], false);
    let commands = report["commands"].as_array().unwrap();
    assert_eq!(commands[0]["label"], "grep");
    assert_eq!(
        commands[0]["input_tokens"], 0,
        "negative counts read as zero"
    );
    assert_eq!(commands[0]["timestamp"], "2026-12-02T11:00:00Z");
    assert_eq!(commands[0]["duration_ms"], 1500);
    assert_eq!(commands[0]["codex_sandbox"], false);
    let labels: Vec<_> = commands
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "grep",
            "other",
            "git commit",
            "cat",
            "cargo test",
            "cargo test"
        ]
    );
    let top = &report["by_command"][0];
    assert_eq!(top["label"], "cargo test");
    assert_eq!(top["category"], "cargo");
    assert_eq!(top["commands"], 2);
    assert_eq!(top["saved_tokens"], 1300);
}

#[test]
fn until_bounds_the_window_and_text_report_shows_the_ranking() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    fixture(&database, true);
    let report = json(&savings(
        temp.path(),
        Some(&database),
        &[
            "--json",
            "--include-rtk-commands",
            "--until",
            "2026-12-01T10:30:00Z",
        ],
    ))["rtk_commands"]
        .clone();
    assert_eq!(report["total_commands"], 2);
    let text = savings(temp.path(), Some(&database), &["--include-rtk-commands"]);
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("RTK commands in range: 7"), "{text}");
    assert!(text.contains("cargo test"), "{text}");
    assert!(!text.contains("secret_suite"));
}

#[test]
fn reading_leaves_the_database_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    fixture(&database, true);
    let before = std::fs::read(&database).unwrap();
    let entries = || {
        let mut names: Vec<_> = std::fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name.to_string_lossy().starts_with("history"))
            .collect();
        names.sort();
        names
    };
    let files = entries();
    json(&savings(
        temp.path(),
        Some(&database),
        &["--json", "--include-rtk-commands"],
    ));
    assert_eq!(std::fs::read(&database).unwrap(), before);
    assert_eq!(entries(), files);
}

#[test]
fn older_schema_without_durations_still_reads() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    fixture(&database, false);
    let report = json(&savings(
        temp.path(),
        Some(&database),
        &["--json", "--include-rtk-commands"],
    ))["rtk_commands"]
        .clone();
    assert_eq!(report["status"], "available");
    assert!(report["commands"][0]["duration_ms"].is_null());
}

#[test]
fn missing_or_invalid_databases_fail_open() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("missing.db");
    let report = json(&savings(
        temp.path(),
        Some(&missing),
        &["--json", "--include-rtk-commands"],
    ));
    assert_eq!(report["rtk_commands"]["status"], "unavailable");
    assert!(!missing.exists(), "a missing database is not created");

    let garbage = temp.path().join("garbage.db");
    std::fs::write(&garbage, b"not sqlite").unwrap();
    let report = json(&savings(
        temp.path(),
        Some(&garbage),
        &["--json", "--include-rtk-commands"],
    ));
    assert_eq!(report["rtk_commands"]["status"], "unavailable");
    assert_eq!(std::fs::read(&garbage).unwrap(), b"not sqlite");

    let other = temp.path().join("other.db");
    rusqlite::Connection::open(&other)
        .unwrap()
        .execute_batch("CREATE TABLE t (x);")
        .unwrap();
    let report = json(&savings(
        temp.path(),
        Some(&other),
        &["--json", "--include-rtk-commands"],
    ));
    assert_eq!(report["rtk_commands"]["status"], "unavailable");
}

#[test]
fn isolated_root_reads_nothing_and_flag_is_opt_in() {
    let temp = tempfile::tempdir().unwrap();
    let report = json(&savings(
        temp.path(),
        None,
        &["--json", "--include-rtk-commands"],
    ));
    assert_eq!(report["rtk_commands"]["status"], "unavailable");
    let report = json(&savings(temp.path(), None, &["--json"]));
    assert!(report.get("rtk_commands").is_none());
}

fn small_database(path: &Path, wal: bool, rows: &[(&str, &str)]) {
    let connection = rusqlite::Connection::open(path).unwrap();
    if wal {
        let mode: String = connection
            .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
    connection
        .execute_batch(
            "CREATE TABLE commands (id INTEGER PRIMARY KEY, timestamp TEXT NOT NULL, \
             original_cmd TEXT NOT NULL, rtk_cmd TEXT NOT NULL, input_tokens INTEGER NOT NULL, \
             output_tokens INTEGER NOT NULL, saved_tokens INTEGER NOT NULL, \
             savings_pct REAL NOT NULL);",
        )
        .unwrap();
    for (at, command) in rows {
        connection
            .execute(
                "INSERT INTO commands (timestamp, original_cmd, rtk_cmd, input_tokens, \
                 output_tokens, saved_tokens, savings_pct) VALUES (?1, ?2, ?2, 10, 5, 5, 50)",
                rusqlite::params![at, command],
            )
            .unwrap();
    }
}

#[test]
fn a_closed_wal_database_is_read_without_creating_sidecar_files() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    small_database(
        &database,
        true,
        &[("2026-12-01T10:00:00+00:00", "rtk git status")],
    );
    let wal = temp.path().join("history.db-wal");
    let shm = temp.path().join("history.db-shm");
    assert!(
        !wal.exists() && !shm.exists(),
        "closing checkpoints the log"
    );
    let before = std::fs::read(&database).unwrap();
    let report = json(&savings(
        temp.path(),
        Some(&database),
        &["--json", "--include-rtk-commands"],
    ));
    assert_eq!(report["rtk_commands"]["status"], "available");
    assert_eq!(report["rtk_commands"]["commands"][0]["label"], "git status");
    assert!(
        !wal.exists() && !shm.exists(),
        "the read created a sidecar file"
    );
    assert_eq!(std::fs::read(&database).unwrap(), before);
}

#[test]
fn commands_sort_by_instant_across_offsets_and_fractions() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    small_database(
        &database,
        false,
        &[
            ("2026-12-01T10:00:00+00:00", "rtk ls"),
            ("2026-12-01T10:00:00.5+00:00", "rtk wc"),
            ("2026-12-01T12:00:00+05:00", "rtk rg"),
            ("2026-12-01T09:59:59+00:00", "rtk fallback: git diff"),
            ("2026-12-01T09:59:58+00:00", "rtk yarn deploy-acme-prod"),
        ],
    );
    let output = savings(
        temp.path(),
        Some(&database),
        &["--json", "--include-rtk-commands"],
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("acme"));
    let report = json(&output)["rtk_commands"].clone();
    let labels: Vec<_> = report["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, ["wc", "ls", "git diff", "yarn", "rg"]);
    let window = json(&savings(
        temp.path(),
        Some(&database),
        &[
            "--json",
            "--include-rtk-commands",
            "--until",
            "2026-12-01T08:00:00Z",
        ],
    ))["rtk_commands"]
        .clone();
    assert_eq!(
        window["total_commands"], 1,
        "07:00Z row inside, written as +05:00"
    );
    assert_eq!(window["truncated"], false);
}

/// Commands at, just over and far over RTK's 7,500-token input limit, and one whose output grew.
const SIZED_ROWS: &[(&str, &str, i64, i64)] = &[
    ("2026-12-01T10:00:00+00:00", "rtk git status", 7_500, 500),
    ("2026-12-01T11:00:00+00:00", "rtk git status", 7_501, 1),
    ("2026-12-02T08:00:00+00:00", "rtk cargo test", 10, 30),
    ("2026-12-02T09:00:00+00:00", "rtk cargo test", 100, 40),
    ("2026-12-02T10:00:00+00:00", "rtk grep x", 90_000, 10),
];

fn sized_database(path: &Path) {
    small_database(path, false, &[]);
    let connection = rusqlite::Connection::open(path).unwrap();
    for (at, command, input, output) in SIZED_ROWS {
        connection
            .execute(
                "INSERT INTO commands (timestamp, original_cmd, rtk_cmd, input_tokens, \
                 output_tokens, saved_tokens, savings_pct) VALUES (?1, ?2, ?2, ?3, ?4, ?3 - ?4, 0)",
                rusqlite::params![at, command, input, output],
            )
            .unwrap();
    }
}

/// Installs a stand-in for the managed RTK that reports `version` and the daily totals that
/// release would compute: with a limit, commands whose input is above it are left out.
#[cfg(unix)]
fn install_rtk(root: &Path, version: &str, limit: Option<i64>) {
    use std::os::unix::fs::PermissionsExt;
    let counted: Vec<_> = SIZED_ROWS
        .iter()
        .filter(|row| limit.is_none_or(|limit| row.2 <= limit))
        .collect();
    let totals = |rows: &[&&(&str, &str, i64, i64)]| {
        let input: i64 = rows.iter().map(|row| row.2).sum();
        let output: i64 = rows.iter().map(|row| row.3).sum();
        (rows.len(), input, output, input - output)
    };
    let daily: Vec<_> = ["2026-12-01", "2026-12-02"]
        .iter()
        .map(|date| {
            let rows: Vec<_> = counted.iter().filter(|r| r.0.starts_with(date)).collect();
            let (commands, input, output, saved) = totals(&rows);
            serde_json::json!({"date": date, "commands": commands, "input_tokens": input,
                "output_tokens": output, "saved_tokens": saved})
        })
        .collect();
    let (commands, input, output, saved) = totals(&counted.iter().collect::<Vec<_>>());
    let gain = serde_json::json!({"summary": {"total_commands": commands, "total_input": input,
        "total_output": output, "total_saved": saved, "avg_savings_pct": 50.0}, "daily": daily});
    let directory = root.join("tools/rtk/current");
    std::fs::create_dir_all(&directory).unwrap();
    let binary = directory.join("rtk");
    std::fs::write(
        &binary,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'rtk {version}' ;;\n  \
             gain) echo '{gain}' ;;\n  *) exit 2 ;;\nesac\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
fn sized_report(version: &str, limit: Option<i64>) -> (serde_json::Value, String) {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    sized_database(&database);
    install_rtk(temp.path(), version, limit);
    let report = json(&savings(
        temp.path(),
        Some(&database),
        &["--json", "--include-rtk", "--include-rtk-commands"],
    ));
    let text = savings(temp.path(), Some(&database), &["--include-rtk-commands"]);
    (report, String::from_utf8_lossy(&text.stdout).to_string())
}

/// The ranking must sum to RTK's daily totals, and so must the listed commands that count. A
/// listed command never shows negative savings, so only the ranking is compared for those.
#[cfg(unix)]
fn assert_totals_agree(report: &serde_json::Value) {
    let sum = |rows: &serde_json::Value, field: &str| -> u64 {
        rows.as_array()
            .unwrap()
            .iter()
            .filter(|row| row["excluded_from_totals"] != true)
            .map(|row| row[field].as_u64().unwrap())
            .sum()
    };
    let commands = &report["rtk_commands"];
    for field in ["input_tokens", "output_tokens", "saved_tokens"] {
        let daily = sum(&report["rtk_summary"]["daily"], field);
        assert_eq!(sum(&commands["by_command"], field), daily, "{field}");
        if field != "saved_tokens" {
            assert_eq!(sum(&commands["commands"], field), daily, "{field}");
        }
    }
}

#[cfg(unix)]
#[test]
fn commands_over_rtks_input_limit_are_marked_and_left_out_of_token_sums() {
    for version in ["1.0.0", "1.4.0"] {
        let (report, text) = sized_report(version, Some(7_500));
        assert_totals_agree(&report);
        let commands = &report["rtk_commands"];
        let marked: Vec<_> = commands["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["input_tokens"].as_u64().unwrap(),
                    c["excluded_from_totals"].as_bool().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            marked,
            [
                (90_000, true),
                (100, false),
                (10, false),
                (7_501, true),
                (7_500, false)
            ],
            "rows keep their real sizes; exactly 7,500 still counts"
        );
        assert_eq!(commands["total_commands"], 5);
        let ranking = &commands["by_command"];
        assert_eq!(ranking[0]["label"], "git status");
        assert_eq!(ranking[0]["commands"], 2);
        assert_eq!(ranking[0]["saved_tokens"], 7_000);
        assert_eq!(ranking[2]["label"], "grep");
        assert_eq!(ranking[2]["commands"], 1);
        assert_eq!(ranking[2]["saved_tokens"], 0);
        assert!(text.contains("7000 tokens saved"), "{text}");
        assert!(!text.contains("89990"), "{text}");
    }
}

#[cfg(unix)]
#[test]
fn rtk_releases_without_the_limit_exclude_nothing() {
    for version in ["0.49.0", "0.52.0"] {
        let (report, text) = sized_report(version, None);
        assert_totals_agree(&report);
        for command in report["rtk_commands"]["commands"].as_array().unwrap() {
            assert_eq!(command["excluded_from_totals"], false, "{version}");
        }
        assert_eq!(report["rtk_commands"]["by_command"][0]["label"], "grep");
        assert!(text.contains("89990 tokens saved"), "{text}");
    }
}

#[test]
fn an_unknown_rtk_version_excludes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let database = temp.path().join("history.db");
    sized_database(&database);
    let report = json(&savings(
        temp.path(),
        Some(&database),
        &["--json", "--include-rtk-commands"],
    ));
    for command in report["rtk_commands"]["commands"].as_array().unwrap() {
        assert_eq!(command["excluded_from_totals"], false);
    }
}

#[test]
fn codex_sandbox_commands_follow_the_same_limit() {
    use kedvio::commands::rtk_commands::{RtkDatabase, load};
    let temp = tempfile::tempdir().unwrap();
    let databases = [("own.db", false), ("sandbox.db", true)].map(|(name, codex_sandbox)| {
        let path = temp.path().join(name);
        sized_database(&path);
        RtkDatabase {
            path,
            codex_sandbox,
        }
    });
    let excluded = |limit, sandbox| {
        load(&databases, None, None, limit)
            .commands
            .iter()
            .filter(|c| c.codex_sandbox == sandbox && c.excluded_from_totals)
            .count()
    };
    assert_eq!(excluded(Some(7_500), true), 2);
    assert_eq!(excluded(Some(7_500), false), 2);
    assert_eq!(excluded(None, true), 0);
}

#[cfg(unix)]
#[test]
fn linked_history_counts_once_and_broken_history_is_partial() {
    use kedvio::commands::rtk_commands::{RtkDatabase, load};
    let temp = tempfile::tempdir().unwrap();
    let databases = ["own.db", "link.db", "broken.db"].map(|name| RtkDatabase {
        path: temp.path().join(name),
        codex_sandbox: false,
    });
    fixture(&databases[0].path, true);
    std::fs::hard_link(&databases[0].path, &databases[1].path).unwrap();
    // One invented record has no readable time.
    let damaged = load(&databases[..1], None, None, None);
    assert!(damaged.partial);
    rusqlite::Connection::open(&databases[0].path)
        .unwrap()
        .execute("DELETE FROM commands WHERE timestamp = 'not a time'", [])
        .unwrap();
    let single = load(&databases[..1], None, None, None);
    let linked = load(&databases, None, None, None);
    assert!(single.total_commands > 0);
    assert_eq!(damaged.total_commands, single.total_commands);
    assert_eq!(linked.total_commands, single.total_commands);
    assert!(!linked.partial);
    std::fs::write(&databases[2].path, b"broken").unwrap();
    let report = load(&databases, None, None, None);
    assert_eq!(report.total_commands, single.total_commands);
    assert!(report.render_text().contains("Partial history"));
    assert_eq!(serde_json::to_value(report).unwrap()["partial"], true);
}

#[test]
fn only_a_stopped_scan_makes_the_count_a_lower_bound() {
    use kedvio::commands::rtk_commands::{RtkDatabase, load};
    let temp = tempfile::tempdir().unwrap();
    let databases = [RtkDatabase {
        path: temp.path().join("history.db"),
        codex_sandbox: false,
    }];
    let connection = rusqlite::Connection::open(&databases[0].path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE commands AS
             WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i < 5001)
             SELECT '2026-12-01T00:00:00Z' timestamp, 'git status' rtk_cmd,
                    2 input_tokens, 1 output_tokens, 1 saved_tokens, NULL exec_time_ms FROM n;",
        )
        .unwrap();
    let report = load(&databases, None, None, None);
    assert!(report.truncated && !report.scan_truncated);
    assert!(!report.render_text().contains("at least"));
    let listed = serde_json::to_value(&report).unwrap();
    assert!(listed["commands"][0]["duration_ms"].is_null());
    connection
        .execute_batch(
            "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i < 40)
             INSERT INTO commands SELECT commands.* FROM commands CROSS JOIN n;",
        )
        .unwrap();
    let report = load(&databases, None, None, None);
    assert!(report.render_text().contains("at least 200000"));
    assert_eq!(
        serde_json::to_value(report).unwrap()["scan_truncated"],
        true
    );
}
