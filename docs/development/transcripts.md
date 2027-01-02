# Transcript accounting rules

The exact rules and limits behind `kedvio metrics transcripts`. The [user page](../content/agents/transcripts.md) is the short version.

Claude Code and Codex save each conversation in a file on your Mac. With your permission, Kedvio reads the token counts in those files and keeps the counts, not the conversation. OpenCode isn't supported.

This page has the exact rules. Any client version is accepted as long as its records pass the same checks. These counts are what the agent wrote down; they haven't been compared with a provider's bill.

## Turn it on

`kedvio metrics enable` doesn't turn this on. You name the folder yourself, usually `~/.codex/sessions` or `~/.claude/projects`, and allow each agent separately. `enable` shows the folder it will read. These commands keep a keyed digest of the folder's path, not the path itself, so `refresh` needs the same `--root` again. If you allow it in the Mac app instead, Kedvio also saves the path, in `management/installations/`, so that the app can refresh by itself.

```sh
kedvio metrics transcripts enable --root ~/.codex/sessions --history existing
kedvio metrics transcripts refresh --root ~/.codex/sessions --json
kedvio metrics transcripts status --json
kedvio metrics transcripts timeline --since 2026-12-01T00:00:00Z --json
kedvio metrics transcripts disable
kedvio metrics transcripts reset --yes

# Claude Code has its own permission and counts. Without --client, commands use Codex.
kedvio metrics transcripts --client claude enable --root ~/.claude/projects --history existing
kedvio metrics transcripts --client claude refresh --root ~/.claude/projects --json
```

Choose `--history existing` to include existing supported records, or `--history new` to baseline the selected tree. New-history consent reads bounded existing files to exclude their response identities and committed bytes. Copies/rotation of that baseline do not re-import it. Subsequently discovered records need valid outer RFC 3339 timestamps at or after consent; missing/invalid timestamps are rejected in this mode. These are recorded timestamps, not proof of trustworthy wall clocks.

Re-enabling the same root and history choice preserves checkpoints and counts, including unread backlog from the disabled interval. Changing either requires explicit reset. Disable and status read only private aggregate state. Reset requires confirmation and deletes only transcript-derived state; it never touches ordinary metrics, RTK statistics or source logs. A corrupt snapshot can be explicitly reset without parsing it.

## Counts and coverage

For Codex, only `token_usage_record.payload.usage` contributes. Response IDs deduplicate copies and retries across files; contradictory repeats permanently exclude that identity. Original input counters are retained privately for comparison, so unknown normalized totals cannot hide contradictory source values. Turn/thread summaries overlap and are never summed. Codex input already includes cached input. Claude uses the disjoint sum of `input_tokens`, `cache_read_input_tokens` and `cache_creation_input_tokens`; missing parts make total input unknown. Final assistant message IDs deduplicate content blocks. Provisional records without a recognized stop reason are rejected instead of being counted as final usage. Reasoning is a subtotal of output. Missing cache counters remain JSON `null`, distinct from zero. With no accepted records, counts are unavailable rather than zero.

JSON exposes aggregate counts, accepted/conflicting response counts, a separate covered-input/cache-read denominator, consent/refresh timestamps and last-refresh coverage. It never exports the identity key, path/checkpoint hashes, raw IDs or source content. Consent and refresh timestamps describe collection activity, not the timestamps of all historical requests. Status does not filter by time; the timeline does.

## Timeline

Each accepted response also keeps one content-free timeline point:

- the UTC minute it was observed, truncated from the record's timestamp;
- a 16-character keyed digest of its source file, standing in for the session, derived separately from the checkpoint key. Responses of one file share it; it cannot be linked to the file, its path or the client's session ID;
- the model label, when the record names one (Claude Code on each response, Codex from the latest turn context in the same file). Only known families are kept by name (`claude-`, `gpt-`, `codex-`, `o1`/`o3`/`o4`, `gemini-`), after any provider prefix and without a `:` version suffix; any other name, which could be a deployment, a local model or an account-scoped identifier, is stored as `other`;
- the context window, when the client reports it (Codex `token_count` events);
- whether a subagent produced it (Claude Code `isSidechain`);
- how many of its cache-write tokens were saved for an hour (Claude Code `cache_creation.ephemeral_1h_input_tokens`; left out when missing or larger than the write itself);
- whether it ran in fast mode (Claude Code `speed`);
- whether it was the first timed response read from its file.

