//! Separately consented, bounded, best-effort provider usage accounting.
//!
//! Records from any well-formed client version are read and judged by their fields. Outcomes are
//! tallied per client version, so a version whose records stop passing the checks stands out
//! without a list of tested versions. No source content or original identities are retained, and provider billing
//! completeness is unknown. Besides totals, each accepted response keeps a timeline point: the
//! minute it was observed, a keyed source digest standing in for its session, the model and
//! context window when reported, and whether a subagent produced it. Compactions keep the same
//! time and session plus token sizes when the client reports them.
mod claude;
mod format;
pub use format::{FormatChange, RECENT_DAYS, VersionTally};

/// Versions seen in the last [`RECENT_DAYS`] days whose records suggest a format change.
#[must_use]
pub fn format_changes(versions: &BTreeMap<String, VersionTally>) -> Vec<FormatChange> {
    let since = time::OffsetDateTime::now_utc() - time::Duration::days(RECENT_DAYS);
    format::changes(versions, &since.date().to_string())
}
mod native;
mod scan;
mod store;
mod validation;

use crate::core::paths::KedvioPaths;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// About 340 bytes of state per response: 25,000 stay well inside the 16 MiB state limit.
const MAX_EVENTS: usize = 25_000;
/// Identities kept after retiring the oldest responses, leaving room before the cap again.
const RETAIN_EVENTS: usize = 20_000;
/// Folding brings identities down to this many, so folds, and the spans they leave, come in
/// batches rather than on every refresh past `RETAIN_EVENTS`.
const FOLD_TO: usize = 15_000;
const MAX_SOURCES: usize = 2048;
const MAX_FILE: usize = 16 * 1024 * 1024;
/// Largest source offset a checkpoint may hold; refreshes read past it in bounded slices.
const MAX_SOURCE: usize = 1 << 32;
pub(crate) const MAX_STATE: usize = 16 * 1024 * 1024;
/// Most compactions kept; the oldest are dropped first.
const MAX_COMPACTIONS: usize = 2_000;

