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

use super::{MetricEvent, MetricsLedger};
use crate::core::paths::KedvioPaths;
use serde_json::Value;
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
    let call: Value = serde_json::from_slice(&payload).ok()?;
    let failed = match call.get("hook_event_name").and_then(Value::as_str)? {
        "PostToolUse" => reported_error(call.get("tool_response")),
        "PostToolUseFailure" => true,
        _ => return None,
    };
    let (server, tool) = mcp_name(call.get("tool_name")?.as_str()?)?;
    let bytes = if failed && call.get("tool_response").is_none() {
        0
    } else {
        text_bytes(call.get("tool_response")?)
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
        duration_ms: call.get("duration_ms").and_then(Value::as_u64),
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

/// Bytes of text the response adds to the conversation: a bare string, `text` in MCP text
/// blocks, `resource.text` in embedded resources, or the serialized size of a structured result
/// without content blocks. Image, audio and binary blocks count as zero: their size in tokens
/// is not their encoded length.
fn text_bytes(response: &Value) -> u64 {
    match response {
        Value::String(text) => text.len() as u64,
        Value::Array(items) => items.iter().map(text_bytes).sum(),
        Value::Object(fields) => {
            if let Some(Value::String(text)) = fields.get("text") {
                text.len() as u64
            } else if let Some(content) = fields.get("content") {
                text_bytes(content)
            } else if let Some(resource) = fields.get("resource") {
                resource
                    .get("text")
                    .and_then(Value::as_str)
                    .map_or(0, |text| text.len() as u64)
            } else if fields.contains_key("type") {
                // A content block of another kind: image, audio, resource link.
                0
            } else {
                serde_json::to_vec(response).map_or(0, |encoded| encoded.len() as u64)
            }
        }
        Value::Null => 0,
        other => other.to_string().len() as u64,
    }
}

/// MCP results flag tool-level errors with `isError` (`is_error` in some clients).
fn reported_error(response: Option<&Value>) -> bool {
    response
        .and_then(Value::as_object)
        .and_then(|fields| fields.get("isError").or_else(|| fields.get("is_error")))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use serde_json::json;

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
    fn rejects_malformed_and_oversized_payloads() {
        assert!(read_event("claude", &b"not json"[..], Some("t".into())).is_none());
        let huge = vec![b' '; MAX_TOOL_CALL_PAYLOAD_BYTES + 1];
        assert!(read_event("claude", huge.as_slice(), Some("t".into())).is_none());
    }
}