Compactions keep the same minute and session digest, plus the context size before and after and whether they were automatic when the client reports them (Claude Code `compact_boundary`; Codex `compacted` records carry only the time). Each compaction is kept once by the client's own identity for it (Claude Code `uuid`; Codex `window_id` with the record's time, since forked threads share a window ID), so history copied into another file is not counted twice; without one, its position in the file is used. At most 2,000 compactions are kept, oldest dropped first after each refresh. Context and compaction records of an unexpected shape are ignored rather than rejected, since they never change counts. Under `--history new`, compactions before consent are left out like responses.

`kedvio metrics transcripts timeline [--since <RFC 3339>] [--json]` reads private state only, never sources, and prints the points (with their counts) and compactions oldest first; conflicting responses are left out. Times are kept to the minute, so `--since` is rounded down to its minute.

The timeline starts when this version first refreshes: responses already behind a checkpoint keep their counts but get no point. To include them, reset and enable again with `--history existing`. State is written as schema 2; earlier Kedvio versions reject it and need a transcript reset after a downgrade. Versions up to 0.5.12 also reject points with the last three fields above. Points written by those versions don't have the fields, and a refresh doesn't add them. The timeline shows when you worked and how long sessions ran; it never holds prompts, responses, paths or identities. Reset deletes it with the rest of the transcript state.

Coverage is always **best-effort observed records**. Completing a scan does not prove complete provider usage, cache hits, billing or savings caused by Kedvio. Codex sources must begin with session metadata naming a well-formed version; Claude assistant records must carry one. Malformed version strings remain unsupported. Codex metadata cannot establish which executable later resumed a file. Local acceptance covers installed client versions and generated transcript envelopes, not universal client/provider compatibility.

## Bill check

`kedvio bill [--client] [--since] [--json]` prices the timeline in `src/commands/bill.rs`, and never opens a transcript. Prices are in `src/commands/bill/prices.rs`, with the day they were last checked; compare them with both providers' pages before each release. A model that isn't listed is left out and counted under `unpriced`, never given a neighbour's price.

- Cache writes cost 2 times the input price when saved for an hour and 1.25 times otherwise. Older GPT models have no price for writes, so theirs count as ordinary input. Codex doesn't say which, so its writes use the 30-minute price, 1.25 times.
- Fast mode doubles every price. Codex doesn't record its faster tiers, so those replies are priced as standard.
- Prompts above 272,000 tokens (GPT models with a published long-prompt price) or 100,000 tokens (Claude Haiku 5.5) use the long-prompt price for the whole request.
- After `--since`, each client’s JSON `days` lists the UTC `day`, priced `replies` and `usd`, oldest first, skipping empty days. This includes subagents and adds up to `usd.total`.
- `long` counts priced main replies whose whole prompt exceeds `over_tokens` (200,000), including cache reads and writes. Its `usd` is the full cost of those replies, already in the total. The text line appears only when `replies` is positive.
- A reply counts as a cache rebuild when more than 5,000 tokens, and more than half, of what the previous reply left in the cache weren't read back. Subagents are priced but not checked for rebuilds.
- A rebuild's cause is the first that fits: a compaction in between, another model, a pause at least as long as the cache lasts, otherwise `other`.

## Format changes

Each refresh tallies transcript records by the client version that wrote them: records read, records rejected, records read without cache token counts, and the newest UTC day one of its records was written. A record is one line, so for Claude Code, which writes a line per content block and copies lines when a session resumes, these run higher than accepted responses. Codex names its version once per session file; Claude Code names it on each record. A record is tallied once it is kept, so a record read again after a refresh stops at the identity cap is not counted twice, and under `--history new` records from before consent are left out. Response parts still streaming (no stop reason yet) are reported in coverage but are not format failures. The tallies keep only version strings, counts and days, for at most 32 versions: a new version replaces the one seen least recently. They appear as `versions` in `status --json`, and `reset` deletes them with the rest of the transcript state.

While reading is enabled, `kedvio doctor` adds an advisory for a version seen in the last 14 days when, after at least 20 of its records:

- 10% or more of them were rejected, which suggests that version writes a different format; or
- none of its records carry cache counts although another version's do, which suggests a renamed field is quietly dropping a value.

A version Kedvio has not seen before is not, by itself, a reason for a warning, and an advisory clears once that version is no longer in use. Claude Code writes a local API error as an assistant record with model `<synthetic>` and zero usage; these are skipped rather than counted as responses.

The coverage counters describe the latest refresh: rejected records, unsupported sources, oversized records, partial tails, uncertain rewrites and skipped non-regular entries. Backlog counts discovered sources that still hold unread data after that refresh: never visited, grown since their last visit, or only partly read. An unfinished last record or an unsupported source is not counted until it grows. Refreshing until backlog is 0 reads everything present at that time; it is not a count of unread events. Earlier gaps are not silently turned into a completeness claim because completeness is never asserted.

