//! MCP tool-call recording: hook installation per client and the hook's ledger events.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use kedvio::cli::{MetricsCommand, ToolCallsCommand};
use kedvio::commands::metrics::manage;
use kedvio::commands::tool_calls::{manage_in, registered};
use kedvio::core::paths::KedvioPaths;
use kedvio::metrics::MetricsLedger;
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::TempDir;

fn setup() -> (TempDir, KedvioPaths, std::path::PathBuf) {
    let temp = TempDir::new().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
    paths.ensure_dirs().unwrap();
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    (temp, paths, home)
}

fn read(path: &std::path::Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn enable_requires_metrics_recording() {
    let (_temp, paths, home) = setup();
    let error = manage_in(
        &paths,
        &home,
        ToolCallsCommand::Enable {
            client: "claude".into(),
        },
    );
    assert!(error.is_err());
    assert!(!home.join(".claude/settings.json").exists());
}

#[test]
fn claude_hooks_install_beside_user_hooks_and_remove_cleanly() {
    let (_temp, paths, home) = setup();
    manage(&paths, MetricsCommand::Enable).unwrap();
    let settings = home.join(".claude/settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let user = json!({"matcher": "Bash", "hooks": [{"type": "command", "command": "mine"}]});
    std::fs::write(
        &settings,
        json!({"model": "x", "hooks": {"PostToolUse": [user.clone()]}}).to_string(),
    )
    .unwrap();

    manage_in(
        &paths,
        &home,
        ToolCallsCommand::Enable {
            client: "claude".into(),
        },
    )
    .unwrap();
    assert!(registered(&paths, &home, "claude"));
    let written = read(&settings);
    assert_eq!(written["model"], "x");
    assert_eq!(written["hooks"]["PostToolUse"].as_array().unwrap().len(), 2);
    assert_eq!(written["hooks"]["PostToolUse"][1]["matcher"], "mcp__.*");
    assert_eq!(
        written["hooks"]["PostToolUseFailure"][0]["matcher"],
        "mcp__.*"
    );
    assert!(
        written["hooks"]["PostToolUse"][1]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .ends_with("tool-call-hook --client claude")
    );

    // Enabling twice leaves one entry.
    manage_in(
        &paths,
        &home,
        ToolCallsCommand::Enable {
            client: "claude".into(),
        },
    )
    .unwrap();
    assert_eq!(
        read(&settings)["hooks"]["PostToolUse"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    manage_in(&paths, &home, ToolCallsCommand::Disable { client: None }).unwrap();
    assert!(!registered(&paths, &home, "claude"));
    let restored = read(&settings);
    assert_eq!(restored["hooks"]["PostToolUse"], json!([user]));
    assert!(restored["hooks"].get("PostToolUseFailure").is_none());
}

#[test]
fn codex_hook_goes_to_its_hooks_file() {
    let (_temp, paths, home) = setup();
    manage(&paths, MetricsCommand::Enable).unwrap();
    manage_in(
        &paths,
        &home,
        ToolCallsCommand::Enable {
            client: "codex".into(),
        },
    )
    .unwrap();
    let hooks = read(&home.join(".codex/hooks.json"));
    assert_eq!(hooks["hooks"]["PostToolUse"][0]["matcher"], "mcp__.*");
    assert!(hooks["hooks"].get("PostToolUseFailure").is_none());
    assert!(registered(&paths, &home, "codex"));
    assert!(!registered(&paths, &home, "claude"));
    manage_in(
        &paths,
        &home,
        ToolCallsCommand::Disable {
            client: Some("codex".into()),
        },
    )
    .unwrap();
    assert!(!registered(&paths, &home, "codex"));
}

#[test]
fn a_user_edited_hook_is_left_alone() {
    let (_temp, paths, home) = setup();
    manage(&paths, MetricsCommand::Enable).unwrap();
    manage_in(
        &paths,
        &home,
        ToolCallsCommand::Enable {
            client: "codex".into(),
        },
    )
    .unwrap();
    let path = home.join(".codex/hooks.json");
    let mut hooks = read(&path);
    hooks["hooks"]["PostToolUse"][0]["matcher"] = json!("mcp__context7__.*");
    std::fs::write(&path, hooks.to_string()).unwrap();
    assert!(!registered(&paths, &home, "codex"));
    manage_in(
        &paths,
        &home,
        ToolCallsCommand::Disable {
            client: Some("codex".into()),
        },
    )
    .unwrap();
    assert_eq!(
        read(&path)["hooks"]["PostToolUse"][0]["matcher"],
        "mcp__context7__.*"
    );
}

fn run_hook(paths: &KedvioPaths, payload: &Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .args(["tool-call-hook", "--client", "codex"])
        .env("KEDVIO_ROOT", &paths.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(
        output.stdout.is_empty(),
        "the hook must never change what the client sees"
    );
}

#[test]
fn the_hook_binary_records_only_while_recording_is_enabled() {
    let (_temp, paths, _home) = setup();
    let payload = json!({
        "hook_event_name": "PostToolUse", "session_id": "s", "turn_id": "t", "cwd": "/w",
        "model": "m", "permission_mode": "default", "transcript_path": null,
        "tool_name": "mcp__codebase-memory__search_graph",
        "tool_input": {"query": "private"},
        "tool_response": {"content": [{"type": "text", "text": "0123456789"}]},
        "tool_use_id": "call_1"
    });
    run_hook(&paths, &payload);
    assert!(
        MetricsLedger::load(&paths.metrics)
            .unwrap()
            .events
            .is_empty()
    );

    manage(&paths, MetricsCommand::Enable).unwrap();
    run_hook(&paths, &payload);
    let events = MetricsLedger::load(&paths.metrics).unwrap().events;
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(
        (event.client.as_str(), event.source.as_str()),
        ("codex", "mcp")
    );
    assert_eq!(event.tool.as_deref(), Some("codebase-memory"));
    assert_eq!(event.command_category.as_deref(), Some("search_graph"));
    assert_eq!(event.input_bytes, 10);
    assert_eq!(event.duration_ms, None);
    assert!(
        !std::fs::read_to_string(&paths.metrics)
            .unwrap()
            .contains("private")
    );
}

/// Payload shapes the clients send, from Claude Code 2.1.325 and Codex 0.172.0. A field rename
/// in either client should fail here first.
#[test]
fn current_client_payloads_are_understood() {
    let claude = json!({
        "session_id": "s", "transcript_path": "/t.jsonl", "cwd": "/w", "permission_mode": "default",
        "hook_event_name": "PostToolUse", "tool_name": "mcp__serena__find_symbol",
        "tool_input": {"name_path": "x"}, "tool_response": [{"type": "text", "text": "abcd"}],
        "tool_use_id": "toolu_1", "duration_ms": 87
    });
    let event = kedvio::metrics::tool_calls::read_event(
        "claude",
        claude.to_string().as_bytes(),
        Some("2026-12-04T00:00:00Z".into()),
    )
    .unwrap();
    assert_eq!(
        (event.input_bytes, event.duration_ms, event.tool_failed),
        (4, Some(87), Some(false))
    );

    let failure = json!({
        "session_id": "s", "transcript_path": "/t.jsonl", "cwd": "/w", "permission_mode": "default",
        "hook_event_name": "PostToolUseFailure", "tool_name": "mcp__serena__find_symbol",
        "tool_input": {}, "tool_use_id": "toolu_2", "error": "timeout", "duration_ms": 5000
    });
    let event = kedvio::metrics::tool_calls::read_event(
        "claude",
        failure.to_string().as_bytes(),
        Some("2026-12-04T00:00:00Z".into()),
    )
    .unwrap();
    assert_eq!((event.input_bytes, event.tool_failed), (0, Some(true)));
}

#[test]
fn codex_payloads_are_understood() {
    // Codex 0.172.0 sends no duration and its own required fields.
    let codex = json!({
        "session_id": "s", "turn_id": "t", "transcript_path": "/t.jsonl", "cwd": "/w",
        "model": "gpt", "permission_mode": "default", "hook_event_name": "PostToolUse",
        "tool_name": "mcp__context7__get-library-docs", "tool_input": {"topic": "x"},
        "tool_response": {"content": [{"type": "text", "text": "abc"}]}, "tool_use_id": "call_1"
    });
    let event = kedvio::metrics::tool_calls::read_event(
        "codex",
        codex.to_string().as_bytes(),
        Some("2026-12-04T00:00:00Z".into()),
    )
    .unwrap();
    assert_eq!(event.client, "codex");
    assert_eq!(event.tool.as_deref(), Some("context7"));
    assert_eq!(
        (event.input_bytes, event.duration_ms, event.tool_failed),
        (3, None, Some(false))
    );
}

#[test]
fn uninstall_removes_every_tool_call_hook() {
    let (_temp, paths, home) = setup();
    manage(&paths, MetricsCommand::Enable).unwrap();
    for client in ["claude", "codex"] {
        manage_in(
            &paths,
            &home,
            ToolCallsCommand::Enable {
                client: client.into(),
            },
        )
        .unwrap();
        assert!(registered(&paths, &home, client));
    }
    let claude = kedvio::clients::ClaudeCodeAdapter::new(home.clone(), paths.receipts.clone());
    let codex = kedvio::clients::CodexAdapter::new(home.clone(), paths.receipts.clone());
    kedvio::commands::tool_calls::uninstall(&paths, &[&claude, &codex]).unwrap();
    for client in ["claude", "codex"] {
        assert!(!registered(&paths, &home, client));
    }
    assert!(
        read(&home.join(".claude/settings.json"))
            .get("hooks")
            .is_none_or(|h| h.as_object().unwrap().is_empty())
    );
}

fn mcp_event(timestamp: &str) -> kedvio::metrics::MetricEvent {
    kedvio::metrics::MetricEvent {
        timestamp: timestamp.into(),
        client: "claude".into(),
        source: "mcp".into(),
        tool: Some("context7".into()),
        command_category: Some("query-docs".into()),
        input_bytes: 40_000,
        output_bytes: 40_000,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: Some(10),
        tool_failed: Some(false),
    }
}

#[test]
fn tool_calls_are_not_savings() {
    let mut saving = mcp_event("2026-12-04T00:00:00Z");
    saving.source = "outline".into();
    saving.tool = Some("outline".into());
    saving.output_bytes = 10_000;
    let call = mcp_event("2026-12-04T00:00:01Z");
    let report = kedvio::commands::savings::SavingsReport::from_events(&[&saving, &call]);
    let with_call = serde_json::to_value(&report).unwrap();
    let alone = serde_json::to_value(kedvio::commands::savings::SavingsReport::from_events(&[
        &saving,
    ]))
    .unwrap();
    assert_eq!(with_call, alone);
}

#[test]
fn tool_calls_cannot_crowd_other_sources_out_of_the_ledger() {
    let (_temp, paths, _home) = setup();
    let mut other = mcp_event("2026-01-01T00:00:00Z");
    other.source = "outline".into();
    MetricsLedger::record(&paths.metrics, &paths.metrics_lock, other).unwrap();
    for second in 0..kedvio::metrics::MAX_TOOL_CALL_EVENTS + 5 {
        let timestamp = format!(
            "2026-12-04T{:02}:{:02}:{:02}Z",
            second / 3600,
            second / 60 % 60,
            second % 60
        );
        MetricsLedger::record(&paths.metrics, &paths.metrics_lock, mcp_event(&timestamp)).unwrap();
    }
    let ledger = MetricsLedger::load_snapshot(&paths.metrics).unwrap();
    let calls = ledger.events.iter().filter(|e| e.source == "mcp").count();
    assert_eq!(calls, kedvio::metrics::MAX_TOOL_CALL_EVENTS);
    assert!(ledger.events.iter().any(|e| e.source == "outline"));
    // The oldest calls went first.
    assert!(
        ledger
            .events
            .iter()
            .filter(|e| e.source == "mcp")
            .all(|e| e.timestamp.as_str() >= "2026-12-04T00:00:05Z")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_response_of_many_small_values_is_measured_in_little_memory() {
    let (temp, paths, _home) = setup();
    manage(&paths, MetricsCommand::Enable).unwrap();
    let rows = vec![r#"{"a":1}"#; 500_000].join(",");
    let payload = temp.path().join("payload.json");
    std::fs::write(
        &payload,
        format!(
            r#"{{"hook_event_name":"PostToolUse","tool_name":"mcp__a__b","tool_input":[{rows}],"tool_response":{{"rows":[{rows}]}}}}"#
        ),
    )
    .unwrap();
    let output = Command::new("/usr/bin/time")
        .args(["-l", env!("CARGO_BIN_EXE_kedvio")])
        .args(["tool-call-hook", "--client", "claude"])
        .env("KEDVIO_ROOT", &paths.root)
        .stdin(std::fs::File::open(&payload).unwrap())
        .output()
        .unwrap();
    assert!(output.status.success());
    let events = MetricsLedger::load(&paths.metrics).unwrap().events;
    assert_eq!(events[0].input_bytes, rows.len() as u64 + 11);
    let report = String::from_utf8(output.stderr).unwrap();
    let peak: u64 = report
        .lines()
        .find(|line| line.contains("maximum resident set size"))
        .and_then(|line| line.split_whitespace().next()?.parse().ok())
        .unwrap();
    let size = std::fs::metadata(&payload).unwrap().len();
    assert!(peak < size * 8, "{peak} bytes for a payload of {size}");
}
