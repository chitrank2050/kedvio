//! Per-response timeline and compactions from invented transcripts: content-free, per session,
//! carried across refreshes and limited to what happened after consent when asked.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, Client, History},
};
use std::{fs, path::Path};

fn setup() -> (tempfile::TempDir, KedvioPaths, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let root = temp.path().join("logs");
    fs::create_dir(&root).unwrap();
    (temp, paths, root)
}

fn claude(id: &str, at: &str, input: u64, sidechain: bool) -> String {
    format!(
        "{{\"type\":\"assistant\",\"version\":\"2.1.334\",\"timestamp\":\"{at}\",\"isSidechain\":{sidechain},\"sessionId\":\"SESSION-UUID-SECRET\",\"cwd\":\"/SECRET/PROJECT\",\"message\":{{\"id\":\"{id}\",\"model\":\"claude-opus-5-5\",\"content\":[{{\"type\":\"text\",\"text\":\"SECRET CONTENT\"}}],\"stop_reason\":\"end_turn\",\"usage\":{{\"input_tokens\":{input},\"cache_read_input_tokens\":1000,\"cache_creation_input_tokens\":200,\"output_tokens\":30}}}}}}\n"
    )
}

fn boundary(at: &str) -> String {
    boundary_id(at, &format!("uuid-{at}"))
}

fn boundary_id(at: &str, uuid: &str) -> String {
    format!(
        "{{\"type\":\"system\",\"subtype\":\"compact_boundary\",\"uuid\":\"{uuid}\",\"timestamp\":\"{at}\",\"content\":\"SECRET SUMMARY\",\"compactMetadata\":{{\"trigger\":\"auto\",\"preTokens\":150000,\"postTokens\":12000,\"durationMs\":900}}}}\n"
    )
}

fn state_text(paths: &KedvioPaths) -> String {
    fn walk(dir: &Path, out: &mut String) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if let Ok(text) = fs::read_to_string(&path) {
                out.push_str(&text);
            }
        }
    }
    let mut text = String::new();
    walk(&paths.root, &mut text);
    text
}

