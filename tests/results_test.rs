//! Results that must hold at the edges: times, odd input and closed pipes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;

fn command(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
    command
        .args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("KEDVIO_ROOT", home.join("state"));
    command
}

fn kedvio(home: &Path, args: &[&str]) -> Output {
    command(home, args).output().unwrap()
}

fn event(at: &str) -> String {
    format!(
        "{{\"timestamp\":\"{at}\",\"client\":\"claude\",\"source\":\"optimizer\",\"tool\":\"bash\",\"input_bytes\":4000,\"output_bytes\":400,\"failed_open\":false}}"
    )
}

fn events(home: &Path, more: &[&str]) -> u64 {
    let output = kedvio(home, &[&["savings", "--json"], more].concat());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    report["event_count"].as_u64().unwrap()
}

#[test]
fn a_fraction_of_a_second_after_the_cutoff_is_after_it() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    fs::create_dir_all(home.join("state")).unwrap();
    let ledger = format!(
        "{{\"header\":{{\"schema_version\":2}}}}\n{}\n{}\n",
        event("2026-09-21T23:59:59.5Z"),
        event("2026-09-22T00:00:00.5Z")
    );
    fs::write(home.join("state/metrics.jsonl"), ledger).unwrap();
    let cutoff = "2026-09-22T00:00:00Z";
    assert_eq!(events(home, &["--since", cutoff]), 1);
    assert_eq!(events(home, &["--until", cutoff]), 1);
    let output = kedvio(home, &["metrics", "prune", "--before", cutoff, "--yes"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(events(home, &[]), 1);
}

#[test]
fn recording_moves_an_older_ledger_over_and_reset_deletes_every_copy() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    let state = home.join("state");
    fs::create_dir_all(&state).unwrap();
    let old = format!(
        "{{\"schema_version\":1,\"events\":[{},{}]}}",
        event("2026-09-20T00:00:00Z"),
        event("2026-09-21T00:00:00Z")
    );
    fs::write(state.join("metrics.json"), old).unwrap();
    assert_eq!(events(home, &[]), 2);
    kedvio(home, &["metrics", "enable"]);
    let record = [
        "metrics-record",
        "--source",
        "optimizer",
        "--tool",
        "bash",
        "--input-bytes",
        "9",
        "--output-bytes",
        "1",
    ];
    assert!(kedvio(home, &record).status.success());
    assert_eq!(events(home, &[]), 3);

    for name in [
        "metrics.corrupt.12",
        "metrics.corrupt.12.1",
        "metrics.corrupt.mine.json",
    ] {
        fs::write(state.join(name), "x").unwrap();
    }
    assert!(
        kedvio(home, &["metrics", "reset", "--yes"])
            .status
            .success()
    );
    assert_eq!(events(home, &[]), 0);
    for name in ["metrics.json", "metrics.corrupt.12", "metrics.corrupt.12.1"] {
        assert!(!state.join(name).exists(), "{name}");
    }
    assert!(state.join("metrics.corrupt.mine.json").exists());
}

#[test]
fn a_reader_that_stops_early_is_no_crash() {
    let temp = TempDir::new().unwrap();
    let source: String = (0..20_000)
        .map(|i| format!("pub fn f{i}() {{}}\n"))
        .collect();
    fs::write(temp.path().join("big.rs"), source).unwrap();
    let mut child = command(temp.path(), &["outline", "big.rs", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    // It stopped before the end, so it can't claim success.
    assert!(!output.status.success());
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn live_savings_refuses_filters_it_would_ignore() {
    let temp = TempDir::new().unwrap();
    for more in [&["--json"][..], &["--client", "codex"], &["--since", "0"]] {
        let output = kedvio(temp.path(), &[&["savings", "--watch"], more].concat());
        assert_eq!(output.status.code(), Some(2), "{more:?}");
    }
}

#[test]
fn a_pack_never_holds_its_own_output_under_another_spelling() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    fs::write(home.join("a.rs"), "fn a() {}\n").unwrap();
    for name in ["Résumé.xml", "résumé.xml"] {
        assert!(
            kedvio(home, &["pack", ".", "--output", name])
                .status
                .success()
        );
    }
    // On a case-sensitive disk these are two files, and the first one belongs in the second.
    let one_file = fs::read_dir(home)
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "xml"))
        .count()
        == 1;
    let text = fs::read_to_string(home.join("résumé.xml")).unwrap();
    assert_eq!(text.contains("Résumé.xml"), !one_file);
}

