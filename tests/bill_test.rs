//! The bill check, on invented transcripts.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, Client, History},
};
use serde_json::{Value, json};
use std::process::Output;

struct Home {
    _dir: tempfile::TempDir,
    paths: KedvioPaths,
    logs: std::path::PathBuf,
}
impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("logs");
        std::fs::create_dir(&logs).unwrap();
        Self {
            paths: KedvioPaths::from_root(dir.path().join("state")),
            logs,
            _dir: dir,
        }
    }
    fn read(&self, client: Client) {
        transcripts::enable_for(&self.paths, &self.logs, History::Existing, client).unwrap();
        transcripts::refresh_for(&self.paths, &self.logs, client).unwrap();
    }
    fn session(&self, name: &str, lines: &[Value]) {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(self.logs.join(name), text).unwrap();
    }
    fn run(&self, args: &[&str]) -> Output {
        std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("KEDVIO_ROOT", &self.paths.root)
            .arg("bill")
            .args(args)
            .output()
            .unwrap()
    }
    fn bill(&self, args: &[&str]) -> Value {
        let out = self.run(&[args, &["--json"]].concat());
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        report["clients"][0].clone()
    }
}
/// A Claude Code reply: cache read, cache saved for an hour, 100 tokens written.
fn reply(id: &str, at: &str, read: u64, hour: u64) -> Value {
    json!({"type": "assistant", "version": "2.1.350", "timestamp": format!("2026-12-01T{at}:00Z"),
    "message": {"id": id, "model": "claude-opus-5-6", "stop_reason": "end_turn", "usage": {
        "input_tokens": 0, "cache_read_input_tokens": read,
        "cache_creation_input_tokens": hour, "output_tokens": 100, "speed": "standard",
        "cache_creation": {"ephemeral_1h_input_tokens": hour, "ephemeral_5m_input_tokens": 0}
    }}})
}
fn near(value: &Value, expected: f64) {
    let value = value.as_f64().unwrap();
    assert!((value - expected).abs() < 1e-9, "{value} != {expected}");
}

#[test]
fn splits_the_cost_and_finds_a_cache_rebuilt_after_a_pause() {
    let home = Home::new();
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:00", 0, 20_000),
            reply("two", "10:01", 20_000, 1_000),
            reply("three", "11:30", 0, 22_000),
        ],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["replies"], 3);
    assert_eq!(
        bill["long"],
        json!({"over_tokens":200000,"replies":0,"usd":0.0})
    );
    assert!(!String::from_utf8_lossy(&home.run(&[]).stdout).contains("Replies with more"));
    assert_eq!(bill["sessions"], 1);
    near(&bill["usd"]["output"], 0.006);
    near(&bill["usd"]["cache_saved"], 0.176);
    near(&bill["usd"]["cache_rebuilt"], 0.168);
    near(&bill["usd"]["cache_read"], 0.004);
    near(&bill["usd"]["uncached_input"], 0.0);
    near(&bill["usd"]["total"], 0.354);
    assert_eq!(bill["rebuilds"]["pause"]["count"], 1);
    near(&bill["rebuilds"]["pause"]["usd"], 0.168);
    assert_eq!(bill["start"]["median_tokens"], 20_000);
    near(&bill["start"]["reread_usd"], 0.004);
    let text = String::from_utf8(home.run(&["--client", "claude"]).stdout).unwrap();
    assert!(text.contains("Re-reading the conversation"), "{text}");
    assert!(text.contains("subscription"), "{text}");
}

#[test]
fn names_a_rebuild_after_compacting_or_changing_model() {
    let home = Home::new();
    let compact = json!({"type": "system", "subtype": "compact_boundary", "uuid": "c",
        "timestamp": "2026-12-01T10:02:00Z",
        "compactMetadata": {"trigger": "auto", "preTokens": 90_000, "postTokens": 30_000}});
    let mut other = reply("four", "10:04", 0, 41_000);
    other["message"]["model"] = json!("claude-sonnet-5-6");
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:00", 0, 90_000),
            compact,
            reply("two", "10:02", 10_000, 30_000),
            other,
        ],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["rebuilds"]["compaction"]["count"], 1);
    assert_eq!(bill["rebuilds"]["model_change"]["count"], 1);
    assert_eq!(bill["rebuilds"]["pause"]["count"], 0);
}

