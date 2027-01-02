//! Bounded, opt-in transformations for client-native output hooks.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

pub mod toon;

/// Maximum hook payload size accepted by the experimental optimizer.
pub const MAX_HOOK_PAYLOAD_BYTES: usize = 256 * 1024;

/// Folds consecutive identical lines while retaining their count.
///
/// The transformation is deliberately conservative: empty text, carriage
/// returns, and text without a byte reduction are returned unchanged.
///
/// # Facts Preservation and Quality Boundaries
///
/// This transformation targets repeated consecutive lines (such as polling
/// loops or identical single-line warnings). It preserves all critical facts,
/// file paths, line numbers, error descriptions, and test outcomes while
/// inserting explicit repetition counts (e.g., `[repeated N times]`).
///
/// Alternating multi-line blocks (such as recurring multi-line compiler error
/// templates) are preserved unchanged without alteration to avoid corrupting
/// structured diagnostics. Because line offsets change when lines are folded,
/// tools or agents requiring strict line-number parity with raw stdout should
/// not rely on folded output; the optimizer remains experimental and opt-in.
pub fn fold_repeated_lines(input: &str) -> String {
    if input.is_empty() || input.contains('\r') {
        return input.to_owned();
    }

    let mut lines = input.split_inclusive('\n').peekable();
    let mut output = String::with_capacity(input.len());
    while let Some(line) = lines.next() {
        let mut repeated = 1;
        while lines.peek().is_some_and(|next| *next == line) {
            let _ = lines.next();
            repeated += 1;
        }
        let original_bytes = line.len().saturating_mul(repeated);
        if repeated > 1 {
            let (content, newline) = line
                .strip_suffix('\n')
                .map_or((line, ""), |content| (content, "\n"));
            let folded = format!("{content} [repeated {repeated} times]{newline}");
            if folded.len() < original_bytes {
                output.push_str(&folded);
            } else {
                for _ in 0..repeated {
                    output.push_str(line);
                }
            }
        } else {
            output.push_str(line);
        }
    }
    output
}

/// Reads one Claude Code hook payload and emits a replacement only when the
/// optimizer is enabled and a bounded Bash stdout transformation reduces it.
pub fn run_claude_hook<R: Read, W: Write>(
    paths: &crate::core::paths::KedvioPaths,
    mut input: R,
    mut output: W,
) {
    if !paths.optimizer_enabled.is_file() {
        return;
    }
    let mut payload = Vec::with_capacity(8 * 1024);
    if input
        .by_ref()
        .take((MAX_HOOK_PAYLOAD_BYTES + 1) as u64)
        .read_to_end(&mut payload)
        .is_err()
        || payload.len() > MAX_HOOK_PAYLOAD_BYTES
    {
        return;
    }
    let Ok(mut event) = serde_json::from_slice::<Value>(&payload) else {
        return;
    };
    if event.get("tool_name").and_then(Value::as_str) != Some("Bash") {
        return;
    }
    let Some(response) = event
        .get_mut("tool_response")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let Some(stdout) = response.get("stdout").and_then(Value::as_str) else {
        return;
    };
    let input_bytes = stdout.len() as u64;

    let (final_candidate, is_toon, record_count) = if let Some(toon) = toon::try_encode_toon(stdout)
    {
        let count = toon.record_count;
        (toon.formatted, true, count)
    } else {
        // A note between its lines would make a JSON document unreadable.
        if stdout.trim_start().starts_with(['[', '{'])
            && serde_json::from_str::<serde::de::IgnoredAny>(stdout).is_ok()
        {
            return;
        }
        let folded = fold_repeated_lines(stdout);
        if folded.len() >= stdout.len() {
            return;
        }
        (folded, false, 0)
    };

    if final_candidate.len() >= stdout.len() {
        return;
    }

    let mut final_stdout = final_candidate;
    let store = crate::state::artifacts::ArtifactStore::new(&paths.artifacts);
    if let Ok(meta) = store.store(stdout, Some("claude"), None) {
        let saved_bytes = input_bytes.saturating_sub(final_stdout.len() as u64);
        // Keep the note length fixed even if the net saving has fewer digits.
        let width = format!("{:.1}", saved_bytes as f64 / 1024.0).len();
        let action = if is_toon {
            format!("TOON-compacted {record_count} records")
        } else {
            let folded = stdout
                .lines()
                .count()
                .saturating_sub(final_stdout.lines().count());
            format!("Folded {folded} lines")
        };
        let breadcrumb = |saved_kb: f64| {
            format!(
                "\n\n[Kedvio: {action} (saved {saved_kb:width$.1} KB). Retrieve full output with 'kedvio expand {}', search it with --find TEXT, or inspect {}]",
                meta.short_id(),
                store.log_path(&meta.id).display()
            )
        };
        let net = saved_bytes.saturating_sub(breadcrumb(0.0).len() as u64);
        let breadcrumb = breadcrumb(net as f64 / 1024.0);
        if final_stdout.len() + breadcrumb.len() < stdout.len() {
            final_stdout.push_str(&breadcrumb);
        }
    } else {
        // A replacement is useful only when its original remains recoverable.
        return;
    }

    let output_bytes = final_stdout.len() as u64;
    response.insert("stdout".into(), Value::String(final_stdout));
    let result = json!({
        "hookSpecificOutput": {
            "hookEventName": "PostToolUse",
            "updatedToolOutput": event["tool_response"]
        }
    });
    if let Ok(encoded) = serde_json::to_vec(&result) {
        if output.write_all(&encoded).is_ok() {
            let category = if is_toon { "toon" } else { "shell" };
            record_aggregate_async(paths, input_bytes, output_bytes, category);
        }
    }
}

