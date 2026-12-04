//! Final assistant-message usage from Claude Code transcripts, for any well-formed version.
use super::{
    Counts,
    native::{Invalid, Record},
};
use serde::Deserialize;
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "type")]
    kind: String,
}
#[derive(Deserialize)]
struct Assistant {
    version: String,
    timestamp: Option<String>,
    message: Message,
}
#[derive(Deserialize)]
struct Message {
    id: String,
    stop_reason: Option<String>,
    usage: Usage,
}
#[derive(Deserialize)]
struct Usage {
    input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}
pub(super) fn parse(line: &[u8]) -> Result<Record, Invalid> {
    super::validation::validate(line)?;
    let h: Header = serde_json::from_slice(line).map_err(|_| Invalid)?;
    if h.kind != "assistant" {
        return Ok(Record::Ignored);
    }
    let a: Assistant = serde_json::from_slice(line).map_err(|_| Invalid)?;
    if !super::native::version_like(&a.version) {
        return Ok(Record::Unsupported);
    }
    let tested = super::CLAUDE_TESTED.contains(&a.version.as_str());
    let m = a.message;
    // Streaming parts can repeat a message ID before final usage is available.
    // Never count provisional zero/partial counters and then call them conflicts.
    if !matches!(
        m.stop_reason.as_deref(),
        Some("end_turn" | "tool_use" | "max_tokens" | "stop_sequence" | "pause_turn" | "refusal")
    ) {
        return Err(Invalid);
    }
    if m.id.is_empty() || m.id.len() > 256 {
        return Err(Invalid);
    }
    let u = m.usage;
    if u.input_tokens.is_none()
        || u.output_tokens.is_none()
        || [
            u.input_tokens,
            u.cache_read_input_tokens,
            u.cache_creation_input_tokens,
            u.output_tokens,
        ]
        .into_iter()
        .flatten()
        .any(|n| n > i64::MAX as u64)
    {
        return Err(Invalid);
    }
    let total = match (
        u.input_tokens,
        u.cache_read_input_tokens,
        u.cache_creation_input_tokens,
    ) {
        (Some(i), Some(r), Some(w)) => Some(
            i.checked_add(r)
                .and_then(|n| n.checked_add(w))
                .ok_or(Invalid)?,
        ),
        _ => None,
    };
    let c = Counts {
        input: total,
        read: u.cache_read_input_tokens,
        write: u.cache_creation_input_tokens,
        output: u.output_tokens,
    };
    super::native::validate_counts(c)?;
    let timestamp = a.timestamp.as_deref().and_then(|t| {
        time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).ok()
    });
    Ok(Record::Usage(
        m.id,
        c,
        timestamp,
        u.input_tokens.ok_or(Invalid)?,
        tested,
    ))
}
