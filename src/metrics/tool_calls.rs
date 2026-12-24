//! Aggregate recording of MCP tool calls from client `PostToolUse` hooks.
//!
//! Claude Code and Codex send one JSON payload per finished tool call. For tools named
//! `mcp__<server>__<tool>` this records the server, the tool, how much text the response put
//! into the conversation, the reported duration and whether the call failed. Tool input
//! (arguments) and response content are never stored. Built-in tools are ignored: they run
//! far more often and would crowd other sources out of the bounded ledger.
//!
//! The hook never writes to stdout, so it cannot change what the client sees, and any
//! malformed, oversized or unsupported payload is a silent no-op.

mod measure;

use super::{MetricEvent, MetricsLedger};
use crate::core::paths::KedvioPaths;
use measure::Call;
use std::io::Read;

/// Largest hook payload read. Larger responses are skipped rather than partially measured.
pub const MAX_TOOL_CALL_PAYLOAD_BYTES: usize = 32 * 1024 * 1024;

/// Source label for recorded MCP tool calls.
pub const SOURCE: &str = "mcp";

/// Reads one hook payload from `input` and records it when metrics recording is enabled.
pub fn run_hook<R: Read>(paths: &KedvioPaths, client: &str, input: R) {
    if !paths.metrics.with_extension("enabled").is_file() {
        return;
    }
    let Some(event) = read_event(client, input, now()) else {
        return;
    };
    // Quietly: a hook's stderr can reach the client's conversation.
    if let Err(error) = MetricsLedger::record_if_enabled(&paths.metrics, &paths.metrics_lock, event)
    {
        tracing::debug!(kind = ?error.kind(), "tool-call event not recorded");
    }
}

/// Parses a hook payload into a ledger event, or `None` when it should not be recorded.
pub fn read_event<R: Read>(
    client: &str,
    input: R,
    timestamp: Option<String>,
) -> Option<MetricEvent> {
    let client = label(client)?;
    let mut payload = Vec::with_capacity(16 * 1024);
    input
        .take((MAX_TOOL_CALL_PAYLOAD_BYTES + 1) as u64)
        .read_to_end(&mut payload)
        .ok()?;
    if payload.len() > MAX_TOOL_CALL_PAYLOAD_BYTES {
        return None;
    }
    let call: Call = serde_json::from_slice(&payload).ok()?;
    let response = call.tool_response;
    let failed = match call.hook_event_name?.as_str() {
        "PostToolUse" => response.as_ref().is_some_and(|r| r.reported_error),
        "PostToolUseFailure" => true,
        _ => return None,
    };
    let (server, tool) = mcp_name(&call.tool_name?)?;
    let bytes = match response {
        Some(response) => response.text_bytes,
        None if failed => 0,
        None => return None,
    };
    Some(MetricEvent {
        timestamp: timestamp?,
        client,
        source: SOURCE.into(),
        tool: Some(server),
        command_category: Some(tool),
        input_bytes: bytes,
        output_bytes: bytes,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: call.duration_ms,
        tool_failed: Some(failed),
    })
}