/// Controlled errors never include source paths, identities or parse excerpts.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Another process owns the writer lock; no state was changed.
    #[error("another transcript command is running; retry when it finishes")]
    Busy,
    /// Consent has not been granted or has been disabled.
    #[error("transcript ingestion is disabled")]
    Disabled,
    /// The selected root differs from the consent grant.
    #[error("source root differs from transcript consent; disable and reset before changing it")]
    Root,
    /// A private file, directory or schema failed validation.
    #[error(
        "transcript state is unavailable or invalid; preserve it and explicitly reset to recover"
    )]
    State,
    /// Work cannot continue without discarding deduplication information.
    #[error("transcript capacity reached; prior snapshot preserved")]
    Capacity,
    /// A bounded source read or discovery failed.
    #[error("transcript source is unavailable or changed during reading")]
    Source,
    /// Atomic replacement occurred but durability could not be confirmed.
    #[error("transcript snapshot replaced but durability uncertain; reload before retrying")]
    Durability,
}
/// Explicit provider selection; consent, checkpoints and counts are independent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Client {
    /// Native Codex response usage records.
    #[default]
    Codex,
    /// Final Claude Code assistant-message usage.
    Claude,
}
impl Client {
    fn directory(self) -> &'static str {
        match self {
            Self::Codex => "transcripts",
            Self::Claude => "transcripts-claude",
        }
    }
    fn adapter(self) -> &'static str {
        match self {
            Self::Codex => "codex_native",
            Self::Claude => "claude_code",
        }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// Explicit choice about pre-existing history at consent time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum History {
    /// Include existing supported records.
    Existing,
    /// Baseline existing files and include only subsequent complete records.
    New,
}
/// Native counts; unknown and known zero remain distinct.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    /// Total input, including cached input.
    pub input: Option<u64>,
    /// Input read from prompt cache.
    pub read: Option<u64>,
    /// Input written to prompt cache, when reported.
    pub write: Option<u64>,
    /// Output including reasoning rather than adding reasoning twice.
    pub output: Option<u64>,
}
/// Last refresh coverage; these are source statuses, not lifetime event counts.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    /// Invalid complete records among scanned sources.
    pub rejected: u64,
    /// Unsupported version or envelope sources.
    pub unsupported: u64,
    /// No longer counted: records are judged by their fields, and `versions` tallies them by
    /// client version. Kept so earlier state still reads.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub untested: u64,
    /// Oversized records.
    pub oversized: u64,
    /// Sources with an uncommitted tail.
    pub partial: u64,
    /// Sources whose committed prefix changed or was truncated.
    pub uncertain: u64,
    /// Discovery encountered symlinks or non-regular entries.
    pub skipped: u64,
    /// Discovered sources that still have unread data after this refresh.
    pub backlog: usize,
    /// Responses older than the retirement point, skipped because their totals were folded in.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub retired: u64,
    /// 1 when this refresh stopped at the identity cap; the rest is read after folding.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub capacity: u64,
}
/// Content-free counts and coverage. No operational identities or key are exported.
#[derive(Debug, Serialize)]
pub struct Report {
    /// Report schema version.
    pub schema: u32,
    /// Separate transcript consent state.
    pub enabled: bool,
    /// Qualified adapter name; this is not installed-client acceptance.
    pub adapter: &'static str,
    /// Scope of accounting, never a complete billing claim.
    pub coverage_kind: &'static str,
    /// Surviving unique response count.
    pub accepted: usize,
    /// Permanently excluded contradictory identities.
    pub conflicts: usize,
    /// Aggregate counts over surviving observations.
    pub counts: Counts,
    /// Input corresponding only to known cache-read observations.
    pub covered_input: u64,
    /// Cache reads corresponding to covered input.
    pub covered_read: u64,
    /// Last refresh work/coverage status.
    pub coverage: Coverage,
    /// UTC time of explicit consent.
    pub consent_at: Option<String>,
    /// UTC time of last successful refresh.
    pub refreshed_at: Option<String>,
    /// End of the latest folded span: the timeline can be incomplete before this minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired_before: Option<String>,
    /// Record outcomes by the client version that wrote them, across every refresh.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub versions: BTreeMap<String, VersionTally>,
}
/// A span of minutes, from `from` (or the start of time when `None`) up to `before`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Span {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    before: String,
}
/// At most this many separate spans are kept; past it the oldest two merge.
const MAX_SPANS: usize = 64;
/// Totals of the oldest responses, folded in to keep identities under the cap.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Retired {
    /// Time spans whose responses are all folded in; later copies of them are skipped. Sorted,
    /// apart from each other and whole minutes.
    spans: Vec<Span>,
    accepted: usize,
    conflicts: usize,
    counts: Counts,
    covered_input: u64,
    covered_read: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    schema: u32,
    #[serde(default)]
    client: Client,
    key: String,
    root: String,
    enabled: bool,
    history: History,
    consent_at: String,
    refreshed_at: Option<String>,
    events: BTreeMap<String, Option<Counts>>,
    #[serde(default)]
    source_inputs: BTreeMap<String, u64>,
    /// When and where each accepted response was observed, keyed like `events`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    timeline: BTreeMap<String, Point>,
    /// Latest minute of a timed response whose records span more than its point's minute, so a
    /// fold covers every record of it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    until: BTreeMap<String, String>,
    /// Compactions, keyed by a digest of their source and position.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    compactions: BTreeMap<String, Compaction>,
    excluded: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    discarded: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retired: Option<Retired>,
    sources: BTreeMap<String, Checkpoint>,
    cursor: usize,
    coverage: Coverage,
    /// Record outcomes by client version, across every refresh.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    versions: BTreeMap<String, VersionTally>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    offset: usize,
    prefix: String,
    discard_tail: bool,
    uncertain: bool,
    /// Latest model and context window seen in this source, for responses read later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window: Option<u64>,
    /// Bytes after `offset` already looked at and left unread: an unfinished last record, or a
    /// whole unsupported source. The source has unread data only when it grows past them.
    #[serde(default, skip_serializing_if = "is_zero")]
    tail: u64,
    /// Minute of the latest timed response read from this source. Its unread records come
    /// after it, so responses before the earliest such minute can be retired safely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<String>,
}
/// Content-free context for one accepted response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// UTC minute the response was observed, RFC 3339.
    pub at: String,
    /// Keyed digest of the source file; equal for responses of one session, unlinkable to it.
    pub session: String,
    /// Model label, when the client recorded it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Context window the client reported, in tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
    /// A subagent produced this response, not the main conversation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agent: bool,
    /// Tokens saved to the cache for an hour rather than five minutes, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour: Option<u64>,
    /// Answered in fast mode, which costs more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fast: bool,
    /// The first timed response read from its source, so its input is what the session loaded.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub start: bool,
}
/// One compaction of a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compaction {
    /// UTC minute of the compaction, RFC 3339.
    pub at: String,
    /// Same session digest as the responses around it.
    pub session: String,
    /// Context size before compacting, when the client reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    /// Context size after compacting, when the client reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
    /// Triggered automatically rather than by the user, when reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automatic: Option<bool>,
}
/// One accepted response with its context, for charts of context use over time.
#[derive(Debug, Serialize)]
pub struct TimelinePoint {
    /// When, where and with what model the response was observed.
    #[serde(flatten)]
    pub point: Point,
    /// The response's counts.
    pub counts: Counts,
}
/// Content-free per-response timeline and compactions, oldest first.
#[derive(Debug, Serialize)]
pub struct Timeline {
    /// Timeline schema version.
    pub schema: u32,
    /// Adapter label, as in the status report.
    pub adapter: &'static str,
    /// Separate transcript consent state.
    pub enabled: bool,
    /// Accepted responses; conflicting ones are left out.
    pub points: Vec<TimelinePoint>,
    /// Compactions, oldest first.
    pub compactions: Vec<Compaction>,
    /// End of the latest folded span: the timeline can be incomplete before this minute.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired_before: Option<String>,
}
/// RFC 3339 UTC time truncated to the minute.
fn minute(at: time::OffsetDateTime) -> Result<String, Error> {
    let at = at.to_offset(time::UtcOffset::UTC);
    at.replace_second(0)
        .and_then(|t| t.replace_nanosecond(0))
        .map_err(|_| Error::State)?
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| Error::State)
}
/// The minute after a minute string.
fn after(at: &str) -> Result<String, Error> {
    minute(
        time::OffsetDateTime::parse(at, &time::format_description::well_known::Rfc3339)
            .map_err(|_| Error::State)?
            .checked_add(time::Duration::MINUTE)
            .ok_or(Error::State)?,
    )
}
fn now() -> Result<String, Error> {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| Error::State)
}
impl Counts {
    /// Field-wise sum; an unknown field stays unknown.
    fn plus(&self, other: &Self) -> Result<Self, Error> {
        fn add(a: Option<u64>, b: Option<u64>) -> Result<Option<u64>, Error> {
            match (a, b) {
                (Some(a), Some(b)) => Ok(Some(a.checked_add(b).ok_or(Error::Capacity)?)),
                _ => Ok(None),
            }
        }
        Ok(Self {
            input: add(self.input, other.input)?,
            read: add(self.read, other.read)?,
            write: add(self.write, other.write)?,
            output: add(self.output, other.output)?,
        })
    }
}
impl Snapshot {
    fn report(&self) -> Result<Report, Error> {
        let mut report = empty_report(self.client);
        report.enabled = self.enabled;
        report.coverage = self.coverage.clone();
        report.consent_at = Some(self.consent_at.clone());
        report.refreshed_at = self.refreshed_at.clone();
        report.versions = self.versions.clone();
        if let Some(r) = &self.retired {
            report.retired_before = r.spans.last().map(|span| span.before.clone());
            report.accepted = r.accepted;
            report.conflicts = r.conflicts;
            report.counts = r.counts;
            report.covered_input = r.covered_input;
            report.covered_read = r.covered_read;
        }
        for counts in self.events.values() {
            let Some(c) = counts else {
                report.conflicts += 1;
                continue;
            };
            if report.accepted == 0 {
                report.counts = *c;
            } else {
                report.counts = report.counts.plus(c)?;
            }
            report.accepted += 1;
            if let (Some(input), Some(read)) = (c.input, c.read) {
                report.covered_input = report
                    .covered_input
                    .checked_add(input)
                    .ok_or(Error::Capacity)?;
                report.covered_read = report
                    .covered_read
                    .checked_add(read)
                    .ok_or(Error::Capacity)?;
            }
        }
        Ok(report)
    }
    /// Adds the response's timeline point the first time it is accepted.
    fn place(
        &mut self,
        identity: &str,
        at: time::OffsetDateTime,
        mut point: Point,
    ) -> Result<(), Error> {
        let id = store::digest(&self.key, b"response", identity.as_bytes())?;
        // A response inside a folded span keeps its counts but gets no point, so no point falls
        // in a span.
        if self.is_retired(at)? {
            return Ok(());
        }
        let at = minute(at)?;
        match self.timeline.get(&id) {
            // A later record of a response already placed: remember how far it reaches.
            Some(placed) => {
                if placed.at < at && self.until.get(&id).is_none_or(|u| *u < at) {
                    self.until.insert(id, at);
                }
            }
            None if self.events.contains_key(&id) => {
                point.at = at;
                self.timeline.insert(id, point);
            }
            None => {}
        }
        Ok(())
    }
    /// Keeps a compaction once, by the client's own identity for it.
    fn compacted(
        &mut self,
        identity: &str,
        at: time::OffsetDateTime,
        mut entry: Compaction,
    ) -> Result<(), Error> {
        let id = store::digest(&self.key, b"compaction", identity.as_bytes())?;
        entry.at = minute(at)?;
        self.compactions.entry(id).or_insert(entry);
        Ok(())
    }
    /// Drops the oldest compactions beyond the cap, once per refresh.
    fn trim_compactions(&mut self) {
        let excess = self.compactions.len().saturating_sub(MAX_COMPACTIONS);
        if excess == 0 {
            return;
        }
        let mut order: Vec<_> = self
            .compactions
            .iter()
            .map(|(id, c)| (c.at.clone(), id.clone()))
            .collect();
        order.sort();
        for (_, id) in order.into_iter().take(excess) {
            self.compactions.remove(&id);
        }
    }
    fn timeline(&self) -> Timeline {
        let mut points: Vec<_> = self
            .timeline
            .iter()
            .filter_map(|(id, point)| {
                let counts = (*self.events.get(id)?)?;
                Some(TimelinePoint {
                    point: point.clone(),
                    counts,
                })
            })
            .collect();
        points.sort_by(|a, b| a.point.at.cmp(&b.point.at));
        let mut compactions: Vec<_> = self.compactions.values().cloned().collect();
        compactions.sort_by(|a, b| a.at.cmp(&b.at));
        Timeline {
            schema: 1,
            adapter: self.client.adapter(),
            enabled: self.enabled,
            points,
            compactions,
            retired_before: self
                .retired
                .as_ref()
                .and_then(|r| r.spans.last())
                .map(|span| span.before.clone()),
        }
    }
    #[cfg(test)]
    fn observe(&mut self, identity: &str, counts: Counts) -> Result<(), Error> {
        self.observe_input(identity, counts, counts.input.ok_or(Error::State)?)
    }
    fn identities(&self) -> usize {
        self.events.len() + self.excluded.len() + self.discarded.len()
    }
    /// Whether a minute falls in a folded span.
    fn in_span(&self, at: &str) -> bool {
        self.retired.as_ref().is_some_and(|r| {
            r.spans.iter().any(|span| {
                span.from.as_deref().is_none_or(|from| from <= at) && at < span.before.as_str()
            })
        })
    }
    /// Whether a response observed at `at` falls in a folded span. Span ends are whole
    /// minutes, so comparing the minute is exact.
    fn is_retired(&self, at: time::OffsetDateTime) -> Result<bool, Error> {
        Ok(self.in_span(&minute(at)?))
    }
    /// Once identities pass `RETAIN_EVENTS`, folds the oldest timed responses into the retired
    /// totals, whole minutes at a time, down to `FOLD_TO`. Only minutes before `limit`, the
    /// earliest point any unread record can have, are folded; `None` means nothing is left
    /// unread. Later copies of a folded response are skipped by time, so no identity needs to be
    /// kept for it.
    fn retire(&mut self, limit: Option<&str>) -> Result<(), Error> {
        if self.identities() <= RETAIN_EVENTS {
            return Ok(());
        }
        // Under new history, consent time already skips every record a baseline identity
        // covers: pre-consent ones by time, untimed ones as rejected.
        if self.history == History::New && !self.excluded.is_empty() {
            self.excluded.clear();
            if self.identities() <= RETAIN_EVENTS {
                return Ok(());
            }
        }
        let excess = self.identities().saturating_sub(FOLD_TO);
        // Times further ahead than a day are clock errors and are never folded.
        let horizon = minute(time::OffsetDateTime::now_utc() + time::Duration::DAY)?;
        let limit = match limit {
            Some(l) if l < horizon.as_str() => l.to_string(),
            _ => horizon,
        };
        let mut order: Vec<(String, String)> = self
            .timeline
            .iter()
            .filter(|(_, p)| p.at < limit)
            .map(|(id, p)| (p.at.clone(), id.clone()))
            .collect();
        order.sort();
        if order.is_empty() {
            return Ok(());
        }
        let Some((last, _)) = order.get(excess.min(order.len()).saturating_sub(1)) else {
            return Ok(());
        };
        // Every response in the last folded minute goes too, so the span ends on a clean minute.
        // It never passes `limit`, a minute after every listed response.
        let before = after(last)?;
        let from = order.first().map(|(at, _)| at.clone());
        self.fold(&order, from, &before)
    }
    /// Folds every listed response timed in `from..before` and adds that span. Responses older
    /// than every held one may still be unread, so a span starts at the oldest folded one.
    fn fold(
        &mut self,
        order: &[(String, String)],
        from: Option<String>,
        before: &str,
    ) -> Result<(), Error> {
        let inside = |at: &str| from.as_deref().is_none_or(|f| f <= at) && at < before;
        let mut ids = Vec::new();
        for (_, id) in order.iter().filter(|(at, _)| inside(at)) {
            match self.until.get(id) {
                // A response with records past the span stays held, its point moved to its
                // latest record: a copy's earlier records are skipped by time and its later
                // ones match the identity.
                Some(until) if until.as_str() >= before && !self.in_span(until) => {
                    let until = until.clone();
                    if let Some(point) = self.timeline.get_mut(id) {
                        point.at = until;
                    }
                    self.until.remove(id);
                }
                _ => ids.push(id.clone()),
            }
        }
        self.fold_ids(&ids)?;
        let mut r = self.retired.take().unwrap_or_default();
        r.spans.push(Span {
            from,
            before: before.to_string(),
        });
        r.spans.sort_by(|a, b| a.from.cmp(&b.from));
        let mut spans: Vec<Span> = Vec::with_capacity(r.spans.len());
        for span in r.spans.drain(..) {
            match spans.last_mut() {
                Some(previous) if span.from.as_ref().is_none_or(|f| *f <= previous.before) => {
                    if previous.before < span.before {
                        previous.before = span.before;
                    }
                }
                _ => spans.push(span),
            }
        }
        r.spans = spans;
        self.retired = Some(r);
        // Too many separate spans: close the oldest gap, folding whatever it holds.
        let gap = self.retired.as_ref().and_then(|r| {
            (r.spans.len() > MAX_SPANS)
                .then(|| (r.spans[0].from.clone(), r.spans[1].before.clone()))
        });
        if let Some((from, before)) = gap {
            let order: Vec<(String, String)> = self
                .timeline
                .iter()
                .map(|(id, p)| (p.at.clone(), id.clone()))
                .collect();
            return self.fold(&order, from, &before);
        }
        Ok(())
    }
    /// Moves responses from the held identities into the retired totals.
    fn fold_ids(&mut self, ids: &[String]) -> Result<(), Error> {
        let mut r = self.retired.take().unwrap_or_default();
        for id in ids {
            self.timeline.remove(id);
            self.until.remove(id);
            self.source_inputs.remove(id);
            match self.events.remove(id).flatten() {
                Some(c) => {
                    r.counts = if r.accepted == 0 {
                        c
                    } else {
                        r.counts.plus(&c)?
                    };
                    r.accepted += 1;
                    if let (Some(input), Some(read)) = (c.input, c.read) {
                        r.covered_input =
                            r.covered_input.checked_add(input).ok_or(Error::Capacity)?;
                        r.covered_read = r.covered_read.checked_add(read).ok_or(Error::Capacity)?;
                    }
                }
                None => r.conflicts += 1,
            }
        }
        self.retired = Some(r);
        Ok(())
    }
    fn observe_input(
        &mut self,
        identity: &str,
        counts: Counts,
        source_input: u64,
    ) -> Result<(), Error> {
        let id = store::digest(&self.key, b"response", identity.as_bytes())?;
        if self.excluded.contains(&id) || self.discarded.contains(&id) {
            return Ok(());
        }
        if let Some(prior) = self.events.get_mut(&id) {
            if *prior != Some(counts) || self.source_inputs.get(&id) != Some(&source_input) {
                *prior = None;
            }
        } else {
            if self.identities() >= MAX_EVENTS {
                return Err(Error::Capacity);
            }
            self.source_inputs.insert(id.clone(), source_input);
            self.events.insert(id, Some(counts));
        }
        Ok(())
    }
}
fn empty_report(client: Client) -> Report {
    Report {
        schema: 1,
        enabled: false,
        adapter: client.adapter(),
        coverage_kind: "best_effort_observed_records",
        accepted: 0,
        conflicts: 0,
        counts: Counts::default(),
        covered_input: 0,
        covered_read: 0,
        coverage: Coverage::default(),
        consent_at: None,
        refreshed_at: None,
        retired_before: None,
        versions: BTreeMap::new(),
    }
}
/// Reads only private aggregate state; never opens a transcript source.
pub fn status(paths: &KedvioPaths) -> Result<Report, Error> {
    status_for(paths, Client::Codex)
}
/// Reads aggregate state for exactly one explicitly selected client.
pub fn status_for(paths: &KedvioPaths, client: Client) -> Result<Report, Error> {
    let store = store::Store::open_for(paths, client)?;
    match store.load()? {
        Some(s) => s.report(),
        None => Ok(empty_report(client)),
    }
}
/// Reads validated aggregate state without creating directories, locks or source reads.
///
/// # Errors
/// Rejects linked, malformed or oversized private snapshots.
pub fn status_read_only_for(paths: &KedvioPaths, client: Client) -> Result<Report, Error> {
    match store::read_snapshot(paths, client)? {
        Some(snapshot) => snapshot.report(),
        None => Ok(empty_report(client)),
    }
}

