//! Separately consented, bounded, best-effort provider usage accounting.
//!
//! Well-formed client envelopes are recognized; versions outside the tested lists are counted as
//! untested. No source content or original identities are retained, and provider billing
//! completeness is unknown. Besides totals, each accepted response keeps a timeline point: the
//! minute it was observed, a keyed source digest standing in for its session, the model and
//! context window when reported, and whether a subagent produced it. Compactions keep the same
//! time and session plus token sizes when the client reports them.
mod claude;
mod native;
pub(crate) use native::version_like;
mod scan;
mod store;
mod validation;

use crate::core::paths::KedvioPaths;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const MAX_EVENTS: usize = 10_000;
const MAX_SOURCES: usize = 2048;
const MAX_FILE: usize = 16 * 1024 * 1024;
/// Largest source offset a checkpoint may hold; refreshes read past it in bounded slices.
const MAX_SOURCE: usize = 1 << 32;
const MAX_STATE: usize = 16 * 1024 * 1024;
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

/// Claude Code versions whose transcript records were checked field by field.
pub const CLAUDE_TESTED: &[&str] = &["2.1.285", "2.1.331", "2.1.334"];
/// Codex versions whose transcript records were checked field by field.
pub const CODEX_TESTED: &[&str] = &["0.160.0", "0.171.0-alpha.13.2"];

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
    /// Sources read from a client version outside the tested list. Their records passed the
    /// same field checks; the label says the version itself was not qualified.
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
    /// Compactions, keyed by a digest of their source and position.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    compactions: BTreeMap<String, Compaction>,
    excluded: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    discarded: BTreeSet<String>,
    sources: BTreeMap<String, Checkpoint>,
    cursor: usize,
    coverage: Coverage,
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
fn now() -> Result<String, Error> {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| Error::State)
}
impl Snapshot {
    fn report(&self) -> Result<Report, Error> {
        let mut report = empty_report(self.client);
        report.enabled = self.enabled;
        report.coverage = self.coverage.clone();
        report.consent_at = Some(self.consent_at.clone());
        report.refreshed_at = self.refreshed_at.clone();
        for counts in self.events.values() {
            let Some(c) = counts else {
                report.conflicts += 1;
                continue;
            };
            if report.accepted == 0 {
                report.counts = *c;
            } else {
                fn add(a: Option<u64>, b: Option<u64>) -> Result<Option<u64>, Error> {
                    match (a, b) {
                        (Some(a), Some(b)) => Ok(Some(a.checked_add(b).ok_or(Error::Capacity)?)),
                        _ => Ok(None),
                    }
                }
                report.counts = Counts {
                    input: add(report.counts.input, c.input)?,
                    read: add(report.counts.read, c.read)?,
                    write: add(report.counts.write, c.write)?,
                    output: add(report.counts.output, c.output)?,
                };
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
        if self.events.contains_key(&id) && !self.timeline.contains_key(&id) {
            point.at = minute(at)?;
            self.timeline.insert(id, point);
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
        }
    }
    #[cfg(test)]
    fn observe(&mut self, identity: &str, counts: Counts) -> Result<(), Error> {
        self.observe_input(identity, counts, counts.input.ok_or(Error::State)?)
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
            if self.events.len() + self.excluded.len() + self.discarded.len() >= MAX_EVENTS {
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
                compactions: BTreeMap::new(),
                excluded: BTreeSet::new(),
                discarded: BTreeSet::new(),
                sources: BTreeMap::new(),
                cursor: 0,
                coverage: Coverage::default(),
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
                snapshot.discarded.extend(snapshot.events.keys().cloned());
                snapshot.events.clear();
                snapshot.source_inputs.clear();
                snapshot.timeline.clear();
                snapshot.compactions.clear();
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
