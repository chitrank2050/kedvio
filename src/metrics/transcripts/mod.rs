//! Separately consented, bounded, best-effort native Codex usage accounting.
//!
//! Only the pinned 0.160.0 JSONL envelope is recognized. No source content or
//! original identities are retained, and provider billing completeness is unknown.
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

const MAX_EVENTS: usize = 10_000;
const MAX_SOURCES: usize = 2048;
const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_STATE: usize = 4 * 1024 * 1024;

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
    /// Oversized files or records.
    pub oversized: u64,
    /// Sources with an uncommitted tail.
    pub partial: u64,
    /// Sources whose committed prefix changed or was truncated.
    pub uncertain: u64,
    /// Discovery encountered symlinks or non-regular entries.
    pub skipped: u64,
    /// Number of discovered sources awaiting this refresh's fair scan.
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
    key: String,
    root: String,
    enabled: bool,
    history: History,
    consent_at: String,
    refreshed_at: Option<String>,
    events: BTreeMap<String, Option<Counts>>,
    excluded: BTreeSet<String>,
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
}
fn now() -> Result<String, Error> {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| Error::State)
}
impl Snapshot {
    fn report(&self) -> Result<Report, Error> {
        let mut report = empty_report();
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
    fn observe(&mut self, identity: &str, counts: Counts) -> Result<(), Error> {
        let id = store::digest(&self.key, b"response", identity.as_bytes())?;
        if self.excluded.contains(&id) {
            return Ok(());
        }
        if let Some(prior) = self.events.get_mut(&id) {
            if *prior != Some(counts) {
                *prior = None;
            }
        } else {
            if self.events.len() + self.excluded.len() >= MAX_EVENTS {
                return Err(Error::Capacity);
            }
            self.events.insert(id, Some(counts));
        }
        Ok(())
    }
}
fn empty_report() -> Report {
    Report {
        schema: 1,
        enabled: false,
        adapter: "codex_native_0.160.0",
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
    let store = store::Store::open(paths)?;
    match store.load()? {
        Some(s) => s.report(),
        None => Ok(empty_report()),
    }
}
/// Grants separate consent for one explicit root and an explicit history choice.
/// Re-enabling preserves checkpoints; changing root/history requires explicit reset.
pub fn enable(paths: &KedvioPaths, root: &Path, history: History) -> Result<Report, Error> {
    let store = store::Store::open(paths)?;
    let root = scan::Root::open(root)?;
    let mut s = match store.load()? {
        Some(s) => s,
        None => {
            let mut key = [0u8; 32];
            getrandom::fill(&mut key).map_err(|_| Error::State)?;
            Snapshot {
                schema: 1,
                key: hex::encode(key),
                root: String::new(),
                enabled: false,
                history,
                consent_at: now()?,
                refreshed_at: None,
                events: BTreeMap::new(),
                excluded: BTreeSet::new(),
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
    let store = store::Store::open(paths)?;
    if let Some(mut s) = store.load()? {
        s.enabled = false;
        let r = s.report()?;
        store.save(&s)?;
        Ok(r)
    } else {
        Ok(empty_report())
    }
}
/// Deletes only transcript-derived state after caller confirmation, including corrupt snapshots.
pub fn reset(paths: &KedvioPaths) -> Result<(), Error> {
    store::Store::open(paths)?.reset()
}
/// Refreshes a bounded fair source slice under one atomic writer transaction.
/// Disabled consent is checked before touching the supplied source root.
pub fn refresh(paths: &KedvioPaths, root: &Path) -> Result<Report, Error> {
    let store = store::Store::open(paths)?;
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
