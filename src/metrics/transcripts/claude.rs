//! Final assistant-message usage from Claude Code transcripts, for any well-formed version.
use super::{
    Counts,
    native::{Invalid, Observation, Record},
};
use serde::Deserialize;
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    subtype: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boundary {
    timestamp: Option<String>,
    #[serde(default)]
    uuid: Option<String>,
    #[serde(default)]
    compact_metadata: Option<CompactMetadata>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompactMetadata {
    #[serde(default)]
    trigger: Option<String>,
    #[serde(default)]
    pre_tokens: Option<u64>,
    #[serde(default)]
    post_tokens: Option<u64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Assistant {
    version: String,
    timestamp: Option<String>,
    #[serde(default)]
    is_sidechain: Option<bool>,
    message: Message,
}
#[derive(Deserialize)]
struct Message {
    id: String,
    #[serde(default)]
    model: Option<String>,
    stop_reason: Option<String>,
    usage: Usage,
}
#[derive(Deserialize)]
struct Usage {
    input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    // Price details never decide whether a record counts, so any shape is accepted.
    #[serde(default)]
    cache_creation: serde_json::Value,
    #[serde(default)]
    speed: serde_json::Value,
}
pub(super) fn parse(line: &[u8]) -> Result<Record, Invalid> {
    super::validation::validate(line)?;
    let h: Header = serde_json::from_slice(line).map_err(|_| Invalid)?;
    if h.kind == "system" && h.subtype.as_deref() == Some("compact_boundary") {
        let Ok(b) = serde_json::from_slice::<Boundary>(line) else {
            return Ok(Record::Ignored);
        };
        let m = b.compact_metadata;
        let size = |n: Option<u64>| n.filter(|n| *n <= i64::MAX as u64);
        return Ok(Record::Compaction {
            identity: b.uuid.filter(|id| !id.is_empty() && id.len() <= 256),
            at: super::native::timestamp(b.timestamp.as_deref()),
            before: size(m.as_ref().and_then(|m| m.pre_tokens)),
            after: size(m.as_ref().and_then(|m| m.post_tokens)),
            automatic: m.and_then(|m| m.trigger).and_then(|t| match t.as_str() {
                "auto" => Some(true),
                "manual" => Some(false),
                _ => None,
            }),
        });
    }
    if h.kind != "assistant" {
        return Ok(Record::Ignored);
    }
    let a: Assistant = serde_json::from_slice(line).map_err(|_| Invalid)?;
    if !super::native::version_like(&a.version) {
        return Ok(Record::Unsupported);
    }
    let m = a.message;
    // Claude Code writes a local API error as an assistant record with a placeholder model and
    // zero usage. It is not a response.
    if m.model.as_deref() == Some("<synthetic>") {
        return Ok(Record::Ignored);
    }
    // Streaming parts can repeat a message ID before final usage is available.
    // Never count provisional zero/partial counters and then call them conflicts.
    match m.stop_reason.as_deref() {
        None => return Ok(Record::Provisional),
        Some(
            "end_turn" | "tool_use" | "max_tokens" | "stop_sequence" | "pause_turn" | "refusal",
        ) => {}
        Some(_) => return Err(Invalid),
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
    Ok(Record::Usage(Observation {
        id: m.id,
        counts: c,
        at: super::native::timestamp(a.timestamp.as_deref()),
        source_input: u.input_tokens.ok_or(Invalid)?,
        version: Some(a.version),
        model: super::native::model_label(m.model.as_deref()),
        agent: a.is_sidechain == Some(true),
        hour: u
            .cache_creation
            .get("ephemeral_1h_input_tokens")
            .and_then(serde_json::Value::as_u64)
            .filter(|hour| c.write.is_some_and(|write| *hour <= write)),
        fast: u.speed == "fast",
    }))
}