#[test]
fn claude_timeline_keeps_minutes_sessions_models_and_compactions_only() {
    let (_temp, paths, root) = setup();
    fs::write(
        root.join("first-session.jsonl"),
        claude("msg_a", "2026-12-04T10:00:42.512Z", 50, false)
            + &boundary("2026-12-04T10:03:10Z")
            + &claude("msg_b", "2026-12-04T10:05:10Z", 60, true),
    )
    .unwrap();
    fs::write(
        root.join("second-session.jsonl"),
        claude("msg_c", "2026-12-04T09:00:00Z", 70, false),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();

    let timeline = transcripts::timeline_for(&paths, Client::Claude).unwrap();
    assert!(timeline.enabled);
    let points = &timeline.points;
    assert_eq!(points.len(), 3);
    // Oldest first, truncated to the minute.
    assert_eq!(points[0].point.at, "2026-12-04T09:00:00Z");
    assert_eq!(points[1].point.at, "2026-12-04T10:00:00Z");
    assert_eq!(points[2].point.at, "2026-12-04T10:05:00Z");
    assert_eq!(points[1].counts.input, Some(1250));
    assert_eq!(points[1].point.model.as_deref(), Some("claude-opus-5-5"));
    assert!(!points[1].point.agent && points[2].point.agent);
    // One file is one session; different files differ.
    assert_eq!(points[1].point.session, points[2].point.session);
    assert_ne!(points[0].point.session, points[1].point.session);
    assert_eq!(points[0].point.session.len(), 16);

    assert_eq!(timeline.compactions.len(), 1);
    let compaction = &timeline.compactions[0];
    assert_eq!(compaction.at, "2026-12-04T10:03:00Z");
    assert_eq!(compaction.session, points[1].point.session);
    assert_eq!(
        (compaction.before, compaction.after, compaction.automatic),
        (Some(150_000), Some(12_000), Some(true))
    );

    // A refresh that finds nothing new keeps the same timeline.
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let again = transcripts::timeline_for(&paths, Client::Claude).unwrap();
    assert_eq!(again.points.len(), 3);
    assert_eq!(again.compactions.len(), 1);

    let state = state_text(&paths);
    for secret in [
        "SECRET",
        "msg_a",
        "SESSION-UUID",
        "first-session",
        "10:00:42",
    ] {
        assert!(!state.contains(secret), "state holds {secret}");
    }
    let output = serde_json::to_string(&timeline).unwrap();
    assert!(!output.contains("SECRET") && !output.contains("msg_"));
}

fn codex_meta() -> String {
    "{\"timestamp\":\"2026-12-04T10:00:00Z\",\"type\":\"session_meta\",\"payload\":{\"id\":\"PRIVATE\",\"cli_version\":\"0.172.0\"}}\n".into()
}
fn codex_context(model: &str) -> String {
    format!(
        "{{\"timestamp\":\"2026-12-04T10:00:01Z\",\"type\":\"turn_context\",\"payload\":{{\"turn_id\":\"t\",\"cwd\":\"/SECRET\",\"model\":\"{model}\"}}}}\n"
    )
}
fn codex_usage(id: &str, at: &str, input: u64) -> String {
    format!(
        "{{\"timestamp\":\"{at}\",\"type\":\"token_usage_record\",\"payload\":{{\"session_id\":\"PRIVATE\",\"response_id\":\"{id}\",\"usage\":{{\"input_tokens\":{input},\"cached_input_tokens\":100,\"cache_write_input_tokens\":0,\"output_tokens\":40,\"reasoning_output_tokens\":5}}}}}}\n"
    )
}
fn codex_window(window: u64) -> String {
    format!(
        "{{\"timestamp\":\"2026-12-04T10:00:03Z\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"model_context_window\":{window},\"last_token_usage\":{{}},\"total_token_usage\":{{}}}}}}}}\n"
    )
}

#[test]
fn codex_timeline_carries_model_and_window_across_refreshes() {
    let (_temp, paths, root) = setup();
    let file = root.join("rollout.jsonl");
    let odd = "{\"timestamp\":\"2026-12-04T10:00:02Z\",\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":\"not an object\"}}\n";
    fs::write(
        &file,
        codex_meta()
            + &codex_context("gpt-5.5-codex")
            + &codex_usage("resp_1", "2026-12-04T10:00:02Z", 900)
            + odd
            + &codex_window(272_000),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Codex).unwrap();
    let report = transcripts::refresh_for(&paths, &root, Client::Codex).unwrap();
    // A context record of an unexpected shape is ignored, never counted as rejected.
    assert_eq!(report.coverage.rejected, 0);

    // Appended later: read from the checkpoint, still knowing the model and window.
    let mut text = fs::read_to_string(&file).unwrap();
    text += &codex_usage("resp_2", "2026-12-04T10:07:00Z", 1500);
    // Two compactions of forked threads share a window ID; each counts.
    for at in ["2026-12-04T10:08:00Z", "2026-12-04T10:25:00Z"] {
        text += &format!(
            "{{\"timestamp\":\"{at}\",\"type\":\"compacted\",\"payload\":{{\"message\":\"SECRET SUMMARY\",\"window_id\":\"shared-window\",\"replacement_history\":[]}}}}\n"
        );
    }
    fs::write(&file, text).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Codex).unwrap();

    let timeline = transcripts::timeline_for(&paths, Client::Codex).unwrap();
    assert_eq!(timeline.adapter, "codex_native");
    let points = &timeline.points;
    assert_eq!(points.len(), 2);
    assert_eq!(points[0].point.model.as_deref(), Some("gpt-5.5-codex"));
    assert_eq!(points[0].point.window, None);
    assert_eq!(points[1].point.model.as_deref(), Some("gpt-5.5-codex"));
    assert_eq!(points[1].point.window, Some(272_000));
    assert_eq!(points[1].counts.input, Some(1500));
    assert_eq!(timeline.compactions.len(), 2);
    assert_eq!(timeline.compactions[0].before, None);
    assert!(!state_text(&paths).contains("SECRET"));
}