## Limits and recovery

| Resource                     | Limit / behavior                                                                                                                                                                                                                                                                                                        |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Discovered entries           | 65,536 per invocation, depth 16; capacity exhaustion preserves prior snapshot                                                                                                                                                                                                                                           |
| Known sources                | 2,048; checkpoints are never silently evicted                                                                                                                                                                                                                                                                           |
| Sources processed            | Four per refresh: those with unread data first, oldest response leading, then the rest in turn                                                                                                                                                                                                                          |
| Source size / physical reads | 4 GiB per file; larger files are skipped as oversized. Each visit re-checks the part already read and then reads at most 16 MiB, or as much as it re-checked if that is more, ending on a record boundary. Longer sources continue on later visits. New-history baseline still reads at most 64 MiB and 16 MiB per file |
| Complete records             | 20,000 per 16 MiB a visit may read; the rest is read on later visits. A record still unfinished at the end of a visit's budget is counted as oversized and skipped through its newline                                                                                                                                  |
| JSON record                  | 1 MiB including LF/CRLF; oversized complete lines are skipped through LF                                                                                                                                                                                                                                                |
| JSON nesting                 | 64 containers, including ignored fields; duplicate keys are rejected                                                                                                                                                                                                                                                    |
| Identities                   | 25,000 accepted, conflicting, excluded and reset identities. Past 20,000, the oldest timed responses are folded into the totals; see below. At the cap, refresh saves its progress and reports `coverage.capacity`                                                                                                      |
| Snapshot                     | Version 2 (reads 1), at most 16 MiB; private owned directory/files, no shared temporary fallback. Kedvio 0.4.7 and earlier reject checkpoints written by this version: after a downgrade, reset transcript state                                                                                                        |

The reader revalidates the entire committed prefix before interpreting appended complete records. The prefix is hashed as it streams, so memory stays bounded, but each visit still reads the committed part of the file; this avoids assuming that an inode or unchanged length proves immutable history. Truncation or prefix changes quarantine the source while preserving earlier observed counts. Partial tails remain uncommitted; a pre-consent partial tail is discarded through its next LF. Each visit reads only the bytes present when it starts; later appends wait for the next visit. Arbitrary concurrent rewrites cannot provide exactly-once accounting: a rewrite of bytes already read is detected on the next visit and quarantines the source.

Source access and state writes use directory descriptors and reject symlink components; root-owned platform aliases such as macOS `/var` are resolved explicitly. State files also reject hard links, foreign ownership and non-private permissions. Each client has independent consent, state and a writer lock (`transcripts/` for Codex, `transcripts-claude/` for Claude). One writer lock covers its consent, checkpoints, keyed identity exclusions and counts. Busy writers return a retryable error. Source/capacity/validation failures preserve the prior snapshot.

Successful replacement writes a private temporary snapshot, syncs it, renames it within the anchored directory and syncs the directory. Pre-replacement failures leave the destination untouched and remove the temporary file. A post-replacement durability error reports uncertainty; every subsequent command reloads actual state under the lock before making changes. This is not a power-loss guarantee for the filesystem or the upstream producer. Unknown/corrupt schema or missing/invalid identity key preserves state and requires explicit recovery/reset.

### Retired responses

Totals keep every response read. Each response's own entry, which deduplicates copies and supplies the timeline, is kept only for the newest. After a refresh that leaves more than 20,000 identities, the oldest timed responses are folded into a running total, whole minutes at a time, down to 15,000 identities, and their entries removed. Folding in batches keeps the number of separate spans low. The folded time span is recorded; the report shows `retired_before`, the end of the latest span. At most 64 separate spans are kept; past that, the gap between the oldest two is folded as well.

Folding avoids unread data:

- Each source remembers the latest response time it has read. Records appended to it are assumed to be no more than an hour older.
- A source that has never been read is probed for its first timed response, up to 4 MiB.
- Folding stops an hour before the earliest such time. If a source's first time can't be found, nothing is folded.
- Sources that are marked uncertain, too large, or in an unsupported format don't count as unread. If a later Kedvio version reads them, their records inside a folded span are skipped.
- The probe runs only when folding is due.

At the cap:

- Refresh stops before the response that would pass 25,000 identities, saves what it read and sets `coverage.capacity`. The next refresh continues from there.
- If folding below unread data can't bring identities back to 20,000, the oldest held responses are folded anyway. Unread responses inside that span are later skipped; older and newer ones still count.
- Under `--history new`, identities from the consent baseline are dropped first. Consent time already keeps those responses out.
- Untimed responses can't be folded. If they fill the cap, refresh keeps returning with `coverage.capacity` and a backlog until transcript state is deleted with `reset`. Resetting counts keeps untimed identities, so it doesn't free them.

