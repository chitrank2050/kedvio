//! Pure extraction, deduplication and cumulative comparisons for candidate schemas.
use crate::{
    CandidateEvent, Coverage, Delta, Origin, ProbeError, ProbeReport, Profile, UsageCounts,
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Header {
    #[serde(rename = "type")]
    kind: Option<Kind>,
}
#[derive(Deserialize)]
struct ClaudeEnvelope {
    message: Option<Message>,
}
#[derive(Deserialize)]
struct NativeEnvelope {
    payload: Option<NativePayload>,
}
#[derive(Deserialize)]
struct EventHeader {
    payload: Option<Header>,
}
#[derive(Deserialize)]
struct CumulativeEnvelope {
    payload: Option<CumulativePayload>,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Assistant,
    TokenUsageRecord,
    EventMsg,
    TokenCount,
    #[serde(other)]
    Other,
}
#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    usage: Option<RawUsage>,
}
#[derive(Deserialize)]
struct NativePayload {
    response_id: Option<String>,
    usage: Option<RawUsage>,
}
#[derive(Deserialize)]
struct CumulativePayload {
    info: Option<Info>,
}
#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<RawUsage>,
}
#[derive(Deserialize)]
struct RawUsage {
    input_tokens: Option<u64>,
    cached_input_tokens: Option<u64>,
    cache_write_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    reasoning_output_tokens: Option<u64>,
}
impl RawUsage {
    fn normalize(self, profile: Profile) -> Result<UsageCounts, ProbeError> {
        if profile != Profile::Claude
            && [
                self.input_tokens,
                self.cached_input_tokens,
                self.cache_write_input_tokens,
                self.output_tokens,
                self.reasoning_output_tokens,
            ]
            .into_iter()
            .flatten()
            .any(|n| n > i64::MAX as u64)
        {
            return Err(ProbeError::InvalidRecord);
        }
        let mut counts = UsageCounts {
            input: self.input_tokens,
            output: self.output_tokens,
            read: self.cached_input_tokens,
            write: self.cache_write_input_tokens,
        };
        if profile == Profile::Claude {
            counts.read = self.cache_read_input_tokens;
            counts.write = self.cache_creation_input_tokens;
            counts.input = sum(sum(counts.input, counts.read)?, counts.write)?;
        }
        validate_counts(counts)?;
        if let (Some(reasoning), Some(output)) = (self.reasoning_output_tokens, counts.output)
            && reasoning > output
        {
            return Err(ProbeError::InvalidRecord);
        }
        Ok(counts)
    }
}
fn sum(a: Option<u64>, b: Option<u64>) -> Result<Option<u64>, ProbeError> {
    match (a, b) {
        (Some(a), Some(b)) => a.checked_add(b).map(Some).ok_or(ProbeError::Overflow),
        _ => Ok(None),
    }
}
fn validate_counts(c: UsageCounts) -> Result<(), ProbeError> {
    if let Some(input) = c.input {
        for part in [c.read, c.write].into_iter().flatten() {
            if part > input {
                return Err(ProbeError::InvalidRecord);
            }
        }
        if let (Some(read), Some(write)) = (c.read, c.write)
            && read.checked_add(write).ok_or(ProbeError::Overflow)? > input
        {
            return Err(ProbeError::InvalidRecord);
        }
    }
    Ok(())
}
fn identity(id: Option<String>) -> Option<String> {
    id.filter(|s| !s.is_empty() && s.len() <= 256)
}

// Called only after whole-document validation has enforced the depth bound.
fn decode<'de, T: Deserialize<'de>>(line: &'de [u8]) -> Result<T, ProbeError> {
    let mut d = serde_json::Deserializer::from_slice(line);
    d.disable_recursion_limit();
    T::deserialize(&mut d).map_err(|_| ProbeError::InvalidRecord)
}

/// Select only one explicitly chosen schema; missing identities remain visible as unsupported.
pub fn parse_candidate(
    profile: Profile,
    line: &[u8],
) -> Result<Option<CandidateEvent>, ProbeError> {
    crate::validation::validate(line)?;
    let header: Header = decode(line)?;
    let (id, usage) = match profile {
        Profile::Claude if header.kind == Some(Kind::Assistant) => {
            let e: ClaudeEnvelope = decode(line)?;
            let m = e.message.ok_or(ProbeError::InvalidRecord)?;
            (identity(m.id), m.usage.ok_or(ProbeError::InvalidRecord)?)
        }
        Profile::CodexNative if header.kind == Some(Kind::TokenUsageRecord) => {
            let e: NativeEnvelope = decode(line)?;
            let p = e.payload.ok_or(ProbeError::InvalidRecord)?;
            (
                identity(p.response_id),
                p.usage.ok_or(ProbeError::InvalidRecord)?,
            )
        }
        Profile::CodexCumulative if header.kind == Some(Kind::EventMsg) => {
            let e: EventHeader = decode(line)?;
            let p = e.payload.ok_or(ProbeError::InvalidRecord)?;
            if p.kind != Some(Kind::TokenCount) {
                return Ok(None);
            }
            let e: CumulativeEnvelope = decode(line)?;
            let p = e.payload.ok_or(ProbeError::InvalidRecord)?;
            let Some(info) = p.info else {
                return Ok(None);
            };
            (
                None,
                info.total_token_usage.ok_or(ProbeError::InvalidRecord)?,
            )
        }
        _ => return Ok(None),
    };
    Ok(Some(CandidateEvent {
        profile,
        identity: id,
        counts: usage.normalize(profile)?,
    }))
}