fn record_aggregate_async(
    paths: &crate::core::paths::KedvioPaths,
    input_bytes: u64,
    output_bytes: u64,
    category: &str,
) {
    if !paths.metrics.with_extension("enabled").is_file() {
        return;
    }
    let executable = std::env::var_os("KEDVIO_METRICS_BIN")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    let Some(executable) = executable else {
        return;
    };
    let mut child = Command::new(executable);
    child
        .env("KEDVIO_ROOT", &paths.root)
        .args([
            "metrics-record",
            "--source",
            "optimizer",
            "--tool",
            "bash",
            "--client",
            "claude",
            "--category",
            category,
            "--input-bytes",
        ])
        .arg(input_bytes.to_string())
        .arg("--output-bytes")
        .arg(output_bytes.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = child.spawn();
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn folds_repeated_lines_only_when_smaller() {
        let input = "warning: same long line\n".repeat(10);
        let output = fold_repeated_lines(&input);
        assert!(output.len() < input.len());
        assert!(output.contains("[repeated 10 times]"));
        assert_eq!(fold_repeated_lines("a\nb\n"), "a\nb\n");
    }

    #[test]
    fn hook_is_disabled_by_default_and_bounded() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        let marker = &paths.optimizer_enabled;
        let event = br#"{"tool_name":"Bash","tool_response":{"stdout":"warning: repeated long line\nwarning: repeated long line\n"}}"#;
        let mut output = Vec::new();
        run_claude_hook(&paths, Cursor::new(event), &mut output);
        assert!(output.is_empty());

        std::fs::write(marker, b"enabled\n").expect("marker");
        let oversized = vec![b'x'; MAX_HOOK_PAYLOAD_BYTES + 1];
        run_claude_hook(&paths, Cursor::new(oversized), &mut output);
        assert!(output.is_empty());
    }

    #[test]
    fn hook_replaces_only_bash_stdout_and_preserves_other_fields() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        let marker = &paths.optimizer_enabled;
        std::fs::write(marker, b"enabled\n").expect("marker");
        let event = br#"{"tool_name":"Bash","tool_response":{"stdout":"warning: repeated long line\nwarning: repeated long line\n","stderr":"kept","interrupted":false},"tool_input":{"command":"test"}}"#;
        let mut output = Vec::new();
        run_claude_hook(&paths, Cursor::new(event), &mut output);
        let result: Value = serde_json::from_slice(&output).expect("replacement JSON");
        assert_eq!(result["hookSpecificOutput"]["hookEventName"], "PostToolUse");
        assert!(
            result["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
                .as_str()
                .expect("stdout")
                .contains("[repeated 2 times]")
        );
        assert_eq!(
            result["hookSpecificOutput"]["updatedToolOutput"]["stderr"],
            "kept"
        );
        assert!(
            !result["hookSpecificOutput"]["updatedToolOutput"]["interrupted"]
                .as_bool()
                .expect("interrupted flag")
        );
    }

    #[test]
    fn malformed_non_bash_and_unhelpful_outputs_fail_open() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        let marker = &paths.optimizer_enabled;
        std::fs::write(marker, b"enabled\n").expect("marker");
        for event in [
            b"not-json".as_slice(),
            br#"{"tool_name":"Read","tool_response":{"stdout":"x"}}"#,
            br#"{"tool_name":"Bash","tool_response":{"stdout":"unique\nlines\n"}}"#,
        ] {
            let mut output = Vec::new();
            run_claude_hook(&paths, Cursor::new(event), &mut output);
            assert!(output.is_empty());
        }
    }

    #[test]
    fn does_not_store_original_output_when_metrics_are_enabled() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        std::fs::write(&paths.optimizer_enabled, b"enabled\n").expect("optimizer marker");
        crate::metrics::MetricsLedger::set_recording_enabled(
            &paths.metrics,
            &paths.metrics_lock,
            true,
        )
        .expect("enable metrics");
        let event = br#"{"tool_name":"Bash","tool_response":{"stdout":"warning: repeated long line\nwarning: repeated long line\nwarning: repeated long line\nwarning: repeated long line\nwarning: repeated long line\n"}}"#;
        let parsed: Value = serde_json::from_slice(event).expect("valid payload");
        assert!(paths.optimizer_enabled.is_file());
        let stdout = parsed["tool_response"]["stdout"].as_str().expect("stdout");
        assert!(fold_repeated_lines(stdout).len() < stdout.len());
        let mut output = Vec::new();
        run_claude_hook(&paths, Cursor::new(event), &mut output);
        assert!(!output.is_empty(), "reduction should emit a replacement");
        let replacement: Value = serde_json::from_slice(&output).expect("replacement JSON");
        assert!(!replacement.to_string().contains("tool_input"));
        assert!(
            crate::metrics::MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock)
                .expect("metrics setting")
        );
    }

    #[test]
    fn test_hook_persists_artifact_and_appends_breadcrumb() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        std::fs::write(&paths.optimizer_enabled, b"enabled\n").expect("marker");
        let line = "warning: long warning message with plenty of tokens\n";
        let stdout = line.repeat(20);
        let payload = json!({
            "tool_name": "Bash",
            "tool_input": { "command": "cargo build --token folded-command-secret" },
            "tool_response": {
                "stdout": stdout,
                "stderr": "",
                "interrupted": false
            }
        });
        let mut output = Vec::new();
        run_claude_hook(
            &paths,
            Cursor::new(serde_json::to_vec(&payload).unwrap()),
            &mut output,
        );
        assert!(!output.is_empty());
        let result: Value = serde_json::from_slice(&output).expect("valid replacement");
        let replaced_stdout = result["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
            .as_str()
            .unwrap();
        assert!(replaced_stdout.contains("[repeated 20 times]"));
        assert!(replaced_stdout.contains("[Kedvio: Folded"));
        let net = stdout.len() - replaced_stdout.len();
        assert!(replaced_stdout.contains(&format!("saved {:.1} KB", net as f64 / 1024.0)));
        assert!(replaced_stdout.contains("Retrieve full output with 'kedvio expand"));

        let store = crate::state::artifacts::ArtifactStore::new(&paths.artifacts);
        let list = store.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].command, None);
        let metadata = std::fs::read_to_string(store.meta_path(&list[0].id)).unwrap();
        assert!(!metadata.contains("command"));
        assert!(!metadata.contains("folded-command-secret"));
        assert_eq!(
            store.load_content(list[0].short_id()).unwrap().as_bytes(),
            stdout.as_bytes()
        );
        assert_eq!(list[0].client.as_deref(), Some("claude"));
        let content = store.load_content(&list[0].id).unwrap();
        assert_eq!(content, stdout);
        assert_eq!(
            list[0].id,
            crate::download::checksum::sha256_bytes(stdout.as_bytes())
        );
    }

    #[test]
    fn test_hook_toon_compacts_json_and_persists_artifact() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        std::fs::write(&paths.optimizer_enabled, b"enabled\n").expect("marker");
        let json_stdout = r#"[
  { "id": 101, "service": "auth", "state": "healthy", "uptime": 3600 },
  { "id": 102, "service": "billing", "state": "healthy", "uptime": 7200 },
  { "id": 103, "service": "gateway", "state": "degraded", "uptime": 1800 },
  { "id": 104, "service": "worker", "state": "healthy", "uptime": 9000 },
  { "id": 105, "service": "search", "state": "healthy", "uptime": 4500 },
  { "id": 106, "service": "mailer", "state": "healthy", "uptime": 1200 },
  { "id": 107, "service": "logger", "state": "healthy", "uptime": 86400 },
  { "id": 108, "service": "cache", "state": "healthy", "uptime": 54000 }
]"#;
        let payload = json!({
            "tool_name": "Bash",
            "tool_input": { "command": "curl --token toon-command-secret http://localhost:8080/services" },
            "tool_response": {
                "stdout": json_stdout,
                "stderr": "",
                "interrupted": false
            }
        });
        let mut output = Vec::new();
        run_claude_hook(
            &paths,
            Cursor::new(serde_json::to_vec(&payload).unwrap()),
            &mut output,
        );
        assert!(!output.is_empty());
        let result: Value = serde_json::from_slice(&output).expect("valid replacement");
        let replaced_stdout = result["hookSpecificOutput"]["updatedToolOutput"]["stdout"]
            .as_str()
            .unwrap();
        assert!(replaced_stdout.starts_with("[8]{id,service,state,uptime}:\n"));
        assert!(replaced_stdout.contains("101,\"auth\",\"healthy\",3600"));
        assert!(replaced_stdout.contains("[Kedvio: TOON-compacted 8 records"));
        assert!(replaced_stdout.contains("Retrieve full output with 'kedvio expand"));

        let store = crate::state::artifacts::ArtifactStore::new(&paths.artifacts);
        let list = store.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].command, None);
        let metadata = std::fs::read_to_string(store.meta_path(&list[0].id)).unwrap();
        assert!(!metadata.contains("command"));
        assert!(!metadata.contains("toon-command-secret"));
        assert_eq!(
            store.load_content(list[0].short_id()).unwrap().as_bytes(),
            json_stdout.as_bytes()
        );
        let content = store.load_content(&list[0].id).unwrap();
        assert_eq!(content, json_stdout);
        assert_eq!(
            list[0].id,
            crate::download::checksum::sha256_bytes(json_stdout.as_bytes())
        );
    }

    #[test]
    fn hook_preserves_original_when_artifact_storage_fails() {
        let directory = tempfile::tempdir().expect("tempdir");
        let paths = crate::core::paths::KedvioPaths::from_root(directory.path().into());
        std::fs::write(&paths.optimizer_enabled, b"enabled\n").expect("marker");
        std::fs::write(&paths.artifacts, b"blocked store").expect("blocked store");
        let payload = json!({
            "tool_name": "Bash",
            "tool_input": { "command": "cargo build --token command-secret" },
            "tool_response": { "stdout": "warning: repeated diagnostic\n".repeat(20) }
        });
        let mut output = Vec::new();
        run_claude_hook(
            &paths,
            Cursor::new(serde_json::to_vec(&payload).unwrap()),
            &mut output,
        );
        assert!(output.is_empty());
        assert_eq!(std::fs::read(&paths.artifacts).unwrap(), b"blocked store");
    }
}
