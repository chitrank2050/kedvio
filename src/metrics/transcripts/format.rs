//! How records from each client version fared, so a transcript format change is noticed from
//! the records themselves rather than from a list of tested versions.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Versions kept at most. A new version past this replaces the one with the fewest records.
pub(super) const MAX_VERSIONS: usize = 32;
/// A version needs this many records before its rates mean anything.
const MIN_RECORDS: u64 = 20;
/// Rejecting this share of a version's records, or more, suggests its format changed.
const REJECTED_PERCENT: u64 = 10;

/// Record outcomes for one client version. Counts only: no content, paths or identities.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionTally {
    /// Responses read.
    pub accepted: u64,
    /// Records that failed the field checks.
    pub rejected: u64,
    /// Responses read that carried no cache token counts.
    #[serde(default, skip_serializing_if = "super::is_zero")]
    pub without_cache: u64,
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

/// Adds one outcome to a version's tally, keeping at most [`MAX_VERSIONS`] versions.
pub(super) fn record(
    versions: &mut BTreeMap<String, VersionTally>,
    version: &str,
    change: impl FnOnce(&mut VersionTally),
) {
    if !versions.contains_key(version) && versions.len() >= MAX_VERSIONS {
        let smallest = versions
            .iter()
            .min_by_key(|(_, tally)| tally.seen())
            .map(|(name, _)| name.clone());
        if let Some(name) = smallest {
            versions.remove(&name);
        }
    }
    change(versions.entry(version.to_string()).or_default());
}

/// Versions whose records suggest a format change, in version-name order.
#[must_use]
pub fn changes(versions: &BTreeMap<String, VersionTally>) -> Vec<FormatChange> {
    let cache_elsewhere = |this: &str| {
        versions.iter().any(|(name, tally)| {
            name != this && tally.accepted >= MIN_RECORDS && tally.without_cache < tally.accepted
        })
    };
    versions
        .iter()
        .filter_map(|(version, tally)| {
            let seen = tally.seen();
            if seen < MIN_RECORDS {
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

    fn tally(accepted: u64, rejected: u64, without_cache: u64) -> VersionTally {
        VersionTally {
            accepted,
            rejected,
            without_cache,
        }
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
            changes(&of(&[("2.1.340", tally(18, 2, 0))])),
            vec![FormatChange::Unreadable {
                version: "2.1.340".into(),
                rejected: 2,
                seen: 20
            }]
        );
    }

    #[test]
    fn too_few_records_or_a_low_share_is_not() {
        assert!(changes(&of(&[("2.1.340", tally(10, 9, 0))])).is_empty());
        assert!(changes(&of(&[("2.1.331", tally(2_900, 3, 0))])).is_empty());
    }

    #[test]
    fn no_cache_counts_is_a_change_only_when_another_version_has_them() {
        let alone = of(&[("2.1.340", tally(25, 0, 25))]);
        assert!(changes(&alone).is_empty());
        let mixed = of(&[("2.1.334", tally(500, 0, 0)), ("2.1.340", tally(25, 0, 25))]);
        assert_eq!(
            changes(&mixed),
            vec![FormatChange::NoCacheCounts {
                version: "2.1.340".into(),
                accepted: 25
            }]
        );
        let some = of(&[("2.1.334", tally(500, 0, 0)), ("2.1.340", tally(25, 0, 24))]);
        assert!(changes(&some).is_empty());
    }

    #[test]
    fn the_smallest_version_makes_room_for_a_new_one() {
        let mut versions = BTreeMap::new();
        for n in 0..MAX_VERSIONS as u64 {
            record(&mut versions, &format!("1.0.{n}"), |t| t.accepted = n + 1);
        }
        record(&mut versions, "2.0.0", |t| t.accepted += 1);
        assert_eq!(versions.len(), MAX_VERSIONS);
        assert!(!versions.contains_key("1.0.0"));
        assert_eq!(versions["2.0.0"].accepted, 1);
    }
}