/// Reads the per-response timeline from private state without opening any source.
///
/// # Errors
/// Rejects linked, malformed or oversized private snapshots.
pub fn timeline_for(paths: &KedvioPaths, client: Client) -> Result<Timeline, Error> {
    Ok(match store::read_snapshot(paths, client)? {
        Some(snapshot) => snapshot.timeline(),
        None => Timeline {
            schema: 1,
            adapter: client.adapter(),
            enabled: false,
            points: Vec::new(),
            compactions: Vec::new(),
            retired_before: None,
        },
    })
}

/// Grants separate consent for one explicit root and an explicit history choice.
/// Re-enabling preserves checkpoints; changing root/history requires explicit reset.
pub fn enable(paths: &KedvioPaths, root: &Path, history: History) -> Result<Report, Error> {
    enable_for(paths, root, history, Client::Codex)
}
/// Grants client-specific consent without enabling any other provider.
pub fn enable_for(
    paths: &KedvioPaths,
    root: &Path,
    history: History,
    client: Client,
) -> Result<Report, Error> {
    let store = store::Store::open_for(paths, client)?;
    enable_in_store(&store, root, history, client)
}
fn enable_in_store(
    store: &store::Store,
    root: &Path,
    history: History,
    client: Client,
) -> Result<Report, Error> {
    let root = scan::Root::open(root)?;
    let mut s = match store.load()? {
        Some(s) => s,
        None => {
            let mut key = [0u8; 32];
            getrandom::fill(&mut key).map_err(|_| Error::State)?;
            Snapshot {
                schema: 2,
                client,
                key: hex::encode(key),
                root: String::new(),
                enabled: false,
                history,
                consent_at: now()?,
                refreshed_at: None,
                events: BTreeMap::new(),
                source_inputs: BTreeMap::new(),
                timeline: BTreeMap::new(),
                until: BTreeMap::new(),
                compactions: BTreeMap::new(),
                excluded: BTreeSet::new(),
                discarded: BTreeSet::new(),
                retired: None,
                sources: BTreeMap::new(),
                cursor: 0,
                coverage: Coverage::default(),
                versions: BTreeMap::new(),
            }
        }
    };
    let hash = root.identity(&s.key)?;
    if !s.root.is_empty() && (s.root != hash || s.history != history) {
        return Err(Error::Root);
    }
    if s.root.is_empty() {
        s.root = hash;
        if history == History::New {
            scan::baseline(&root, &mut s)?;
        }
    }
    s.enabled = true;
    let report = s.report()?;
    store.save(&s)?;
    Ok(report)
}
/// Stops ingestion without opening sources or deleting aggregates.
pub fn disable(paths: &KedvioPaths) -> Result<Report, Error> {
    disable_for(paths, Client::Codex)
}
/// Stops reads for the selected client only.
pub fn disable_for(paths: &KedvioPaths, client: Client) -> Result<Report, Error> {
    let store = store::Store::open_for(paths, client)?;
    if let Some(mut s) = store.load()? {
        s.enabled = false;
        let r = s.report()?;
        store.save(&s)?;
        Ok(r)
    } else {
        Ok(empty_report(client))
    }
}
/// Deletes only transcript-derived state after caller confirmation, including corrupt snapshots.
pub fn reset(paths: &KedvioPaths) -> Result<(), Error> {
    reset_for(paths, Client::Codex)
}
/// Deletes only the selected client's transcript-derived state after caller confirmation.
pub fn reset_for(paths: &KedvioPaths, client: Client) -> Result<(), Error> {
    store::Store::open_for(paths, client)?.reset()
}
/// Refreshes a bounded fair source slice under one atomic writer transaction.
/// Disabled consent is checked before touching the supplied source root.
pub fn refresh(paths: &KedvioPaths, root: &Path) -> Result<Report, Error> {
    refresh_for(paths, root, Client::Codex)
}
/// Refreshes only the selected client under its independent consent and writer lock.
pub fn refresh_for(paths: &KedvioPaths, root: &Path, client: Client) -> Result<Report, Error> {
    let store = store::Store::open_for(paths, client)?;
    refresh_in_store(&store, root)
}
fn refresh_in_store(store: &store::Store, root: &Path) -> Result<Report, Error> {
    let mut s = store.load()?.ok_or(Error::Disabled)?;
    if !s.enabled {
        return Err(Error::Disabled);
    }
    let root = scan::Root::open(root)?;
    if root.identity(&s.key)? != s.root {
        return Err(Error::Root);
    }
    scan::refresh(&root, &mut s)?;
    s.refreshed_at = Some(now()?);
    let report = s.report()?;
    store.save(&s)?;
    Ok(report)
}