fn now() -> Option<String> {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

/// Splits `mcp__<server>__<tool>` into ledger-safe labels.
fn mcp_name(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix("mcp__")?;
    let (server, tool) = rest.split_once("__")?;
    Some((
        label(server)?,
        label(tool).unwrap_or_else(|| "other".into()),
    ))
}

/// Lowercases a name and replaces characters the ledger does not accept. Returns `None` when
/// nothing usable remains.
fn label(name: &str) -> Option<String> {
    let mut text: String = name
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    text.truncate(64);
    let start = text.find(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())?;
    Some(text[start..].to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn event(payload: Value) -> Option<MetricEvent> {
        read_event(
            "claude",
            payload.to_string().as_bytes(),
            Some("2026-12-04T10:00:00Z".into()),
        )
    }

    #[test]
    fn records_an_mcp_call_without_input_or_content() {
        let recorded = event(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "mcp__context7__resolve-library-id",
            "tool_input": {"libraryName": "secret-project"},
            "tool_response": [{"type": "text", "text": "abcdef"}],
            "tool_use_id": "toolu_1",
            "duration_ms": 420
        }))
        .unwrap();
        assert_eq!(recorded.source, "mcp");
        assert_eq!(recorded.tool.as_deref(), Some("context7"));
        assert_eq!(
            recorded.command_category.as_deref(),
            Some("resolve-library-id")
        );
        assert_eq!((recorded.input_bytes, recorded.output_bytes), (6, 6));
        assert_eq!(recorded.duration_ms, Some(420));
        assert_eq!(recorded.tool_failed, Some(false));
        let stored = serde_json::to_string(&recorded).unwrap();
        assert!(!stored.contains("secret-project") && !stored.contains("abcdef"));
    }

    #[test]
    fn ignores_built_in_tools_and_other_events() {
        assert!(
            event(
                json!({"hook_event_name": "PostToolUse", "tool_name": "Bash", "tool_response": "x"})
            )
            .is_none()
        );
        assert!(
            event(
                json!({"hook_event_name": "PreToolUse", "tool_name": "mcp__a__b", "tool_input": {}})
            )
            .is_none()
        );
        assert!(event(json!({"hook_event_name": "PostToolUse", "tool_name": "mcp__noseparator", "tool_response": "x"})).is_none());
    }

    #[test]
    fn records_failures() {
        let failed = event(json!({"hook_event_name": "PostToolUseFailure", "tool_name": "mcp__serena__find_symbol", "error": "boom"})).unwrap();
        assert_eq!(failed.tool_failed, Some(true));
        assert_eq!(failed.input_bytes, 0);
        let flagged = event(
            json!({"hook_event_name": "PostToolUse", "tool_name": "mcp__serena__find_symbol",
            "tool_response": {"isError": true, "content": [{"type": "text", "text": "no"}]}}),
        )
        .unwrap();
        assert_eq!(flagged.tool_failed, Some(true));
        assert_eq!(flagged.input_bytes, 2);
    }

    #[test]
    fn makes_names_ledger_safe() {
        let recorded = event(json!({"hook_event_name": "PostToolUse", "tool_name": "mcp__Codebase Memory__Search_Graph",
            "tool_response": "x"})).unwrap();
        assert_eq!(recorded.tool.as_deref(), Some("codebase-memory"));
        assert_eq!(recorded.command_category.as_deref(), Some("search_graph"));
        assert!(event(json!({"hook_event_name": "PostToolUse", "tool_name": "mcp__***__x", "tool_response": "x"})).is_none());
    }

    #[test]
    fn counts_text_and_embedded_resources_but_not_images() {
        let recorded = event(
            json!({"hook_event_name": "PostToolUse", "tool_name": "mcp__a__b",
            "tool_response": {"content": [
                {"type": "text", "text": "abc"},
                {"type": "image", "data": "aGVsbG8gd29ybGQ=", "mimeType": "image/png"},
                {"type": "resource", "resource": {"uri": "file:///x", "text": "hello"}},
                {"type": "resource", "resource": {"uri": "file:///y", "blob": "AAAA"}},
                {"type": "resource_link", "uri": "file:///z", "name": "z"}
            ]}}),
        )
        .unwrap();
        assert_eq!(recorded.input_bytes, 8);
    }

    #[test]
    fn a_structured_result_counts_as_its_compact_json() {
        for result in [
            json!({"rows": [1, -2, 3.5, 1e300, null, true, false], "a\"b\n": "é\u{1}\\", "o": {}, "l": []}),
            json!({"text": 5, "n": {"type": "x", "content": "y"}}),
            json!([{"a": 1}, {"b": [[], {}]}]),
        ] {
            let expected: usize = match &result {
                Value::Array(items) => items.iter().map(|item| item.to_string().len()).sum(),
                other => other.to_string().len(),
            };
            let recorded = event(json!({"hook_event_name": "PostToolUse",
                "tool_name": "mcp__a__b", "tool_response": result}))
            .unwrap();
            assert_eq!(recorded.input_bytes, expected as u64);
        }
        let empty = event(json!({"hook_event_name": "PostToolUse",
            "tool_name": "mcp__a__b", "tool_response": null}));
        assert_eq!(empty.unwrap().input_bytes, 0);
    }

    #[test]
    fn rejects_malformed_and_oversized_payloads() {
        assert!(read_event("claude", &b"not json"[..], Some("t".into())).is_none());
        let huge = vec![b' '; MAX_TOOL_CALL_PAYLOAD_BYTES + 1];
        assert!(read_event("claude", huge.as_slice(), Some("t".into())).is_none());
    }
}
