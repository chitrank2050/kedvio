//! Explicit offline, whole-selection assumptions and checked decimal input costs.
use crate::metrics::transcripts::Counts;
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Read, path::Path};

/// Controlled pricing failures never include profile contents or source paths.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Invalid, oversized, unreadable or unsupported profile.
    #[error(
        "invalid cache pricing profile: require a regular file <=16 KiB, USD decimal rates, valid date, provider/model, scope and TTL/tier assumptions"
    )]
    Profile,
    /// Checked decimal arithmetic exceeded supported capacity or counts contradicted.
    #[error("cache pricing arithmetic unavailable: overflow or contradictory input counts")]
    Arithmetic,
}
/// Explicit assumptions apply to every selected observation, not inferred model facts.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    provider: String,
    model: String,
    currency: String,
    effective_date: String,
    scope: String,
    ordinary_input_usd_per_million: String,
    cache_read_usd_per_million: String,
    cache_write_usd_per_million: String,
    cache_write_assumption: String,
    assume_missing_cache_writes_zero: bool,
}
/// Decimal USD strings retain exact arithmetic and negative net estimates.
#[derive(Debug)]
pub struct Estimate {
    /// All observed input priced at the assumed ordinary rate.
    pub baseline: String,
    /// Ordinary, read and write input priced at their respective assumed rates.
    pub observed: String,
    /// Baseline minus observed; not Kedvio-attributed or invoice savings.
    pub net: String,
}
impl Profile {
    /// Parses a strictly bounded profile with no unknown or duplicate fields.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > 16 * 1024 {
            return Err(Error::Profile);
        }
        let profile: Self = serde_json::from_slice(bytes).map_err(|_| Error::Profile)?;
        fn text(value: &str, max: usize) -> bool {
            !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
        }
        if profile.currency != "USD"
            || profile.scope != "all_selected_observations"
            || !text(&profile.provider, 128)
            || !text(&profile.model, 128)
            || !text(&profile.cache_write_assumption, 512)
            || !valid_date(&profile.effective_date)
        {
            return Err(Error::Profile);
        }
        rate(&profile.ordinary_input_usd_per_million)?;
        rate(&profile.cache_read_usd_per_million)?;
        rate(&profile.cache_write_usd_per_million)?;
        Ok(profile)
    }
    /// Reads one explicit regular file without following symlinks or blocking on pipes.
    pub fn read(path: &Path) -> Result<Self, Error> {
        let fd = rustix::fs::open(
            path,
            rustix::fs::OFlags::RDONLY
                | rustix::fs::OFlags::NOFOLLOW
                | rustix::fs::OFlags::NONBLOCK
                | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )
        .map_err(|_| Error::Profile)?;
        let file = File::from(fd);
        let metadata = file.metadata().map_err(|_| Error::Profile)?;
        if !metadata.is_file() || metadata.len() > 16 * 1024 {
            return Err(Error::Profile);
        }
        let mut bytes = Vec::new();
        file.take(16 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Profile)?;
        Self::parse(&bytes)
    }
    /// Computes input-only estimates; unknown counts remain unavailable unless writes
    /// are explicitly assumed zero. This does not modify the exported observed counts.
    pub fn estimate(&self, counts: &Counts) -> Result<Option<Estimate>, Error> {
        let (Some(input), Some(read)) = (counts.input, counts.read) else {
            return Ok(None);
        };
        let write = match counts.write {
            Some(write) => write,
            None if self.assume_missing_cache_writes_zero => 0,
            None => return Ok(None),
        };
        let ordinary = input
            .checked_sub(read)
            .and_then(|n| n.checked_sub(write))
            .ok_or(Error::Arithmetic)?;
        let ordinary_rate = rate(&self.ordinary_input_usd_per_million)?;
        let read_rate = rate(&self.cache_read_usd_per_million)?;
        let write_rate = rate(&self.cache_write_usd_per_million)?;
        let mul = |n: u64, r: i128| i128::from(n).checked_mul(r).ok_or(Error::Arithmetic);
        let baseline = mul(input, ordinary_rate)?;
        let observed = mul(ordinary, ordinary_rate)?
            .checked_add(mul(read, read_rate)?)
            .and_then(|n| n.checked_add(mul(write, write_rate).ok()?))
            .ok_or(Error::Arithmetic)?;
        let net = baseline.checked_sub(observed).ok_or(Error::Arithmetic)?;
        Ok(Some(Estimate {
            baseline: usd(baseline),
            observed: usd(observed),
            net: usd(net),
        }))
    }
}
fn rate(text: &str) -> Result<i128, Error> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty()
        || whole.len() > 12
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 6
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || (text.contains('.') && fraction.is_empty())
    {
        return Err(Error::Profile);
    }
    let whole = whole.parse::<i128>().map_err(|_| Error::Profile)?;
    let fraction = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i128>().map_err(|_| Error::Profile)?
            * 10_i128.pow(6 - fraction.len() as u32)
    };
    Ok(whole * 1_000_000 + fraction)
}
fn usd(pico: i128) -> String {
    let magnitude = pico.unsigned_abs();
    format!(
        "{}{}.{:012}",
        if pico < 0 { "-" } else { "" },
        magnitude / 1_000_000_000_000,
        magnitude % 1_000_000_000_000
    )
}
fn valid_date(value: &str) -> bool {
    if value.len() != 10
        || value.as_bytes()[4] != b'-'
        || value.as_bytes()[7] != b'-'
        || !value
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return false;
    }
    let parsed = (
        value[..4].parse::<i32>(),
        value[5..7].parse::<u8>(),
        value[8..].parse::<u8>(),
    );
    match parsed {
        (Ok(year), Ok(month), Ok(day)) => time::Month::try_from(month)
            .ok()
            .and_then(|month| time::Date::from_calendar_date(year, month, day).ok())
            .is_some(),
        _ => false,
    }
}