#[test]
fn prices_fast_replies_and_five_minute_saves_at_their_own_rates() {
    let home = Home::new();
    let mut fast = reply("one", "10:00", 0, 0);
    let usage = &mut fast["message"]["usage"];
    usage["speed"] = json!("fast");
    usage["cache_creation_input_tokens"] = json!(10_000);
    usage["cache_creation"]["ephemeral_5m_input_tokens"] = json!(10_000);
    home.session("a.jsonl", &[fast]);
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    near(&bill["usd"]["cache_saved"], 0.1);
    near(&bill["usd"]["output"], 0.004);
    assert_eq!(bill["unknown_cache_time"], 0);
}

#[test]
fn leaves_out_what_it_cannot_price_and_says_so() {
    let home = Home::new();
    let mut unknown = reply("two", "10:01", 0, 1_000);
    unknown["message"]["model"] = json!("claude-opus-99");
    let mut older = reply("three", "10:02", 20_000, 1_000);
    older["message"]["usage"]
        .as_object_mut()
        .unwrap()
        .remove("cache_creation");
    home.session(
        "a.jsonl",
        &[reply("one", "10:00", 0, 20_000), unknown, older],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["replies"], 2);
    assert_eq!(bill["unpriced"]["claude-opus-99"], 1);
    assert_eq!(bill["unknown_cache_time"], 1);
}

#[test]
fn counts_subagents_in_the_total_but_not_as_rebuilds() {
    let home = Home::new();
    let mut agent = reply("two", "10:01", 0, 18_000);
    agent["isSidechain"] = json!(true);
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:00", 0, 20_000),
            agent,
            reply("three", "10:02", 20_000, 1_000),
        ],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    near(&bill["usd"]["cache_rebuilt"], 0.0);
    near(&bill["subagents_usd"], 0.146);
}

#[test]
fn a_subagents_own_file_is_not_a_session() {
    let home = Home::new();
    let mut agent = reply("two", "10:01", 0, 18_000);
    agent["isSidechain"] = json!(true);
    home.session("a.jsonl", &[reply("one", "10:00", 0, 20_000)]);
    home.session("b.jsonl", &[agent]);
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["replies"], 2);
    assert_eq!(bill["sessions"], 1);
}

#[test]
fn says_when_some_transcripts_are_still_unread() {
    let home = Home::new();
    for n in 0..6 {
        home.session(
            &format!("{n}.jsonl"),
            &[reply(&format!("r{n}"), "10:00", 0, 20_000)],
        );
    }
    home.read(Client::Claude);
    assert_eq!(home.bill(&["--client", "claude"])["unread_files"], 2);
    let text = String::from_utf8(home.run(&["--client", "claude"]).stdout).unwrap();
    assert!(text.contains("2 transcript files"), "{text}");
    assert!(text.contains("20,000 tokens"), "{text}");
}

#[test]
fn a_cutoff_hides_older_replies_but_still_sees_what_was_cached() {
    let home = Home::new();
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:00", 0, 20_000),
            reply("two", "12:00", 0, 20_000),
        ],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude", "--since", "2026-12-01T11:00:00Z"]);
    assert_eq!(bill["replies"], 1);
    assert_eq!(bill["rebuilds"]["pause"]["count"], 1);
    assert!(!home.run(&["--since", "yesterday"]).status.success());
}