After folding:

- `accepted`, `conflicts`, `counts` and `covered_*` include folded responses.
- `timeline` has no points inside a folded span. Points before `retired_before` can come from history read after the fold.
- A response timed inside a folded span that is read later is skipped and counted in `coverage.retired`. This keeps copies of folded responses, such as forked sessions, from being counted twice. A copy written with a new timestamp has no entry to match and is counted again.
- A response whose records continue past the end of a span stays held, and its point moves to its latest record. A copy's earlier records are skipped by time, and its later records match the held entry.
- Times more than a day in the future don't move folding limits and are never folded.

Resetting counts drops every timed response up to the minute after the newest one (or after now, if that is earlier) and keeps that span, so copies are still skipped without using up room. The dropped responses are not added to the totals. `retired_before` then marks the end of that span. Unread history from before it is skipped too. Kedvio 0.4.8 and earlier reject state with folded totals or more than 10,000 identities: after a downgrade, reset transcript state.

## Cache reports

```bash
kedvio savings --cache --json
kedvio savings --cache --client claude
kedvio savings --cache --client codex --cache-root ~/.codex/sessions --json
```

Cache reporting stays separate from the ordinary compression savings report. Without `--cache-root` it reads private aggregate snapshots only. An explicit root and client request one bounded refresh, only while that client's consent remains enabled. Failed refreshes expose their error and retain the last available aggregate. Disabled consent permits snapshot inspection but never source reads.

Each client has its own counts, adapter, consent state, conflicts, last-scan coverage, backlog and refresh status. Cache-read share divides known reads by their corresponding known input. Partial denominators are labeled; zero reads with positive known input is 0%, while zero or missing input leaves the share unavailable. This is observed token share, not a request hit rate, invoice total or savings caused by Kedvio. Client totals are never combined.

Cache reports cover everything read so far. They don't split use by date or model; for that, use `transcripts timeline`. Consent and refresh timestamps describe collection only. Cache reports reject time/source/tool/category filters, RTK inclusion and compression pricing instead of silently ignoring them. Ordinary `savings` output and options keep their existing behavior.

### Explicit offline pricing

```bash
kedvio savings --cache --client claude --cache-pricing /approved/pricing.json --json
```

A profile applies to **all observations for that selected client**. Kedvio doesn't check them against the models or cache lifetimes that were used. Never use a single-model profile for mixed-model observations unless that approximation is intentional. Profiles are not downloaded. Example assumptions, **not current provider prices**:

```json
{
  "provider": "example-provider",
  "model": "explicitly-assumed-model",
  "currency": "USD",
  "effective_date": "2026-10-22",
  "scope": "all_selected_observations",
  "ordinary_input_usd_per_million": "3",
  "cache_read_usd_per_million": "0.3",
  "cache_write_usd_per_million": "3.75",
  "cache_write_assumption": "All writes use the assumed 5-minute TTL and standard tier",
  "assume_missing_cache_writes_zero": false
}
```

Rates are nonnegative decimal strings with at most 12 integer and 6 fractional digits; scientific notation and floating-point JSON numbers are rejected. Files must be regular, at most 16 KiB, and the final path must not be a symlink. Unknown/duplicate fields, invalid dates, missing assumptions or unsupported currencies are rejected before any requested refresh.

Estimates compare all input at the ordinary rate with ordinary/read/write input at their respective rates. Checked fixed-point arithmetic emits exact decimal USD strings with 12 fractional digits, including negative net estimates. Output costs are outside this comparison. Missing input/read/write counts leave money unavailable. When Codex does not report write counts, setting `assume_missing_cache_writes_zero` to `true` is an explicit user assumption, preserved in text and JSON, and never changes the observed counts. No profile means no dollar estimate. Estimates remain separate from compression savings and do not claim invoice savings or savings caused by Kedvio.

### Dashboard snapshots

`kedvio dashboard` (or `kedvio savings --watch`) shows separate Codex and Claude prompt-cache gauges alongside compression metrics. The gauges read private aggregate snapshots only, never source logs on repaint. Refresh explicitly through transcript controls or `savings --cache --client ... --cache-root ...`. Disabled consent retains prior observations and displays its state. Unavailable/partial denominators, last-scan coverage flags, conflicts and backlog remain visible; the detailed cache report provides each coverage category and collection timestamp. Cache dollar estimates are unavailable in the dashboard; explicit pricing belongs to `savings --cache --cache-pricing`. Dashboard reset affects compression metrics and leaves independently controlled transcript snapshots intact.
