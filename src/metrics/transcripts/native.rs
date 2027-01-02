//! Selective extraction after whole-record validation; ignored content is not retained.
use super::Counts;
use serde::Deserialize;
#[derive(Debug)]
pub(super) struct Invalid;
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "type")]
    kind: Option<String>,
}
#[derive(Deserialize)]
struct Envelope<T> {
    #[serde(default)]
    timestamp: Option<String>,
    payload: T,
}
#[derive(Deserialize)]
struct Meta {
    cli_version: String,
}
#[derive(Deserialize)]
struct TurnContext {
    #[serde(default)]
    model: Option<String>,
}
#[derive(Deserialize)]
struct EventMsg {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    info: Option<TokenInfo>,
}
#[derive(Deserialize)]
struct TokenInfo {
    #[serde(default)]
    model_context_window: Option<u64>,
}
#[derive(Deserialize)]
struct Compacted {
    #[serde(default)]
    timestamp: Option<String>,
    #[serde(default)]
    payload: Option<CompactedPayload>,
}
#[derive(Deserialize)]
struct CompactedPayload {
    #[serde(default)]
    window_id: Option<String>,
}
#[derive(Deserialize)]
struct UsageRecord {
    response_id: String,
    usage: Usage,
}
#[derive(Deserialize)]
struct Usage {
    input_tokens: Option<u64>,
    cached_input_tokens: Option<u64>,
    cache_write_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    reasoning_output_tokens: Option<u64>,
}
/// One response's usage. Only the identity is hashed before storage; nothing else is kept from
/// the record but these fields.
pub(super) struct Observation {
    /// Client response identity, hashed with the state key before storage.
    pub(super) id: String,
    pub(super) counts: Counts,
    pub(super) at: Option<time::OffsetDateTime>,
    /// Uncached input, for conflict detection.
    pub(super) source_input: u64,
    /// Client version that wrote the record, when the record names it. Codex names it once per
    /// session file instead.
    pub(super) version: Option<String>,
    /// Model label, when the record names it.
    pub(super) model: Option<String>,
    /// Whether a subagent produced the response rather than the main conversation.
    pub(super) agent: bool,
    /// Tokens saved to the cache for an hour, when the record splits them out.
    pub(super) hour: Option<u64>,
    /// Whether the response ran in fast mode.
    pub(super) fast: bool,
}
pub(super) enum Record {
    /// Session metadata: the client version, when it is well formed.
    Meta {
        version: Option<String>,
    },
    Usage(Observation),
    /// Context that applies to later responses in the same source: the model in use and the
    /// context window the client reports.
    Context {
        model: Option<String>,
        window: Option<u64>,
    },
    /// The client compacted the conversation. Token sizes before and after, when reported.
    Compaction {
        /// The client's own identity for this compaction, when it has one; it stays the same
        /// when history is copied into another file.
        identity: Option<String>,
        at: Option<time::OffsetDateTime>,
        before: Option<u64>,
        after: Option<u64>,
        automatic: Option<bool>,
    },
    /// A response part written while the response was still streaming, without final usage.
    Provisional,
    Ignored,
    Unsupported,
}
/// The version and time a record names, read loosely, for tallying a record that failed the
/// field checks.
pub(super) fn named(line: &[u8]) -> (Option<String>, Option<time::OffsetDateTime>) {
    #[derive(Deserialize)]
    struct Named {
        #[serde(default)]
        version: Option<String>,
        #[serde(default)]
        timestamp: Option<String>,
    }
    serde_json::from_slice::<Named>(line).map_or((None, None), |named| {
        (
            named.version.filter(|version| version_like(version)),
            timestamp(named.timestamp.as_deref()),
        )
    })
}
pub(super) fn timestamp(value: Option<&str>) -> Option<time::OffsetDateTime> {
    value.and_then(|t| {
        time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).ok()
    })
}
/// Model families kept by name. Anything else may be a name the user chose (a deployment, a
/// local model, an account-scoped identifier), so it is stored as `other`.
const MODEL_FAMILIES: &[&str] = &["claude-", "gpt-", "codex-", "o1", "o3", "o4", "gemini-"];
/// A model name as a label: a known family's name, found after any provider prefix
/// (`us.anthropic.claude-…`) and cut at a version suffix (`…:0`); `other` for any other name;
/// `None` when the record names none.
pub(super) fn model_label(name: Option<&str>) -> Option<String> {
    let name = name?.to_ascii_lowercase();
    if name.is_empty() || name.starts_with('<') {
        return None;
    }
    // Byte positions below are character boundaries only for ASCII.
    if !name.is_ascii() || name.len() > 256 {
        return Some("other".into());
    }
    // The family name starts the string or follows a provider prefix's `.` or `/`.
    let start = (0..name.len()).find(|&i| {
        (i == 0 || matches!(name.as_bytes()[i - 1], b'.' | b'/'))
            && MODEL_FAMILIES.iter().any(|f| name[i..].starts_with(f))
    });
    let known = start
        .map(|i| name[i..].split(':').next().unwrap_or_default())
        .filter(|part| {
            !part.is_empty()
                && part.len() <= 48
                && part.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.')
                })
        });
    Some(known.map_or_else(|| "other".to_string(), str::to_string))
}
/// Context windows outside this range are not real windows.
fn window(value: Option<u64>) -> Option<u64> {
    value.filter(|n| (1_000..=100_000_000).contains(n))
}
pub(super) fn parse_for(client: super::Client, line: &[u8]) -> Result<Record, Invalid> {
    match client {
        super::Client::Codex => parse(line),
        super::Client::Claude => super::claude::parse(line),
    }
}
pub(super) fn parse(line: &[u8]) -> Result<Record, Invalid> {
    super::validation::validate(line)?;
    let header: Header = serde_json::from_slice(line).map_err(|_| Invalid)?;
    match header.kind.as_deref() {
        Some("session_meta") => {
            let m: Envelope<Meta> = serde_json::from_slice(line).map_err(|_| Invalid)?;
            let version = m.payload.cli_version;
            Ok(Record::Meta {
                version: version_like(&version).then_some(version),
            })
        }
        Some("token_usage_record") => {
            let r: Envelope<UsageRecord> = serde_json::from_slice(line).map_err(|_| Invalid)?;
            let observed_at = timestamp(r.timestamp.as_deref());
            let r = r.payload;
            if r.response_id.is_empty() || r.response_id.len() > 256 {
                return Err(Invalid);
            }
            let c = Counts {
                input: r.usage.input_tokens,
                read: r.usage.cached_input_tokens,
                write: r.usage.cache_write_input_tokens,
                output: r.usage.output_tokens,
            };
            validate_counts(c)?;
            if r.usage
                .reasoning_output_tokens
                .is_some_and(|n| n > i64::MAX as u64 || c.output.is_some_and(|o| n > o))
            {
                return Err(Invalid);
            }
            // Without input/output evidence this is not an accepted observation.
            if c.input.is_none() || c.output.is_none() {
                return Err(Invalid);
            }
            // Codex names its version in session metadata and the model in turn context; the
            // scan applies both per file.
            Ok(Record::Usage(Observation {
                id: r.response_id,
                counts: c,
                at: observed_at,
                source_input: c.input.ok_or(Invalid)?,
                version: None,
                model: None,
                agent: false,
                hour: None,
                fast: false,
            }))
        }
        Some("turn_context") => {
            // Context never changes counts: an unexpected shape is ignored, not rejected.
            let Ok(r) = serde_json::from_slice::<Envelope<TurnContext>>(line) else {
                return Ok(Record::Ignored);
            };
            Ok(Record::Context {
                model: model_label(r.payload.model.as_deref()),
                window: None,
            })
        }
        Some("event_msg") => {
            // Context never changes counts: an unexpected shape is ignored, not rejected.
            let Ok(r) = serde_json::from_slice::<Envelope<EventMsg>>(line) else {
                return Ok(Record::Ignored);
            };
            match (r.payload.kind.as_deref(), r.payload.info) {
                (Some("token_count"), Some(info)) => Ok(Record::Context {
                    model: None,
                    window: window(info.model_context_window),
                }),
                _ => Ok(Record::Ignored),
            }
        }
        Some("compacted") => {
            let Ok(r) = serde_json::from_slice::<Compacted>(line) else {
                return Ok(Record::Ignored);
            };
            // A window ID is shared by forked threads, so it names a compaction only together
            // with the record's time, which a copy of the record keeps.
            let identity = match (r.payload.and_then(|p| p.window_id), &r.timestamp) {
                (Some(id), Some(at)) if !id.is_empty() && id.len() <= 256 && at.len() <= 64 => {
                    Some(format!("{id}@{at}"))
                }
                _ => None,
            };
            Ok(Record::Compaction {
                identity,
                at: timestamp(r.timestamp.as_deref()),
                before: None,
                after: None,
                automatic: None,
            })
        }
        Some(_) => Ok(Record::Ignored),
        None => Err(Invalid),
    }
}
/// A client version string: starts with a digit and holds only version characters. Any such
/// version is read; the strict per-record field checks decide what is accepted.
pub(crate) fn version_like(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 64
        && version.starts_with(|c: char| c.is_ascii_digit())
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}
pub(super) fn validate_counts(c: Counts) -> Result<(), Invalid> {
    if [c.input, c.read, c.write, c.output]
        .into_iter()
        .flatten()
        .any(|n| n > i64::MAX as u64)
    {
        return Err(Invalid);
    }
    if let Some(input) = c.input {
        if c.read.is_some_and(|n| n > input) || c.write.is_some_and(|n| n > input) {
            return Err(Invalid);
        }
        if let (Some(r), Some(w)) = (c.read, c.write)
            && r.checked_add(w).ok_or(Invalid)? > input
        {
            return Err(Invalid);
        }
    }
    Ok(())
}