#[test]
fn new_history_leaves_out_earlier_compactions_and_reset_clears_the_timeline() {
    let (_temp, paths, root) = setup();
    let file = root.join("session.jsonl");
    fs::write(&file, boundary("2020-01-01T00:00:00Z")).unwrap();
    transcripts::enable_for(&paths, &root, History::New, Client::Claude).unwrap();
    let now = time::OffsetDateTime::now_utc() + time::Duration::minutes(1);
    let now = now
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let mut text = fs::read_to_string(&file).unwrap();
    text += &boundary("2020-01-01T00:05:00Z");
    text += &boundary(&now);
    text += &claude("msg_new", &now, 10, false);
    fs::write(&file, text).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let timeline = transcripts::timeline_for(&paths, Client::Claude).unwrap();
    assert_eq!(timeline.points.len(), 1);
    assert_eq!(timeline.compactions.len(), 1);

    transcripts::reset_for(&paths, Client::Claude).unwrap();
    let cleared = transcripts::timeline_for(&paths, Client::Claude).unwrap();
    assert!(cleared.points.is_empty() && cleared.compactions.is_empty() && !cleared.enabled);
}

fn snapshot_path(paths: &KedvioPaths) -> std::path::PathBuf {
    paths.root.join("transcripts-claude").join("snapshot.json")
}

#[test]
fn state_from_before_the_timeline_still_loads_and_gains_points_for_new_responses() {
    let (_temp, paths, root) = setup();
    fs::write(
        root.join("s.jsonl"),
        claude("msg_old", "2026-12-04T10:00:00Z", 10, false),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    // Rewrite the state as Kedvio 0.4.6 wrote it: schema 1, no timeline, no checkpoint context.
    let mut state: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(snapshot_path(&paths)).unwrap()).unwrap();
    state["schema"] = 1.into();
    state.as_object_mut().unwrap().remove("timeline");
    state.as_object_mut().unwrap().remove("compactions");
    fs::write(snapshot_path(&paths), state.to_string()).unwrap();

    let status = transcripts::status_for(&paths, Client::Claude).unwrap();
    assert_eq!(status.accepted, 1);
    assert!(
        transcripts::timeline_for(&paths, Client::Claude)
            .unwrap()
            .points
            .is_empty()
    );
    let mut text = fs::read_to_string(root.join("s.jsonl")).unwrap();
    text += &claude("msg_new", "2026-12-04T11:00:00Z", 10, false);
    fs::write(root.join("s.jsonl"), text).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(
        transcripts::timeline_for(&paths, Client::Claude)
            .unwrap()
            .points
            .len(),
        1
    );
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(snapshot_path(&paths)).unwrap()).unwrap();
    assert_eq!(saved["schema"], 2);
}