// Only the macOS `time` reports memory this way.
#[cfg(target_os = "macos")]
#[test]
fn a_huge_grouped_import_is_skipped() {
    let temp = TempDir::new().unwrap();
    let members: String = (0..8000).map(|i| format!("x{i:05},")).collect();
    let source = format!(
        "use {}::{{{members}}};\npub fn kept() {{}}\n",
        "p".repeat(400_000)
    );
    fs::write(temp.path().join("lib.rs"), source).unwrap();
    let output = Command::new("/usr/bin/time")
        .arg("-l")
        .arg(env!("CARGO_BIN_EXE_kedvio"))
        .args(["map", "."])
        .current_dir(temp.path())
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("state"))
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&output.stderr);
    let peak: u64 = report
        .lines()
        .find(|line| line.contains("maximum resident"))
        .and_then(|line| line.split_whitespace().next())
        .and_then(|bytes| bytes.parse().ok())
        .unwrap();
    assert!(peak < 500_000_000, "{peak} bytes");
    assert!(String::from_utf8_lossy(&output.stdout).contains("kept"));
}

/// Runs the Claude Code hook on `stdout` and returns what the agent would see.
fn optimized(home: &Path, stdout: &str) -> String {
    use std::io::Write;
    let event = serde_json::json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": "cat"},
        "tool_response": {"stdout": stdout, "stderr": ""},
    });
    let mut child = command(home, &["optimize-hook"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = event.to_string();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
}

/// JSON with enough repeated lines to fold, in a shape the table format declines.
fn repetitive_json() -> String {
    let zeros = vec!["    0"; 400].join(",\n");
    format!("{{\n  \"a\": [\n{zeros}\n  ]\n}}\n")
}

#[test]
fn json_is_never_folded_into_something_unreadable() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    assert!(
        kedvio(home, &["optimize", "enable", "--client", "claude"])
            .status
            .success()
    );
    let log = "warning: the same line again and again\n".repeat(400);
    assert!(optimized(home, &log).contains("Kedvio"), "the hook is off");
    let seen = optimized(home, &repetitive_json());
    assert!(!seen.contains("Kedvio"), "{seen}");
}

#[test]
fn the_opencode_plugin_leaves_json_alone_and_counts_bytes() {
    let temp = TempDir::new().unwrap();
    let home = temp.path();
    assert!(
        kedvio(home, &["optimize", "enable", "--client", "opencode"])
            .status
            .success()
    );
    fs::write(home.join("json"), repetitive_json()).unwrap();
    fs::write(home.join("log"), "é the same line again\n".repeat(400)).unwrap();
    fs::write(
        home.join("run.mjs"),
        "import fs from 'fs';
import plugin from './.config/opencode/plugins/kedvio-output-optimizer.mjs';
const hooks = await plugin({});
for (const name of ['json', 'log']) {
  const output = { stdout: fs.readFileSync(name, 'utf8') };
  await hooks['tool.execute.after']({ tool: 'bash' }, output);
  fs.writeFileSync(name + '.out', output.stdout);
}
",
    )
    .unwrap();
    let plugins = home.join(".config/opencode/plugins");
    // Node reads `.js` as an older module format; OpenCode doesn't.
    let source = fs::read_to_string(plugins.join("kedvio-output-optimizer.js")).unwrap();
    let source = source.replace("require(", "globalThis.require(");
    let start = "import { createRequire } from 'module';
globalThis.require = createRequire(import.meta.url);
";
    fs::write(
        plugins.join("kedvio-output-optimizer.mjs"),
        format!("{start}{source}"),
    )
    .unwrap();
    let Ok(output) = Command::new("node")
        .arg("run.mjs")
        .current_dir(home)
        .env("HOME", home)
        .env("KEDVIO_ROOT", home.join("state"))
        .output()
    else {
        eprintln!("skipped: Node isn't installed");
        return;
    };
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(home.join("json.out")).unwrap(),
        repetitive_json()
    );
    assert!(
        fs::read_to_string(home.join("log.out"))
            .unwrap()
            .contains("Kedvio")
    );

    let saved = fs::read_dir(home.join("state/artifacts"))
        .unwrap()
        .flatten()
        .find(|entry| entry.path().to_string_lossy().ends_with(".meta.json"))
        .unwrap();
    let meta: serde_json::Value = serde_json::from_slice(&fs::read(saved.path()).unwrap()).unwrap();
    assert_eq!(
        meta["byte_count"],
        fs::metadata(home.join("log")).unwrap().len()
    );
    assert_eq!(meta["line_count"], 400);
}
