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
    assert_eq!(report["commands"][0]["duration_ms"], 0);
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
