//! Where the money goes: an estimate at list prices from the token counts agents recorded.
use crate::{
    core::{error::KedvioError, paths::KedvioPaths},
    dashboard::ui::format_number,
    metrics::transcripts::{self, Client, Timeline, TimelinePoint},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use time::OffsetDateTime;

/// Published list prices by model.
pub mod prices;

/// A cache miss smaller than this is not reported as a rebuild.
const REBUILD_TOKENS: u64 = 5_000;
/// A save that lasts an hour costs twice the input price; a shorter one, a quarter more.
const HOUR: f64 = 2.0;
const SHORT: f64 = 1.25;
/// Fast mode doubles every price of the models that have it.
const FAST: f64 = 2.0;

/// Estimated cost by what it paid for. The parts add up to the total.
#[derive(Debug, Default, Serialize)]
pub struct Usd {
    /// Everything below.
    pub total: f64,
    /// Re-reading the conversation from the cache.
    pub cache_read: f64,
    /// Saving new content to the cache.
    pub cache_saved: f64,
    /// Paying again for content that had been in the cache.
    pub cache_rebuilt: f64,
    /// Everything the model wrote.
    pub output: f64,
    /// New input that was not saved to the cache.
    pub uncached_input: f64,
}
/// Rebuilds with one cause.
#[derive(Debug, Default, Serialize)]
pub struct Rebuild {
    /// Replies that rebuilt the cache.
    pub count: usize,
    /// What that cost; part of [`Usd::cache_rebuilt`].
    pub usd: f64,
}
/// Cache rebuilds by likely cause.
#[derive(Debug, Default, Serialize)]
pub struct Rebuilds {
    /// The pause was longer than the cache lasts.
    pub pause: Rebuild,
    /// The conversation had just been compacted.
    pub compaction: Rebuild,
    /// Another model answered; each has its own cache.
    pub model_change: Rebuild,
    /// Nothing recorded explains it.
    pub other: Rebuild,
}
/// What sessions load before the first reply.
#[derive(Debug, Serialize)]
pub struct Start {
    /// Sessions whose first reply was seen.
    pub sessions: usize,
    /// Middle prompt size of those first replies.
    pub median_tokens: u64,
    /// Re-reading that first prompt in later replies; part of [`Usd::cache_read`].
    pub reread_usd: f64,
}
/// Priced replies on one UTC day.
#[derive(Debug, Serialize)]
pub struct Day {
    /// UTC date in YYYY-MM-DD form.
    pub day: String,
    /// Priced replies, including subagents.
    pub replies: usize,
    /// Full cost of those replies.
    pub usd: f64,
}
/// Main replies with large prompts.
#[derive(Debug, Serialize)]
pub struct Long {
    /// Exclusive prompt size threshold.
    pub over_tokens: u64,
    /// Priced main replies above the threshold.
    pub replies: usize,
    /// Full cost of those replies.
    pub usd: f64,
}
/// One agent's bill. Agents are never added together.
#[derive(Debug, Serialize)]
pub struct ClientBill {
    /// The agent.
    pub client: Client,
    /// `enabled`, `disabled` or `not_enabled`.
    pub status: &'static str,
    /// Priced replies.
    pub replies: usize,
    /// Main conversations those replies belong to.
    pub sessions: usize,
    /// Minute of the first and last priced reply.
    pub from: Option<String>,
    /// See `from`.
    pub to: Option<String>,
    /// Estimated cost, absent when nothing could be priced.
    pub usd: Option<Usd>,
    /// Daily totals, oldest first.
    pub days: Vec<Day>,
    /// Part of the total spent on large prompts in main conversations.
    pub long: Long,
    /// Part of the total spent by subagents.
    pub subagents_usd: f64,
    /// Cache rebuilds in main conversations.
    pub rebuilds: Rebuilds,
    /// Absent when no session's first reply is known.
    pub start: Option<Start>,
    /// Replies left out, by model, because there is no price for it.
    pub unpriced: BTreeMap<String, usize>,
    /// Replies left out because a token count is missing.
    pub incomplete: usize,
    /// Priced replies whose save time wasn't recorded, priced at the lower rate.
    pub unknown_cache_time: usize,
    /// Priced replies whose cache saves weren't reported, priced as ordinary input.
    pub unknown_cache_saves: usize,
    /// Transcript files the last refresh left for later.
    pub unread_files: usize,
    /// Older replies may be missing before this minute.
    pub retired_before: Option<String>,
}
/// Versioned export.
#[derive(Debug, Serialize)]
pub struct Bill {
    /// Schema version.
    pub schema: u32,
    /// Always `list_price_estimate`: not an invoice.
    pub kind: &'static str,
    /// Day the prices were checked.
    pub prices_checked: &'static str,
    /// One entry per agent.
    pub clients: Vec<ClientBill>,
}

fn minute(at: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(at, &time::format_description::well_known::Rfc3339).ok()
}
fn share(tokens: u64, per_million: f64) -> f64 {
    tokens as f64 * per_million / 1e6
}

/// Prices one agent's timeline. Replies before `since` only set the scene for later ones.
pub fn price(client: Client, timeline: Timeline, since: Option<OffsetDateTime>) -> ClientBill {
    let mut bill = ClientBill {
        client,
        status: if timeline.enabled {
            "enabled"
        } else {
            "disabled"
        },
        replies: 0,
        sessions: 0,
        from: None,
        to: None,
        usd: None,
        days: Vec::new(),
        long: Long {
            over_tokens: 200_000,
            replies: 0,
            usd: 0.0,
        },
        subagents_usd: 0.0,
        rebuilds: Rebuilds::default(),
        start: None,
        unpriced: BTreeMap::new(),
        incomplete: 0,
        unknown_cache_time: 0,
        unknown_cache_saves: 0,
        unread_files: 0,
        retired_before: timeline.retired_before,
    };
    let mut points = timeline.points;
    // Times are whole minutes. Within one, a conversation only grows, unless it is compacted:
    // then a reply belongs to the side whose size it is closer to.
    let compacted = |p: &TimelinePoint| {
        timeline
            .compactions
            .iter()
            .any(|c| c.at == p.point.at && follows(c, p) == Some(true))
    };
    points.sort_by_cached_key(|p| {
        (
            p.point.session.clone(),
            p.point.at.clone(),
            compacted(p),
            p.counts.input,
        )
    });
    let mut days = BTreeMap::new();
    let mut usd = Usd::default();
    let mut sessions = BTreeSet::new();
    let mut starts = Vec::new();
    let mut reread = 0.0;
    let mut start: Option<(&str, u64)> = None;
    let mut before: Option<&TimelinePoint> = None;
    let mut lasts = 0;
    for reply in &points {
        let point = &reply.point;
        let previous = before.filter(|p| !point.agent && p.point.session == point.session);
        let lasted = lasts;
        if !point.agent {
            before = Some(reply);
            // Reading the cache renews it, so what the last save bought still holds.
            if previous.is_none() || reply.counts.write.is_some_and(|saved| saved > 0) {
                lasts = lifetime(reply);
            }
        }
        let (Some(input), Some(read), Some(output)) =
            (reply.counts.input, reply.counts.read, reply.counts.output)
        else {
            bill.incomplete += usize::from(shown(&point.at, since));
            continue;
        };
        if point.start && !point.agent {
            start = Some((&point.session, input));
        }
        if !shown(&point.at, since) {
            continue;
        }
        let model = point.model.as_deref().unwrap_or("unknown");
        let Some(price) = prices::price(model, input) else {
            *bill.unpriced.entry(model.to_string()).or_default() += 1;
            continue;
        };
        let fast = if point.fast { FAST } else { 1.0 };
        let saved = reply.counts.write.unwrap_or(0);
        let hour = point.hour.unwrap_or(0).min(saved);
        let ordinary = input.saturating_sub(read).saturating_sub(saved);
        if price.charges_saves && reply.counts.write.is_none() {
            bill.unknown_cache_saves += 1;
        }
        if client == Client::Claude && saved > 0 && point.hour.is_none() {
            bill.unknown_cache_time += 1;
        }
        let save_usd = fast
            * if price.charges_saves {
                share(hour, price.input * HOUR) + share(saved - hour, price.input * SHORT)
            } else {
                share(saved, price.input)
            };
        let ordinary_usd = fast * share(ordinary, price.input);
        // The part of this prompt that the previous reply had left in the cache. Without a
        // count of its saves, all of its prompt is taken to be there.
        let kept = previous.map_or(0, |p| {
            match (p.counts.read, p.counts.write) {
                (Some(read), Some(saved)) => read.saturating_add(saved),
                _ => p.counts.input.unwrap_or(0),
            }
            .min(input)
        });
        let lost = kept.saturating_sub(read);
        let (mut rebuilt_save, mut rebuilt_ordinary) = (0.0, 0.0);
        if lost > REBUILD_TOKENS && lost > kept / 2 {
            let from_saved = lost.min(saved);
            if saved > 0 {
                rebuilt_save = save_usd * from_saved as f64 / saved as f64;
            }
            if ordinary > 0 {
                rebuilt_ordinary =
                    ordinary_usd * (lost - from_saved).min(ordinary) as f64 / ordinary as f64;
            }
            let rebuilt = rebuilt_save + rebuilt_ordinary;
            if let Some(previous) = previous {
                let cause = cause(
                    &mut bill.rebuilds,
                    &timeline.compactions,
                    previous,
                    reply,
                    lasted,
                );
                cause.count += 1;
                cause.usd += rebuilt;
            }
            usd.cache_rebuilt += rebuilt;
        }
        let output_usd = fast * share(output, price.output);
        let read_usd = fast * share(read, price.read);
        let total = save_usd + ordinary_usd + output_usd + read_usd;
        usd.cache_saved += save_usd - rebuilt_save;
        usd.uncached_input += ordinary_usd - rebuilt_ordinary;
        usd.output += output_usd;
        usd.cache_read += read_usd;
        usd.total += total;
        let date = point.at.get(..10).unwrap_or_default();
        let day = days.entry(date).or_insert_with(|| Day {
            day: date.to_owned(),
            replies: 0,
            usd: 0.0,
        });
        day.replies += 1;
        day.usd += total;
        if point.agent {
            bill.subagents_usd += total;
        } else {
            if input > bill.long.over_tokens {
                bill.long.replies += 1;
                bill.long.usd += total;
            }
            let new = sessions.insert(&point.session);
            if let Some((_, size)) = start.filter(|(session, _)| *session == point.session) {
                if new {
                    starts.push(size);
                }
                if !point.start {
                    reread += fast * share(size.min(read), price.read);
                }
            }
        }
        bill.replies += 1;
        if bill.from.as_ref().is_none_or(|from| point.at < *from) {
            bill.from = Some(point.at.clone());
        }
        if bill.to.as_ref().is_none_or(|to| point.at > *to) {
            bill.to = Some(point.at.clone());
        }
    }
    bill.days = days.into_values().collect();
    bill.sessions = sessions.len();
    starts.sort_unstable();
    let middle = starts.len() / 2;
    bill.start = starts.get(middle).map(|upper| Start {
        sessions: starts.len(),
        median_tokens: if starts.len() % 2 == 0 {
            starts[middle - 1].midpoint(*upper)
        } else {
            *upper
        },
        reread_usd: reread,
    });
    bill.usd = (bill.replies > 0).then_some(usd);
    bill
}
fn shown(at: &str, since: Option<OffsetDateTime>) -> bool {
    since.is_none_or(|since| minute(at).is_some_and(|at| at >= since))
}
/// Whether a reply's size is closer to the conversation after the compaction than before it.
/// An unrecorded size afterwards counts as small. `None` without the size before, or for another
/// session.
fn follows(compaction: &transcripts::Compaction, reply: &TimelinePoint) -> Option<bool> {
    let size = reply.counts.input?;
    (compaction.session == reply.point.session)
        .then_some(size.abs_diff(compaction.after.unwrap_or(0)) < size.abs_diff(compaction.before?))
}
fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}
/// Minutes that what a reply saved stays in the cache.
fn lifetime(reply: &TimelinePoint) -> i64 {
    let saved = reply.counts.write.unwrap_or(0);
    if reply.point.hour.is_some_and(|hour| hour > saved / 2) {
        60
    } else if reply
        .point
        .model
        .as_ref()
        .is_some_and(|m| m.starts_with("gpt-"))
    {
        30
    } else {
        5
    }
}
/// The likely cause of a rebuild, checked from the most to the least certain.
fn cause<'a>(
    rebuilds: &'a mut Rebuilds,
    compactions: &[transcripts::Compaction],
    previous: &TimelinePoint,
    reply: &TimelinePoint,
    lasts: i64,
) -> &'a mut Rebuild {
    let (before, now) = (&previous.point, &reply.point);
    let shrank = reply.counts.input < previous.counts.input;
    let pause = minute(&now.at)
        .zip(minute(&before.at))
        .map_or(0, |(now, before)| (now - before).whole_minutes());
    // Within a minute, the sizes show which side of the compaction a reply is on.
    if compactions.iter().any(|c| {
        c.session == now.session
            && (c.at > before.at || c.at == before.at && !follows(c, previous).unwrap_or(!shrank))
            && (c.at < now.at || c.at == now.at && follows(c, reply).unwrap_or(shrank))
    }) {
        &mut rebuilds.compaction
    } else if before.model != now.model {
        &mut rebuilds.model_change
    } else if pause >= lasts {
        &mut rebuilds.pause
    } else {
        &mut rebuilds.other
    }
}

