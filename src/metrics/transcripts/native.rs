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
pub(super) enum Record {
    /// Session metadata: whether the client version is well formed, and whether it is one
    /// whose records were checked field by field.
    Meta {
        supported: bool,
        tested: bool,
    },
    /// Usage: response identity, counts, observation time, uncached input, and whether the
    /// record came from a tested client version.
    Usage(String, Counts, Option<time::OffsetDateTime>, u64, bool),
    Ignored,
    Unsupported,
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
            let version = m.payload.cli_version.as_str();
            Ok(Record::Meta {
                supported: version_like(version),
                tested: super::CODEX_TESTED.contains(&version),
            })
        }
        Some("token_usage_record") => {
            let r: Envelope<UsageRecord> = serde_json::from_slice(line).map_err(|_| Invalid)?;
            let observed_at = r.timestamp.as_deref().and_then(|t| {
                time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).ok()
            });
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
            // Codex marks tested versions in session metadata; the scan applies it per file.
            Ok(Record::Usage(
                r.response_id,
                c,
                observed_at,
                c.input.ok_or(Invalid)?,
                true,
            ))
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
