//! End-to-end tests for reversible breadcrumb compression and artifact retrieval.
//!
//! Validates that optimization hooks save raw outputs to the artifact store,
//! emit compact retrieval breadcrumbs, and allow lossless reconstruction via
//! `kedvio expand <id>` and artifact inspection commands.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::Cursor;

use kedvio::commands::expand::{
    list_artifacts_with_writer, prune_artifacts_with_writer, run_with_writer,
};
use kedvio::core::paths::KedvioPaths;
use kedvio::optimizer::run_claude_hook;
use kedvio::state::artifacts::ArtifactStore;
use tempfile::TempDir;

fn setup_test_env(temp: &TempDir) -> KedvioPaths {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().expect("ensure directories");
    // Enable optimizer marker
    fs::write(&paths.optimizer_enabled, b"enabled\n").expect("enable optimizer");
    paths
}

#[test]
fn test_reversible_breadcrumb_hook_roundtrip() {
    let temp = TempDir::new().expect("tempdir");
    let paths = setup_test_env(&temp);

    // Generate consecutive identical warning output that triggers folding
    let mut raw_output = String::new();
    for _ in 0..50 {
        raw_output.push_str("warning: unused import: `std::time::Duration`\n");
    }
    raw_output.push_str("warning: `my-crate` (lib) generated 50 warnings\n");

    let event = serde_json::json!({
        "session_id": "test-session-1",
        "tool_name": "Bash",
        "tool_input": { "command": "cargo check --token private-command-secret" },
        "tool_response": { "stdout": raw_output }
    });

    let input_bytes = serde_json::to_vec(&event).expect("serialize event");
    let mut stdin_cursor = Cursor::new(input_bytes);
    let mut stdout_buf = Vec::new();

    run_claude_hook(&paths, &mut stdin_cursor, &mut stdout_buf);

    let output_str = String::from_utf8(stdout_buf).expect("utf-8 output");
    let modified_event: serde_json::Value =
        serde_json::from_str(&output_str).expect("valid json output");

    let final_stdout = modified_event["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
        .as_str()
        .expect("stdout string");

    // Output must be compressed (shorter than raw)
    assert!(
        final_stdout.len() < raw_output.len(),
        "folded output must be smaller than raw input"
    );

    // Output must contain the retrieval breadcrumb
    assert!(
        final_stdout.contains("[Kedvio: Folded"),
        "stdout must contain breadcrumb tag"
    );
    assert!(
        final_stdout.contains("Retrieve full output with 'kedvio expand "),
        "stdout must contain expand instruction"
    );

    // Extract artifact ID from breadcrumb
    let marker = "Retrieve full output with 'kedvio expand ";
    let start_idx = final_stdout.find(marker).expect("marker found") + marker.len();
    let end_idx = final_stdout[start_idx..]
        .find('\'')
        .expect("closing quote found")
        + start_idx;
    let artifact_short_id = &final_stdout[start_idx..end_idx];
    assert_eq!(artifact_short_id.len(), 12);

    // Test expanding using short prefix
    let mut expanded_buf = Vec::new();
    run_with_writer(
        &paths,
        artifact_short_id,
        None,
        None,
        false,
        &mut expanded_buf,
    )
    .expect("expand artifact with short id");

    let recovered_content = String::from_utf8(expanded_buf).expect("utf-8 content");
    assert_eq!(
        recovered_content, raw_output,
        "lossless recovery of original tool output"
    );

    // Test metadata inspection
    let mut meta_buf = Vec::new();
    run_with_writer(&paths, artifact_short_id, None, None, true, &mut meta_buf)
        .expect("expand artifact metadata");
    let meta_str = String::from_utf8(meta_buf).expect("utf-8 meta");
    assert!(meta_str.contains("Saved output details"));
    assert!(meta_str.contains(artifact_short_id));
    assert!(!meta_str.contains("cargo check"));
    assert!(!meta_str.contains("private-command-secret"));
    let store = ArtifactStore::new(&paths.artifacts);
    let metadata = store
        .load_metadata(artifact_short_id)
        .expect("load metadata");
    assert_eq!(metadata.command, None);
    let metadata_json = fs::read_to_string(store.meta_path(&metadata.id)).expect("metadata json");
    let metadata_value: serde_json::Value =
        serde_json::from_str(&metadata_json).expect("valid metadata json");
    assert!(metadata_value.get("command").is_none());
    assert!(!metadata_json.contains("private-command-secret"));
    let mut full_id_content = Vec::new();
    run_with_writer(
        &paths,
        &metadata.id,
        None,
        None,
        false,
        &mut full_id_content,
    )
    .expect("expand artifact with full id");
    assert_eq!(full_id_content, raw_output.as_bytes());
    assert!(meta_str.contains("claude"));
}

#[test]
fn test_expand_head_and_tail_slices() {
    let temp = TempDir::new().expect("tempdir");
    let paths = setup_test_env(&temp);
    let store = ArtifactStore::new(&paths.artifacts);

    let multiline_content = (1..=20)
        .map(|i| format!("Line {i}"))
        .collect::<Vec<_>>()
        .join("\n");

    let meta = store
        .store(&multiline_content, Some("test"), Some("seq 20"))
        .expect("store artifact");

    // Test --head 3
    let mut head_buf = Vec::new();
    run_with_writer(&paths, &meta.id, Some(3), None, false, &mut head_buf).expect("head slice");
    let head_str = String::from_utf8(head_buf).expect("utf-8");
    assert!(head_str.contains("Line 1\nLine 2\nLine 3"));
    assert!(head_str.contains("... [17 lines remaining]"));

    // Test --tail 3
    let mut tail_buf = Vec::new();
    run_with_writer(&paths, &meta.id, None, Some(3), false, &mut tail_buf).expect("tail slice");
    let tail_str = String::from_utf8(tail_buf).expect("utf-8");
    assert!(tail_str.contains("Line 18\nLine 19\nLine 20"));

    // Test both --head 2 and --tail 2
    let mut both_buf = Vec::new();
    run_with_writer(&paths, &meta.id, Some(2), Some(2), false, &mut both_buf).expect("both slices");
    let both_str = String::from_utf8(both_buf).expect("utf-8");
    assert!(both_str.contains("Line 1\nLine 2"));
    assert!(both_str.contains("---"));
    assert!(both_str.contains("Line 19\nLine 20"));
}

#[test]
fn test_artifacts_list_and_prune_commands() {
    let temp = TempDir::new().expect("tempdir");
    let paths = setup_test_env(&temp);
    let store = ArtifactStore::new(&paths.artifacts);

    store
        .store("first artifact", Some("claude"), Some("cargo test"))
        .expect("store first");
    store
        .store("second artifact", Some("opencode"), Some("npm test"))
        .expect("store second");

    // Test list text table
    let mut list_buf = Vec::new();
    list_artifacts_with_writer(&paths, false, &mut list_buf).expect("list text");
    let list_str = String::from_utf8(list_buf).expect("utf-8");
    assert!(list_str.contains("Saved outputs (2)"));
    assert!(list_str.contains("claude"));
    assert!(list_str.contains("cargo test"));
    assert!(list_str.contains("opencode"));
    assert!(list_str.contains("npm test"));

    // Test list JSON
    let mut json_buf = Vec::new();
    list_artifacts_with_writer(&paths, true, &mut json_buf).expect("list json");
    let parsed: Vec<serde_json::Value> =
        serde_json::from_slice(&json_buf).expect("valid json list");
    assert_eq!(parsed.len(), 2);

    // Test prune command
    let mut prune_buf = Vec::new();
    prune_artifacts_with_writer(&paths, 0, 0, &mut prune_buf).expect("prune");
    let prune_str = String::from_utf8(prune_buf).expect("utf-8");
    assert!(prune_str.contains("Saved output cleanup complete"));
    assert!(prune_str.contains("Removed:   2 saved outputs"));

    // Verify list is now empty
    let mut empty_buf = Vec::new();
    list_artifacts_with_writer(&paths, false, &mut empty_buf).expect("list empty");
    let empty_str = String::from_utf8(empty_buf).expect("utf-8");
    assert!(empty_str.contains("Saved outputs (0)"));
    assert!(empty_str.contains("No saved outputs found"));
}

#[test]
fn test_expand_error_handling() {
    let temp = TempDir::new().expect("tempdir");
    let paths = setup_test_env(&temp);
    let store = ArtifactStore::new(&paths.artifacts);

    // Non-existent ID
    let mut buf = Vec::new();
    let err = run_with_writer(&paths, "nonexistent123", None, None, false, &mut buf)
        .expect_err("should fail for nonexistent artifact");
    assert!(err.to_string().contains("not found"));

    // Empty ID
    let err_empty = run_with_writer(&paths, "", None, None, false, &mut buf)
        .expect_err("should fail for empty id");
    assert!(err_empty.to_string().contains("empty"));

    // Ambiguous prefix: create two artifacts with identical prefix
    let log1 = paths.artifacts.join("abcdef1111111111.log");
    let meta1 = paths.artifacts.join("abcdef1111111111.meta.json");
    let log2 = paths.artifacts.join("abcdef2222222222.log");
    let meta2 = paths.artifacts.join("abcdef2222222222.meta.json");

    fs::write(&log1, b"content 1").expect("write log1");
    fs::write(&meta1, b"{}").expect("write meta1");
    fs::write(&log2, b"content 2").expect("write log2");
    fs::write(&meta2, b"{}").expect("write meta2");

    let err_ambig = store
        .resolve_id("abcdef")
        .expect_err("ambiguous prefix must error");
    assert!(err_ambig.to_string().contains("ambiguous"));
}

#[test]
fn an_artifact_id_is_never_a_path() {
    let temp = TempDir::new().expect("tempdir");
    let paths = setup_test_env(&temp);
    let store = ArtifactStore::new(&paths.artifacts);
    let outside = paths.artifacts.parent().expect("parent").join("abc");
    fs::write(outside.with_extension("log"), "outside").expect("write");

    for id in ["../abc", outside.to_str().expect("path"), "abc/../../abc"] {
        let error = store
            .load_content(id)
            .expect_err("must not leave the store");
        assert!(error.to_string().contains("not found"), "{error}");
    }
}

fn search(content: &str, query: &str, extra: &[&str]) -> std::process::Output {
    let temp = TempDir::new().unwrap();
    let paths = setup_test_env(&temp);
    let meta = ArtifactStore::new(&paths.artifacts)
        .store(content, None, None)
        .unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("HOME", temp.path())
        .env("KEDVIO_ROOT", temp.path().join("kedvio_root"))
        .args(["expand", meta.short_id(), "--find", query])
        .args(extra)
        .output()
        .unwrap()
}

fn found(content: &str, query: &str) -> String {
    let out = search(content, query, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn find_merges_context_and_numbers_literal_matches() {
    assert_eq!(
        found("x.y\na\nb\nX.Y\nc\nd\nxay\ne\nf\nx.Y", "x.y"),
        "1:x.y\n2-a\n3-b\n4:X.Y\n5-c\n6-d\n--\n8-e\n9-f\n10:x.Y\n"
    );
    assert_eq!(found("xay", "X.y"), "No lines contain \"X.y\".\n");
}

#[test]
fn find_limits_matches_and_clips_unicode() {
    let output = found(&"hit\n".repeat(53), "hit");
    assert_eq!(output.matches(":hit").count(), 50);
    assert!(output.ends_with("3 more lines matched. Try narrower text.\n"));
    let wide = "界".repeat(600);
    let output = found(&format!("{wide}Écho{wide}\n{wide}"), "éCHO");
    assert!(output.starts_with("1:…") && output.contains("Écho") && output.contains("…\n2-"));
    assert!(output.lines().all(|line| line.chars().count() <= 504));
}

#[test]
fn find_rejects_empty_text_and_other_views() {
    assert!(!search("a", "", &[]).status.success());
    for args in [&["--head", "1"][..], &["--tail", "1"], &["--meta"]] {
        assert!(!search("a", "a", args).status.success());
    }
}