#[test]
fn codex_long_prompts_cost_more_and_missing_saves_are_reported() {
    let home = Home::new();
    let usage = |id: &str, input: u64, cached: u64| {
        json!({"type": "token_usage_record", "timestamp": "2026-12-01T10:00:00Z", "payload": {
            "response_id": id,
            "usage": {"input_tokens": input, "cached_input_tokens": cached, "output_tokens": 1000}}})
    };
    home.session(
        "a.jsonl",
        &[
            json!({"type": "session_meta", "payload": {"cli_version": "0.171.0"}}),
            json!({"type": "turn_context", "payload": {"model": "gpt-6.2-sol"}}),
            usage("one", 100_000, 0),
            usage("two", 300_000, 100_000),
        ],
    );
    home.read(Client::Codex);
    let bill = home.bill(&["--client", "codex"]);
    // 100k at $2, then 200k at the long rate of $4; 100k read at $0.20; output at $10 and $15.
    near(&bill["usd"]["uncached_input"], 1.0);
    near(&bill["usd"]["cache_read"], 0.02);
    near(&bill["usd"]["output"], 0.025);
    assert_eq!(bill["unknown_cache_saves"], 2);
}

#[test]
fn without_permission_it_reports_nothing_as_unknown() {
    let home = Home::new();
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["status"], "not_enabled");
    assert!(bill["usd"].is_null());
    let out = home.run(&[]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("metrics transcripts"));
}

#[test]
fn uncached_prompts_are_not_rebuilds() {
    let home = Home::new();
    let plain = |id: &str, at: &str| {
        let mut plain = reply(id, at, 0, 0);
        plain["message"]["usage"]["input_tokens"] = json!(20_000);
        plain
    };
    home.session("a.jsonl", &[plain("one", "10:00"), plain("two", "10:01")]);
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    near(&bill["usd"]["cache_rebuilt"], 0.0);
    near(&bill["usd"]["uncached_input"], 0.16);
}

#[test]
fn a_reply_that_saves_nothing_does_not_shorten_the_cache() {
    let home = Home::new();
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:00", 0, 40_000),
            reply("two", "10:01", 40_000, 0),
            reply("three", "10:11", 0, 40_000),
        ],
    );
    home.read(Client::Claude);
    let rebuilds = &home.bill(&["--client", "claude"])["rebuilds"];
    assert_eq!(rebuilds["pause"]["count"], 0);
    assert_eq!(rebuilds["other"]["count"], 1);
}

#[test]
fn a_compaction_within_a_minute_keeps_its_order() {
    let home = Home::new();
    let compact = json!({"type": "system", "subtype": "compact_boundary", "uuid": "c",
        "timestamp": "2026-12-01T10:02:20Z",
        "compactMetadata": {"trigger": "auto", "preTokens": 60_000, "postTokens": 10_000}});
    home.session(
        "a.jsonl",
        &[
            reply("two", "10:02", 0, 60_000),
            compact,
            reply("three", "10:02", 0, 10_000),
            reply("four", "10:03", 10_000, 500),
        ],
    );
    home.read(Client::Claude);
    let rebuilds = &home.bill(&["--client", "claude"])["rebuilds"];
    assert_eq!(rebuilds["compaction"]["count"], 1);
    assert_eq!(rebuilds["other"]["count"], 0);
    near(&rebuilds["compaction"]["usd"], 0.08);
}

#[test]
fn a_cutoff_keeps_what_the_session_started_with() {
    let home = Home::new();
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:00", 0, 40_000),
            reply("two", "10:30", 40_000, 100),
        ],
    );
    home.session("b.jsonl", &[reply("three", "10:30", 0, 20_000)]);
    home.read(Client::Claude);
    let start = &home.bill(&["--client", "claude", "--since", "2026-12-01T10:15:00Z"])["start"];
    assert_eq!(start["sessions"], 2);
    assert_eq!(start["median_tokens"], 30_000);
    near(&start["reread_usd"], 0.008);
}

#[test]
fn a_session_joined_halfway_has_no_known_start() {
    let home = Home::new();
    let first = reply("one", "10:00", 0, 40_000);
    home.session("a.jsonl", std::slice::from_ref(&first));
    transcripts::enable_for(&home.paths, &home.logs, History::New, Client::Claude).unwrap();
    let mut second = reply("two", "10:30", 40_000, 100);
    let now = time::OffsetDateTime::now_utc() + time::Duration::MINUTE;
    second["timestamp"] = json!(
        now.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    );
    home.session("a.jsonl", &[first, second]);
    transcripts::refresh_for(&home.paths, &home.logs, Client::Claude).unwrap();
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["replies"], 1);
    assert!(bill["start"].is_null());
}

