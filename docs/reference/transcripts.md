# Native Codex transcript counts

Kedvio can read explicitly selected local JSONL logs and retain content-free usage counts. This implementation recognizes the native Codex `0.160.0` envelope qualified in the [provider evidence](../plans/v0.4/telemetry-evidence.md). Installed-client acceptance remains pending. Claude logs, cumulative-counter fallback, pricing, dashboard integration and MCP are separate work.

## Explicit consent and use

Ordinary `kedvio metrics enable` does not enable transcript reads. No source directory is selected automatically. Supply the root yourself; enabling displays it. The root's keyed digest is retained instead of its path, so refresh requires the same explicit root again.

```sh
kedvio metrics transcripts enable --root /approved/codex/sessions --history existing
kedvio metrics transcripts refresh --root /approved/codex/sessions --json
kedvio metrics transcripts status --json
kedvio metrics transcripts disable
kedvio metrics transcripts reset --yes
```

Choose `--history existing` to include existing supported records, or `--history new` to baseline the selected tree. New-history consent reads bounded existing files to exclude their response identities and committed bytes. Copies/rotation of that baseline do not re-import it. Subsequently discovered records need valid outer RFC 3339 timestamps at or after consent; missing/invalid timestamps are rejected in this mode. These are recorded timestamps, not proof of trustworthy wall clocks.

Re-enabling the same root and history choice preserves checkpoints and counts, including unread backlog from the disabled interval. Changing either requires explicit reset. Disable and status read only private aggregate state. Reset requires confirmation and deletes only transcript-derived state; it never touches ordinary metrics, RTK statistics or source logs. A corrupt snapshot can be explicitly reset without parsing it.

## Counts and coverage

Only `token_usage_record.payload.usage` contributes. Response IDs deduplicate copies and retries across files; contradictory repeats permanently exclude that identity. Turn/thread summaries overlap and are never summed. Input already includes cached input. Reasoning is a subtotal of output. Missing cache counters remain JSON `null`, distinct from zero. With no accepted records, counts are unavailable rather than zero.

JSON exposes aggregate counts, accepted/conflicting response counts, a separate covered-input/cache-read denominator, consent/refresh timestamps and last-refresh coverage. It never exports the identity key, path/checkpoint hashes, raw IDs or source content. Consent and refresh timestamps describe collection activity, not the timestamps of all historical requests. Model attribution and historical interval filters are not available in this slice.

Coverage is always **best-effort observed records**. Completing a scan does not prove complete provider usage, cache hits, billing or savings caused by Kedvio. Sources must begin with pinned session metadata; unsupported versions remain unsupported. Metadata cannot establish which executable later resumed a file. No installed-version or universal Codex compatibility claim is made.

The coverage counters describe the latest refresh: rejected records, unsupported sources, oversized work, partial tails, uncertain rewrites, skipped non-regular entries and sources not visited in that invocation. Backlog is unvisited-source count for that invocation, including previously scanned files; it is not a count of unread events. Earlier gaps are not silently turned into a completeness claim because completeness is never asserted.

## Bounds and recovery

| Resource                     | Limit / behavior                                                                                                                  |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Discovered entries           | 4,096 per invocation, depth 16; capacity exhaustion preserves prior snapshot                                                      |
| Known sources                | 2,048; checkpoints are never silently evicted                                                                                     |
| Sources processed            | Four per refresh, rotating over sorted relative paths; eventual visitation assumes a stable tree                                  |
| Source size / physical reads | 16 MiB per file, at most 64 MiB per refresh or new-history baseline; larger files are skipped by refresh, and cannot be baselined |
| Complete records             | At most 20,000 per selected file; overflow fails without committing partial totals                                                |
| JSON record                  | 1 MiB including LF/CRLF; oversized complete lines are skipped through LF                                                          |
| JSON nesting                 | 64 containers, including ignored fields; duplicate keys are rejected                                                              |
| Identities                   | 10,000 total accepted/conflicting/excluded identities; never evicted to make room                                                 |
| Snapshot                     | Version 1, at most 4 MiB; private owned directory/files, no shared temporary fallback                                             |

The reader revalidates the entire committed prefix before interpreting appended complete records. This costs a bounded full-file read on each visit and avoids assuming that an inode or unchanged length proves immutable history. Truncation or prefix changes quarantine the source while preserving earlier observed counts. Partial tails remain uncommitted; a pre-consent partial tail is discarded through its next LF. Arbitrary concurrent rewrites cannot provide exactly-once accounting; observable changes during a read abort the transaction.

Source access and state writes use directory descriptors and reject symlink components; root-owned platform aliases such as macOS `/var` are resolved explicitly. State files also reject hard links, foreign ownership and non-private permissions. One writer lock covers consent, checkpoints, keyed identity exclusions and counts. Busy writers return a retryable error. Source/capacity/validation failures preserve the prior snapshot.

Successful replacement writes a private temporary snapshot, syncs it, renames it within the anchored directory and syncs the directory. Pre-replacement failures leave the destination untouched and remove the temporary file. A post-replacement durability error reports uncertainty; every subsequent command reloads actual state under the lock before making changes. This is not a power-loss guarantee for the filesystem or the upstream producer. Unknown/corrupt schema or missing/invalid identity key preserves state and requires explicit recovery/reset.

Implementation tests use invented temporary logs only. They cover replay/copies/conflicts, new-history copy exclusion, partial tails, invalid/deep/duplicate JSON, unsupported versions, source rewrites, bounds, concurrent writers, private-state failures and injected replacement boundaries. No private session or real client configuration is needed to run them.
