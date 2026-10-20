//! Isolated qualification of invented usage envelopes; no production ingestion.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod accounting;
pub mod reader;
mod validation;
pub use accounting::{delta_cumulative, fold_unique, parse_candidate};

use serde::Serialize;

/// Candidate schema, never a live-client support claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Profile {
    /// Invented Claude envelope with API-shaped usage.
    #[serde(rename = "claude_candidate")]
    Claude,
    /// Native Codex wire candidate pinned to a956835.
    #[serde(rename = "codex_native_a956835")]
    CodexNative,
    /// Cumulative display-counter comparison candidate.
    #[serde(rename = "codex_cumulative_a956835")]
    CodexCumulative,
}

/// Counts preserve unknown values independently from known zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsageCounts {
    /// Total input, including reads and writes where known.
    pub input: Option<u64>,
    /// Cached input read.
    pub read: Option<u64>,
    /// Input written to cache.
    pub write: Option<u64>,
    /// Output including its reasoning subtotal.
    pub output: Option<u64>,
}

/// Transient selective extraction; deliberately neither Debug nor Serialize.
pub struct CandidateEvent {
    /// Schema used for extraction.
    pub profile: Profile,
    /// Bounded decoded identity, absent when unsupported.
    pub identity: Option<String>,
    /// Provider counters without source content.
    pub counts: UsageCounts,
}

/// Explicit gaps encountered by the measurement driver.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Coverage {
    /// Invalid or unsupported observations.
    pub rejected: u64,
    /// Complete oversized records discarded.
    pub oversized: u64,
    /// An uncommitted tail was encountered.
    pub partial_tail: bool,
    /// Work remains after reaching a call budget.
    pub budget_exhausted: bool,
}

/// Aggregate probe result; completeness refers only to the supplied candidate input.
#[derive(Debug, Serialize)]
pub struct ProbeReport {
    /// Selected candidate profile.
    pub profile: Profile,
    /// Counts over accepted unique observations.
    pub counts: UsageCounts,
    /// Unique non-conflicting observations accepted.
    pub accepted: u64,
    /// Repeated identical observations.
    pub duplicates: u64,
    /// Identities excluded for contradictory repeats.
    pub conflicts: u64,
    /// Total input of observations with known input and reads.
    pub covered_input: u64,
    /// Reads corresponding to covered input.
    pub covered_read: u64,
    /// Framing and extraction gaps.
    pub coverage: Coverage,
    /// No gaps or missing counters within this probe input.
    pub complete: bool,
}
impl ProbeReport {
    /// Preserve known counts while marking external parse/framing gaps.
    pub fn apply_coverage(&mut self, coverage: Coverage) {
        self.complete &= coverage.rejected == 0
            && coverage.oversized == 0
            && !coverage.partial_tail
            && !coverage.budget_exhausted;
        self.coverage.rejected += coverage.rejected;
        self.coverage.oversized += coverage.oversized;
        self.coverage.partial_tail |= coverage.partial_tail;
        self.coverage.budget_exhausted |= coverage.budget_exhausted;
    }
}

/// Evidence for the first cumulative counter.
#[derive(Clone, Copy, Debug)]
pub enum Origin {
    /// A supported original-session start is known.
    VerifiedStart,
    /// History or inheritance is unknown.
    Uncertain,
}
/// Result of comparing cumulative observations.
#[derive(Debug, PartialEq, Eq)]
pub enum Delta {
    /// Checked monotonic differences.
    Usage(UsageCounts),
    /// Identical counters, contributing nothing.
    Repeated,
    /// No justified contribution.
    Uncertain,
}

/// Controlled errors never contain source bytes, paths, IDs or parser excerpts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeError {
    /// Malformed, duplicate-key, too deep or invalid counter input.
    InvalidRecord,
    /// Candidate records from incompatible accounting profiles.
    MixedProfile,
    /// Checked arithmetic exceeded its range.
    Overflow,
    /// Synthetic reader failed.
    Io,
    /// Unsupported CLI arguments.
    Arguments,
    /// Controlled report serialization/output failed.
    Output,
}
impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidRecord => "invalid_record",
            Self::MixedProfile => "mixed_profile",
            Self::Overflow => "overflow",
            Self::Io => "io",
            Self::Arguments => "arguments",
            Self::Output => "output",
        })
    }
}
impl std::error::Error for ProbeError {}