#[test]
fn a_session_read_before_its_first_reply_still_has_a_start() {
    let home = Home::new();
    let opened = json!({"type": "user", "timestamp": "2026-12-01T09:59:00Z"});
    home.session("a.jsonl", std::slice::from_ref(&opened));
    home.read(Client::Claude);
    home.session("a.jsonl", &[opened, reply("one", "10:00", 0, 40_000)]);
    transcripts::refresh_for(&home.paths, &home.logs, Client::Claude).unwrap();
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["start"]["median_tokens"], 40_000);
}

#[test]
fn a_rebuild_just_before_a_compaction_is_not_blamed_on_it() {
    let home = Home::new();
    let compact = json!({"type": "system", "subtype": "compact_boundary", "uuid": "c",
        "timestamp": "2026-12-01T10:01:40Z",
        "compactMetadata": {"trigger": "auto", "preTokens": 22_000, "postTokens": 8_000}});
    let mut other = reply("two", "10:01", 0, 22_000);
    other["message"]["model"] = json!("claude-sonnet-5-6");
    let mut after = reply("three", "10:01", 0, 8_000);
    after["message"]["model"] = json!("claude-sonnet-5-6");
    home.session(
        "a.jsonl",
        &[reply("one", "10:00", 0, 20_000), other, compact, after],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["rebuilds"]["model_change"]["count"], 1);
    assert_eq!(bill["rebuilds"]["compaction"]["count"], 1);
    let text = String::from_utf8(home.run(&["--client", "claude"]).stdout).unwrap();
    assert!(text.contains("3 replies in 1 session,"), "{text}");
    assert!(text.contains("after compacting: 1 time,"), "{text}");
}

#[test]
fn a_compaction_without_its_final_size_is_still_the_cause() {
    let home = Home::new();
    let compact = json!({"type": "system", "subtype": "compact_boundary", "uuid": "c",
        "timestamp": "2026-12-01T10:02:20Z",
        "compactMetadata": {"trigger": "auto", "preTokens": 60_000}});
    home.session(
        "a.jsonl",
        &[
            reply("one", "10:02", 0, 60_000),
            compact,
            reply("two", "10:02", 0, 10_000),
        ],
    );
    home.read(Client::Claude);
    let bill = home.bill(&["--client", "claude"]);
    assert_eq!(bill["rebuilds"]["compaction"]["count"], 1);
}

#[test]
fn daily_costs_include_agents_but_long_prompts_only_count_main_replies() {
    let home = Home::new();
    let mut agent = reply("agent", "23:59", 0, 210_000);
    agent["isSidechain"] = json!(true);
    let mut later = reply("later", "00:00", 100_000, 110_000);
    later["timestamp"] = json!("2026-12-03T00:00:00Z");
    home.session(
        "a.jsonl",
        &[
            reply("early", "10:00", 0, 210_000),
            reply("exact", "11:00", 0, 200_000),
            agent,
            later,
        ],
    );
    home.read(Client::Claude);
    let args = ["--client", "claude", "--since", "2026-12-01T11:00:00Z"];
    let bill = home.bill(&args);
    let days = bill["days"].as_array().unwrap();
    assert_eq!(days.len(), 2);
    assert_eq!(days[0]["day"], "2026-12-01");
    assert_eq!(days[0]["replies"], 2);
    near(&days[0]["usd"], 3.284);
    assert_eq!(days[1]["day"], "2026-12-03");
    assert_eq!(days[1]["replies"], 1);
    near(
        &bill["usd"]["total"],
        3.284 + days[1]["usd"].as_f64().unwrap(),
    );
    assert_eq!(bill["long"]["over_tokens"], 200_000);
    assert_eq!(bill["long"]["replies"], 1);
    assert_eq!(bill["long"]["usd"], days[1]["usd"]);
    let out = home.run(&args);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("  Replies with more than 200,000 tokens of conversation: 1, $0.90\n"),
        "{text}"
    );
}
