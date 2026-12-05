//! How records from each client version fared, so a transcript format change is noticed from
//! the records themselves rather than from a list of tested versions.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Versions kept at most. A new version past this replaces the one seen least recently.
pub(super) const MAX_VERSIONS: usize = 32;
/// Only versions seen within this many days are checked, so a warning clears after an upgrade.
pub const RECENT_DAYS: i64 = 14;
/// A version needs this many records before its rates mean anything.
const MIN_RECORDS: u64 = 20;
/// Rejecting this share of a version's records, or more, suggests its format changed.
const REJECTED_PERCENT: u64 = 10;

/// Record outcomes for one client version. Counts only: no content, paths or identities.
///
/// A record is one transcript line. Claude Code writes one line per content block and copies
/// earlier lines when a session resumes, so these run higher than the accepted responses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionTally {
    /// Records read.
    pub accepted: u64,
    /// Records that failed the field checks.
    pub rejected: u64,
    /// Records read that carried no cache token counts.
    #[serde(default, skip_serializing_if = "super::is_zero")]
    pub without_cache: u64,
    /// Newest UTC day a record of this version was written, as `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_seen: String,
}

impl VersionTally {
    fn seen(&self) -> u64 {
        self.accepted.saturating_add(self.rejected)
    }
}

/// A sign that one client version writes transcripts differently from what Kedvio reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatChange {
    /// Many of the version's records failed the field checks.
    Unreadable {
        /// Client version.
        version: String,
        /// Records that failed.
        rejected: u64,
        /// Records seen in all.
        seen: u64,
    },
    /// None of the version's responses carry cache counts, though another version's do.
    NoCacheCounts {
        /// Client version.
        version: String,
        /// Responses read.
        accepted: u64,
    },
}

/// Adds one outcome to a version's tally for a record written on `day` (`YYYY-MM-DD`), keeping
/// at most [`MAX_VERSIONS`] versions: a new version replaces the one seen least recently, then
/// the one with fewest records.
pub(super) fn record(
    versions: &mut BTreeMap<String, VersionTally>,
    version: &str,
    day: &str,
    change: impl FnOnce(&mut VersionTally),
) {
    if !versions.contains_key(version) && versions.len() >= MAX_VERSIONS {
        let stalest = versions
            .iter()
            .min_by(|(_, a), (_, b)| a.last_seen.cmp(&b.last_seen).then(a.seen().cmp(&b.seen())))
            .map(|(name, _)| name.clone());
        if let Some(name) = stalest {
            versions.remove(&name);
        }
    }
    let tally = versions.entry(version.to_string()).or_default();
    change(tally);
    if tally.last_seen.as_str() < day {
        tally.last_seen = day.to_string();
    }
}

/// Versions seen on or after `since` (`YYYY-MM-DD`) whose records suggest a format change, in
/// version-name order.
#[must_use]
pub fn changes(versions: &BTreeMap<String, VersionTally>, since: &str) -> Vec<FormatChange> {
    let cache_elsewhere = |this: &str| {
        versions.iter().any(|(name, tally)| {
            name != this && tally.accepted >= MIN_RECORDS && tally.without_cache < tally.accepted
        })
    };
    versions
        .iter()
        .filter_map(|(version, tally)| {
            let seen = tally.seen();
            if seen < MIN_RECORDS || tally.last_seen.as_str() < since {
                return None;
            }
            if tally.rejected.saturating_mul(100) >= seen.saturating_mul(REJECTED_PERCENT) {
                return Some(FormatChange::Unreadable {
                    version: version.clone(),
                    rejected: tally.rejected,
                    seen,
                });
            }
            (tally.accepted >= MIN_RECORDS
                && tally.without_cache == tally.accepted
                && cache_elsewhere(version))
            .then(|| FormatChange::NoCacheCounts {
                version: version.clone(),
                accepted: tally.accepted,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: &str = "2026-12-05";
    const SINCE: &str = "2026-11-21";

    fn tally(accepted: u64, rejected: u64, without_cache: u64) -> VersionTally {
        VersionTally {
            accepted,
            rejected,
            without_cache,
            last_seen: TODAY.into(),
        }
    }

    fn changes_since(versions: &BTreeMap<String, VersionTally>) -> Vec<FormatChange> {
        changes(versions, SINCE)
    }

    fn of(entries: &[(&str, VersionTally)]) -> BTreeMap<String, VersionTally> {
        entries
            .iter()
            .map(|(name, tally)| ((*name).to_string(), tally.clone()))
            .collect()
    }

    #[test]
    fn a_tenth_rejected_out_of_twenty_is_a_change() {
        assert_eq!(
            changes_since(&of(&[("2.1.340", tally(18, 2, 0))])),
            vec![FormatChange::Unreadable {
                version: "2.1.340".into(),
                rejected: 2,
                seen: 20
            }]
        );
    }

    #[test]
    fn too_few_records_or_a_low_share_is_not() {
        assert!(changes_since(&of(&[("2.1.340", tally(10, 9, 0))])).is_empty());
        assert!(changes_since(&of(&[("2.1.331", tally(2_900, 3, 0))])).is_empty());
    }

    #[test]
    fn no_cache_counts_is_a_change_only_when_another_version_has_them() {
        let alone = of(&[("2.1.340", tally(25, 0, 25))]);
        assert!(changes_since(&alone).is_empty());
        let mixed = of(&[("2.1.334", tally(500, 0, 0)), ("2.1.340", tally(25, 0, 25))]);
        assert_eq!(
            changes_since(&mixed),
            vec![FormatChange::NoCacheCounts {
                version: "2.1.340".into(),
                accepted: 25
            }]
        );
        let some = of(&[("2.1.334", tally(500, 0, 0)), ("2.1.340", tally(25, 0, 24))]);
        assert!(changes_since(&some).is_empty());
    }

    #[test]
    fn a_version_not_seen_recently_is_not_checked() {
        let mut old = tally(0, 40, 0);
        old.last_seen = "2026-11-01".into();
        assert!(changes_since(&of(&[("2.1.170", old)])).is_empty());
    }

    #[test]
    fn the_version_seen_least_recently_makes_room_for_a_new_one() {
        let mut versions = BTreeMap::new();
        // Older versions were last seen on earlier days, one of them earliest.
        for n in 0..MAX_VERSIONS as u64 {
            record(&mut versions, &format!("1.0.{n}"), "2026-11-20", |t| {
                t.accepted = 1_000 + n;
            });
        }
        if let Some(oldest) = versions.get_mut("1.0.7") {
            oldest.last_seen = "2026-10-01".into();
        }
        record(&mut versions, "2.0.0", TODAY, |t| t.accepted += 1);
        assert_eq!(versions.len(), MAX_VERSIONS);
        assert!(!versions.contains_key("1.0.7"));
        assert_eq!(versions["2.0.0"].accepted, 1);
        assert_eq!(versions["2.0.0"].last_seen, TODAY);
        // Two new versions arriving in turn keep each other: the older ones make room.
        record(&mut versions, "2.0.1", TODAY, |t| t.accepted += 1);
        record(&mut versions, "2.0.0", TODAY, |t| t.accepted += 1);
        assert_eq!(versions["2.0.0"].accepted, 2);
        assert!(versions.contains_key("2.0.1"));
    }
}