/// Selected transcript mutation executed under its existing writer lock.
pub(crate) enum ReviewedChange<'a> {
    Enable { root: &'a Path, history: History },
    Disable,
    Refresh { root: &'a Path },
    ResetCounts,
}

/// Revalidates the reviewed snapshot under the transcript writer lock before mutation.
pub(crate) fn apply_reviewed(
    paths: &KedvioPaths,
    client: Client,
    expected: Option<&str>,
    change: ReviewedChange<'_>,
) -> Result<Report, Error> {
    let store = store::Store::open_for(paths, client)?;
    if !store.matches_hash(expected)? {
        return Err(Error::State);
    }
    match change {
        ReviewedChange::Enable { root, history } => enable_in_store(&store, root, history, client),
        ReviewedChange::Refresh { root } => refresh_in_store(&store, root),
        ReviewedChange::Disable | ReviewedChange::ResetCounts => {
            let Some(mut snapshot) = store.load()? else {
                return Ok(empty_report(client));
            };
            if matches!(change, ReviewedChange::Disable) {
                snapshot.enabled = false;
            } else {
                // Timed responses go behind a cut after the newest one, so their copies are
                // skipped by time and only untimed identities need to be kept. Folded totals
                // are dropped with the rest; the spans stay.
                // A clock error must not put the span's end in the future.
                let now = minute(time::OffsetDateTime::now_utc())?;
                if let Some(newest) = snapshot
                    .timeline
                    .values()
                    .map(|p| p.at.clone())
                    .chain(snapshot.until.values().cloned())
                    .max()
                    .map(|newest| newest.min(now))
                {
                    let order: Vec<_> = snapshot
                        .timeline
                        .iter()
                        .map(|(id, p)| (p.at.clone(), id.clone()))
                        .collect();
                    // Everything up to the newest response, unread history included, stays out.
                    snapshot.fold(&order, None, &after(&newest)?)?;
                }
                snapshot.discarded.extend(snapshot.events.keys().cloned());
                snapshot.events.clear();
                snapshot.source_inputs.clear();
                snapshot.timeline.clear();
                snapshot.until.clear();
                snapshot.compactions.clear();
                snapshot.retired = snapshot.retired.take().map(|r| Retired {
                    spans: r.spans,
                    ..Retired::default()
                });
                snapshot.coverage = Coverage::default();
                snapshot.refreshed_at = None;
            }
            let report = snapshot.report()?;
            store.save(&snapshot)?;
            Ok(report)
        }
    }
}

/// Reads the user's history selection without touching source logs or creating state.
pub(crate) fn history_read_only_for(
    paths: &KedvioPaths,
    client: Client,
) -> Result<Option<History>, Error> {
    Ok(store::read_snapshot(paths, client)?.map(|snapshot| snapshot.history))
}

/// Validates a source location and existing consent without scanning transcript contents.
pub(crate) fn review_source(
    paths: &KedvioPaths,
    client: Client,
    root: &Path,
    history: Option<History>,
    require_enabled: bool,
) -> Result<(), Error> {
    if !root.is_absolute() {
        return Err(Error::Root);
    }
    let snapshot = store::read_snapshot(paths, client)?;
    if require_enabled && !snapshot.as_ref().is_some_and(|snapshot| snapshot.enabled) {
        return Err(Error::Disabled);
    }
    let selected = scan::Root::open(root)?;
    match snapshot {
        Some(snapshot) => {
            if selected.identity(&snapshot.key)? != snapshot.root
                || history.is_some_and(|value| value != snapshot.history)
            {
                return Err(Error::Root);
            }
            if require_enabled && !snapshot.enabled {
                return Err(Error::Disabled);
            }
        }
        None if require_enabled => return Err(Error::Disabled),
        None => (),
    }
    Ok(())
}

#[cfg(test)]
mod reviewed_control_tests {
    #[test]
    fn reset_moves_the_cut_past_timed_responses_and_keeps_no_identities()
    -> Result<(), Box<dyn std::error::Error>> {
        use sha2::Digest;
        let temporary = tempfile::tempdir()?;
        let paths = crate::core::paths::KedvioPaths::from_root(temporary.path().join("state"));
        let root = temporary.path().join("source");
        std::fs::create_dir(&root)?;
        let line = |id: &str, at: &str| {
            format!(
                "{{\"timestamp\":\"{at}\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"{id}\",\"usage\":{{\"input_tokens\":5,\"cached_input_tokens\":0,\"output_tokens\":1}}}}}}\n"
            )
        };
        let meta = "{\"type\":\"session_meta\",\"payload\":{\"cli_version\":\"0.160.0\"}}\n";
        std::fs::write(
            root.join("a.jsonl"),
            format!(
                "{meta}{}{}",
                line("one", "2026-01-01T00:00:10Z"),
                line("two", "2026-01-01T00:05:30Z")
            ),
        )?;
        super::enable(&paths, &root, super::History::Existing)?;
        assert_eq!(super::refresh(&paths, &root)?.accepted, 2);

        let bytes = std::fs::read(paths.root.join("transcripts/snapshot.json"))?;
        let hash = hex::encode(sha2::Sha256::digest(&bytes));
        let report = super::apply_reviewed(
            &paths,
            super::Client::Codex,
            Some(&hash),
            super::ReviewedChange::ResetCounts,
        )?;
        assert_eq!(report.accepted, 0);
        assert_eq!(
            report.retired_before.as_deref(),
            Some("2026-01-01T00:06:00Z")
        );
        {
            let store = super::store::Store::open_for(&paths, super::Client::Codex)?;
            let snapshot = store.load()?.ok_or("snapshot")?;
            assert!(snapshot.discarded.is_empty());
            assert!(snapshot.events.is_empty());
        }

        // A copy of a reset response is skipped by time; a new one counts.
        std::fs::write(
            root.join("b.jsonl"),
            format!(
                "{meta}{}{}",
                line("one", "2026-01-01T00:00:10Z"),
                line("three", "2026-01-01T00:07:00Z")
            ),
        )?;
        let report = super::refresh(&paths, &root)?;
        assert_eq!(report.accepted, 1);
        assert_eq!(report.coverage.retired, 1);
        Ok(())
    }
    #[test]
    fn disabled_review_does_not_probe_the_selected_source() -> Result<(), Box<dyn std::error::Error>>
    {
        let temporary = tempfile::tempdir()?;
        let paths = crate::core::paths::KedvioPaths::from_root(temporary.path().join("state"));
        assert!(matches!(
            super::review_source(
                &paths,
                super::Client::Codex,
                &temporary.path().join("missing-source"),
                None,
                true
            ),
            Err(super::Error::Disabled)
        ));
        assert!(!paths.root.exists());
        Ok(())
    }
}