#[test]
fn a_compaction_copied_into_another_file_counts_once_and_the_cap_drops_the_oldest() {
    let (_temp, paths, root) = setup();
    let line = boundary_id("2026-12-04T10:00:00Z", "same-uuid");
    fs::write(root.join("a.jsonl"), &line).unwrap();
    fs::write(root.join("b.jsonl"), &line).unwrap();
    // 2,003 distinct compactions in one file, one minute apart.
    let start = time::OffsetDateTime::parse(
        "2026-01-01T00:00:00Z",
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap();
    let many: String = (0..2_003)
        .map(|i| {
            let at = (start + time::Duration::minutes(i))
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap();
            boundary_id(&at, &format!("cap-{i}"))
        })
        .collect();
    fs::write(root.join("c.jsonl"), many).unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let compactions = transcripts::timeline_for(&paths, Client::Claude)
        .unwrap()
        .compactions;
    assert_eq!(compactions.len(), 2_000);
    // 2,004 distinct: the four oldest went; the copied one (newest) stayed, once.
    assert_eq!(compactions[0].at, "2026-01-01T00:04:00Z");
    assert_eq!(
        compactions
            .iter()
            .filter(|c| c.at == "2026-12-04T10:00:00Z")
            .count(),
        1
    );
}

#[test]
fn a_conflicting_response_leaves_the_timeline_and_a_rewritten_source_adds_nothing() {
    let (_temp, paths, root) = setup();
    fs::write(
        root.join("a.jsonl"),
        claude("msg_x", "2026-12-04T10:00:00Z", 10, false)
            + &claude("msg_y", "2026-12-04T10:01:00Z", 10, false),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    assert_eq!(
        transcripts::timeline_for(&paths, Client::Claude)
            .unwrap()
            .points
            .len(),
        2
    );
    // The same response with other counts makes it a conflict.
    fs::write(
        root.join("b.jsonl"),
        claude("msg_x", "2026-12-04T10:00:00Z", 99, false),
    )
    .unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let points = transcripts::timeline_for(&paths, Client::Claude)
        .unwrap()
        .points;
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].point.at, "2026-12-04T10:01:00Z");

    // Rewriting history makes the source uncertain: nothing appended to it is read.
    fs::write(
        root.join("a.jsonl"),
        claude("msg_z", "2026-12-04T10:02:00Z", 10, false)
            + &boundary("2026-12-04T10:03:00Z")
            + &claude("msg_w", "2026-12-04T10:04:00Z", 10, false),
    )
    .unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let timeline = transcripts::timeline_for(&paths, Client::Claude).unwrap();
    assert_eq!(timeline.points.len(), 1);
    assert!(timeline.compactions.is_empty());
}

#[test]
fn model_names_outside_known_families_are_stored_as_other() {
    let (_temp, paths, root) = setup();
    let named = |id: &str, minute: u32, model: &str| {
        claude(id, &format!("2026-12-04T10:{minute:02}:00Z"), 10, false)
            .replace("claude-opus-5-5", model)
    };
    fs::write(
        root.join("a.jsonl"),
        named("m1", 1, "us.anthropic.claude-sonnet-5-5-v1:0")
            + &named("m2", 2, "acme-prod-deployment")
            + &named("m3", 3, "someone/llama:7b")
            + &named("m4", 4, "arn:aws:bedrock:us-east-1:123456789012:x")
            + &named("m5", 5, "<placeholder>")
            + &named("m6", 6, "gemini-2.5-pro")
            + &named("m7", 7, "ünïcode/claude-x"),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let models: Vec<_> = transcripts::timeline_for(&paths, Client::Claude)
        .unwrap()
        .points
        .into_iter()
        .map(|p| p.point.model)
        .collect();
    assert_eq!(
        models,
        [
            Some("claude-sonnet-5-5-v1".to_string()),
            Some("other".into()),
            Some("other".into()),
            Some("other".into()),
            None,
            Some("gemini-2.5-pro".into()),
            Some("other".into())
        ]
    );
    let state = state_text(&paths);
    assert!(!state.contains("acme") && !state.contains("123456789012") && !state.contains("llama"));
}

#[test]
fn since_keeps_the_whole_minute_and_rejects_other_text() {
    let (_temp, paths, root) = setup();
    fs::write(
        root.join("a.jsonl"),
        claude("m1", "2026-12-04T11:59:59Z", 10, false)
            + &claude("m2", "2026-12-04T12:00:45Z", 10, false),
    )
    .unwrap();
    transcripts::enable_for(&paths, &root, History::Existing, Client::Claude).unwrap();
    transcripts::refresh_for(&paths, &root, Client::Claude).unwrap();
    let run = |since: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .env("KEDVIO_ROOT", &paths.root)
            .args([
                "metrics",
                "transcripts",
                "--client",
                "claude",
                "timeline",
                "--json",
                "--since",
                since,
            ])
            .output()
            .unwrap()
    };
    let output = run("2026-12-04T12:00:30Z");
    assert!(output.status.success());
    let timeline: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(timeline["points"].as_array().unwrap().len(), 1);
    assert!(!run("yesterday").status.success());
}