/// Reads stored counts only; never opens a transcript.
pub fn load(
    paths: &KedvioPaths,
    client: Option<Client>,
    since: Option<OffsetDateTime>,
) -> Result<Bill, KedvioError> {
    let clients = client.map_or_else(|| vec![Client::Claude, Client::Codex], |c| vec![c]);
    let clients = clients
        .into_iter()
        .map(|client| {
            let timeline =
                transcripts::timeline_for(paths, client).map_err(KedvioError::Transcript)?;
            let report = transcripts::status_read_only_for(paths, client)
                .map_err(KedvioError::Transcript)?;
            let mut bill = price(client, timeline, since);
            bill.unread_files = report.coverage.backlog;
            if report.consent_at.is_none() {
                bill.status = "not_enabled";
            }
            Ok(bill)
        })
        .collect::<Result<_, KedvioError>>()?;
    Ok(Bill {
        schema: 1,
        kind: "list_price_estimate",
        prices_checked: prices::CHECKED,
        clients,
    })
}

impl Bill {
    /// The report for people.
    pub fn render_text(&self) -> String {
        let mut out = format!(
            "Where the money went: an estimate at list prices of {}.\n\
             It isn't your invoice, and a subscription doesn't charge per token.\n",
            self.prices_checked
        );
        for client in &self.clients {
            out.push_str(&client.render_text());
        }
        out
    }
}
impl ClientBill {
    fn render_text(&self) -> String {
        let (name, flag, root) = match self.client {
            Client::Claude => ("Claude Code", "claude", "~/.claude/projects"),
            Client::Codex => ("Codex", "codex", "~/.codex/sessions"),
        };
        let mut out = format!("\n{name}\n");
        if self.status == "not_enabled" {
            out.push_str(&format!(
                "  Kedvio hasn't been allowed to read its token counts. To allow it:\n  \
                 kedvio metrics transcripts --client {flag} enable --root {root} --history existing\n"
            ));
            return out;
        }
        let Some(usd) = &self.usd else {
            out.push_str("  No replies to price.\n");
            self.render_gaps(&mut out);
            return out;
        };
        let day = |at: &Option<String>| at.as_deref().and_then(|t| t.get(..10)).map(str::to_string);
        out.push_str(&format!(
            "  ${:.2} for {} replies in {} session{}, {} to {} (UTC)\n\n",
            usd.total,
            format_number(self.replies as u64),
            format_number(self.sessions as u64),
            plural(self.sessions),
            day(&self.from).unwrap_or_default(),
            day(&self.to).unwrap_or_default()
        ));
        for (label, part) in [
            ("Re-reading the conversation", usd.cache_read),
            ("Saving new content to the cache", usd.cache_saved),
            ("Rebuilding the cache", usd.cache_rebuilt),
            ("Writing replies", usd.output),
            ("Input outside the cache", usd.uncached_input),
        ] {
            let percent = if usd.total > 0.0 {
                part * 100.0 / usd.total
            } else {
                0.0
            };
            out.push_str(&format!("  {label:<33}{percent:>4.0}%  ${part:.2}\n"));
        }
        out.push('\n');
        if self.long.replies > 0 {
            out.push_str(&format!(
                "  Replies with more than {} tokens of conversation: {}, ${:.2}\n",
                format_number(self.long.over_tokens),
                self.long.replies,
                self.long.usd
            ));
        }
        for (label, cause) in [
            ("after a long pause", &self.rebuilds.pause),
            ("after compacting", &self.rebuilds.compaction),
            ("after changing model", &self.rebuilds.model_change),
            ("for another reason", &self.rebuilds.other),
        ] {
            if cause.count > 0 {
                out.push_str(&format!(
                    "  Cache rebuilt {label}: {} time{}, ${:.2}\n",
                    cause.count,
                    plural(cause.count),
                    cause.usd
                ));
            }
        }
        if let Some(start) = &self.start {
            out.push_str(&format!(
                "  Sessions start with about {} tokens (middle of {}). Re-reading that start cost ${:.2}.\n",
                format_number(start.median_tokens),
                start.sessions,
                start.reread_usd
            ));
        }
        if self.subagents_usd > 0.0 {
            out.push_str(&format!("  Subagents: ${:.2}\n", self.subagents_usd));
        }
        self.render_gaps(&mut out);
        out
    }
    fn render_gaps(&self, out: &mut String) {
        let flag = match self.client {
            Client::Claude => "claude",
            Client::Codex => "codex",
        };
        if self.unread_files > 0 {
            out.push_str(&format!(
                "  {} transcript files aren't read yet, so the real cost is higher. To read them, run `kedvio metrics transcripts --client {flag} refresh --all` with your --root.\n",
                self.unread_files
            ));
        }
        for (model, count) in &self.unpriced {
            out.push_str(&format!(
                "  Left out: {count} replies from {model}, which has no price here.\n"
            ));
        }
        if self.incomplete > 0 {
            out.push_str(&format!(
                "  Left out: {} replies with missing token counts.\n",
                self.incomplete
            ));
        }
        if self.unknown_cache_time > 0 {
            out.push_str(&format!(
                "  {} replies don't say how long their cache lasts. The lower price is used, so the real cost may be higher.\n",
                self.unknown_cache_time
            ));
        }
        if self.unknown_cache_saves > 0 {
            out.push_str(&format!(
                "  {} replies don't say what they saved to the cache, so the real cost may be higher.\n",
                self.unknown_cache_saves
            ));
        }
        if let Some(before) = &self.retired_before {
            out.push_str(&format!(
                "  Replies before {} may be missing: Kedvio keeps details for the newest ones only.\n",
                before.get(..10).unwrap_or(before)
            ));
        }
    }
}
/// Prints the bill check.
pub fn run(
    paths: &KedvioPaths,
    client: Option<Client>,
    since: Option<&str>,
    json: bool,
) -> Result<(), KedvioError> {
    let since = since.map(super::metrics::cutoff).transpose()?;
    let bill = load(paths, client, since)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&bill)?);
    } else {
        print!("{}", bill.render_text());
    }
    Ok(())
}