/// Aggregate unique native/message observations, excluding every conflicting identity.
pub fn fold_unique(profile: Profile, events: &[CandidateEvent]) -> Result<ProbeReport, ProbeError> {
    if profile == Profile::CodexCumulative || events.iter().any(|e| e.profile != profile) {
        return Err(ProbeError::MixedProfile);
    }
    let mut report = ProbeReport {
        profile,
        counts: UsageCounts::default(),
        accepted: 0,
        duplicates: 0,
        conflicts: 0,
        covered_input: 0,
        covered_read: 0,
        coverage: Coverage::default(),
        complete: false,
    };
    let mut unique: BTreeMap<&str, Option<UsageCounts>> = BTreeMap::new();
    for event in events {
        validate_counts(event.counts)?;
        let Some(id) = event
            .identity
            .as_deref()
            .filter(|s| !s.is_empty() && s.len() <= 256)
        else {
            report.coverage.rejected += 1;
            continue;
        };
        match unique.entry(id) {
            std::collections::btree_map::Entry::Vacant(v) => {
                v.insert(Some(event.counts));
            }
            std::collections::btree_map::Entry::Occupied(mut o) => {
                if *o.get() == Some(event.counts) {
                    report.duplicates += 1;
                } else if o.get().is_some() {
                    o.insert(None);
                    report.conflicts += 1;
                }
            }
        }
    }
    let mut totals = UsageCounts {
        input: Some(0),
        read: Some(0),
        write: Some(0),
        output: Some(0),
    };
    for c in unique.values().flatten() {
        report.accepted += 1;
        totals = UsageCounts {
            input: sum(totals.input, c.input)?,
            read: sum(totals.read, c.read)?,
            write: sum(totals.write, c.write)?,
            output: sum(totals.output, c.output)?,
        };
        if let (Some(input), Some(read)) = (c.input, c.read) {
            report.covered_input = report
                .covered_input
                .checked_add(input)
                .ok_or(ProbeError::Overflow)?;
            report.covered_read = report
                .covered_read
                .checked_add(read)
                .ok_or(ProbeError::Overflow)?;
        }
    }
    if report.accepted != 0 {
        report.counts = totals;
    }
    report.complete = report.accepted > 0
        && report.conflicts == 0
        && report.coverage.rejected == 0
        && [
            report.counts.input,
            report.counts.read,
            report.counts.write,
            report.counts.output,
        ]
        .iter()
        .all(Option::is_some);
    Ok(report)
}

/// Compare counters only within a justified segment, preserving missing fields.
pub fn delta_cumulative(
    previous: Option<UsageCounts>,
    current: UsageCounts,
    origin: Origin,
) -> Delta {
    if validate_counts(current).is_err() {
        return Delta::Uncertain;
    }
    let previous = match previous {
        Some(p) if validate_counts(p).is_ok() => p,
        None if matches!(origin, Origin::VerifiedStart) => UsageCounts {
            input: Some(0),
            read: Some(0),
            write: Some(0),
            output: Some(0),
        },
        _ => return Delta::Uncertain,
    };
    if previous == current {
        return Delta::Repeated;
    }
    let subtract = |a: Option<u64>, b: Option<u64>| -> Result<Option<u64>, ()> {
        match (a, b) {
            (Some(a), Some(b)) => a.checked_sub(b).map(Some).ok_or(()),
            _ => Ok(None),
        }
    };
    let result = (|| {
        Ok::<_, ()>(UsageCounts {
            input: subtract(current.input, previous.input)?,
            read: subtract(current.read, previous.read)?,
            write: subtract(current.write, previous.write)?,
            output: subtract(current.output, previous.output)?,
        })
    })();
    match result {
        Ok(c) if validate_counts(c).is_ok() => Delta::Usage(c),
        _ => Delta::Uncertain,
    }
}
