# Mac companion scope and metrics review

This review establishes the existing CLI's safe input boundary for the companion. The user subsequently approved [the written design](mac-companion-design.md) and [execution plan](mac-companion-implementation.md), including workspace packing, after [the 14-repository comparison](../../evaluations/mac-companion/competitive-review.md). The optional app is implemented as a candidate; [native acceptance](../../evaluations/mac-companion/native-acceptance.md) distinguishes passed service checks from exercised graphical flows and outstanding native qualification. Earlier packaged-CLI evidence remains in [the readiness record](../../release/mac-app-readiness.md).

## Purpose and proposed boundary

The proposed first app is an optional Swift/SwiftUI menu-bar view of local Kedvio reports, with an explicit action to open the terminal dashboard. It runs only while the user keeps the app open. It does not install a daemon, proxy, launch agent, background MCP server or login item. Linux and additional native IDE qualification are independent work, not prerequisites for this Mac companion.

Keep the CLI as the authority for state validation, privacy, consent and arithmetic. A native app reading raw JSONL looks simpler, but would duplicate migrations and corrupt/partial-record handling, and ordinary metrics do not contain prompt-cache observations. Reading private transcript snapshots would also expose operational keys and checkpoints that are deliberately excluded from reports.

The recommendation is a short-lived CLI report process, using a user-selected absolute executable and explicit Kedvio root when configured. No shell interpolation, inherited provider credentials, hidden ingestion or automatic package updates. Executable selection and compatibility errors must be visible to the user. This is a proposed boundary for design review, not a new implemented app API.

## Existing inputs and compatibility

| Input                                                        | Current contract                                                                                                                                                        | Companion interpretation                                                                                                                                                                 |
| ------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kedvio --version`                                           | Candidate and published 0.3.2 have different feature sets despite sharing a development version.                                                                        | A version string alone cannot establish compatibility. Qualify report capabilities/schema as well; record the exact executable in acceptance.                                            |
| `kedvio savings --json`                                      | Ordinary aggregate report, currently without an explicit export schema. `ledger_status` distinguishes missing, empty, available, corrupt, incompatible and unavailable. | Treat as a qualified legacy shape, validate required fields/types, and preserve nulls. Do not infer a universal versioned API. A versioned replacement requires its own contract change. |
| `kedvio savings --cache --json`                              | Export schema 1, metric `covered_cache_read_input_token_share`, separate Codex/Claude entries.                                                                          | Require the known schema/metric and client identities. Preserve per-client status, coverage and nulls; never add clients together.                                                       |
| `kedvio metrics transcripts --client <client> status --json` | Schema 1 counts and consent for the selected client; source logs are not opened.                                                                                        | Available for client-specific inspection. Status is ingestion consent, not a live client process or current session.                                                                     |

Ordinary report reads now use a bounded writer lock and a non-migrating ledger snapshot. They leave ledger contents and legacy files untouched; acquiring a report can create a lock file. Existing write-side ledger migration remains supported. Cache reporting without `--cache-root` reads aggregate snapshots only and never refreshes transcript sources. Do not pass `--include-rtk`, `--cache-root` or a pricing file during passive refresh.

The actual macOS default root is `~/Library/Application Support/Kedvio`, resolved by `KedvioPaths`; `KEDVIO_ROOT` overrides it. `metrics.jsonl` is under that root, not a fixed Linux-style path. Paths to transcript state remain CLI implementation details. Filesystem notifications may later trigger a refresh, but must not become a second parser or an assumption that every write emits a usable notification.

## Meaning of displayed values

| Observation                                           | Honest label or behavior                                                                                                                                                                                                                           |
| ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `measured_input_tokens` / `measured_output_tokens`    | Reported token counts only when present. They are not a current context-window size or remaining quota.                                                                                                                                            |
| `estimated_tokens_saved`, ratio and estimated dollars | CLI estimates under the displayed assumptions. Never turn them into measured savings, invoice savings or a proof of causal Kedvio impact. `bytes_saved` remains unavailable where the CLI has no validated comparable producer.                    |
| Cache-read share                                      | Covered cache-read input token share, including `partial_denominator` and coverage. Not request hit rate, KV memory utilization or hardware telemetry. A null denominator is unavailable; known zero reads with known positive input is 0%.        |
| Cache prices and intervals                            | No dollar number without an explicit user pricing profile. Preserve signed estimates and their assumptions if pricing is added later. Source event times/model attribution are not available; consent and refresh timestamps are collection times. |
| Client name / enabled state                           | A client represented in stored observations or ingestion consent. Never “active client” or “live session” without a separate approved and tested liveness source.                                                                                  |
| Refresh failure                                       | Unavailable or visibly stale last-good data with its last successful collection time. Never silently replace it with zeros or imply it is current.                                                                                                 |

Ordinary metrics consent and transcript consent are independent. Opening the app must not enable either. Disabled transcript ingestion can retain historical aggregate counts; disabled does not mean zero or deletion. Default app refresh must not discover private client directories. A manual ingestion/settings flow, if chosen after comparison, requires its own explicit user action and tests.

## Required app implementation tests

The [packaged-binary harness](../../../tools/mcp-acceptance/run.py) exercises the CLI side with invented state: legacy preservation, missing/empty/corrupt/future schemas, unknown/zero/partial counts, independent consent, unavailable snapshots and source-free reporting. It does not test a Swift consumer.

Before calling an app implementation stable, test its decoder against those exports plus unknown schemas/statuses, absent or wrongly typed required fields, large `u64` counts, non-finite percentages, negative decimal estimates and additional optional fields. Incompatible inputs must produce a visible compatibility state rather than plausible zeros. The ordinary legacy export needs an explicit compatibility adapter; the cache export needs schema checks.

Test process failures, missing executables, timeout/output caps, cancellation and replacement of an in-flight refresh, and quitting with no owned child left. Set and measure bounds on this Mac before accepting them. Snapshot the last good data separately from refresh status. Test consent-off and deleted-source cases without opening real transcripts.

Native acceptance must cover installation into disposable state, menu/popup behavior, keyboard and VoiceOver access, reduced motion, light/dark appearance, sleep/wake, stale-data display and dashboard launch with the same executable/root. Opening a dashboard is a deliberate user action, not permission for the companion to change client configuration. Signed/notarized public distribution remains a later, separately approved gate.

## Decisions to review after comparison

Compare at least twelve distinct repositories in total, including ExtraHeadroom and Headroom once their exact identities are verified. Record primary repository URLs, observation date, license, recent maintenance, stars and growth evidence where available; star totals alone do not prove trending status. Separate popular/mature references from projects actually trending in the observed window.

Evaluate local privacy and consent, measurement honesty, cache accounting, workspace context tools, native UX/accessibility, performance footprint, integration boundaries, distribution and test evidence. Use the findings to choose a focused differentiator, first-screen contents and acceptance criteria. Do not copy unsupported savings claims or features merely because a popular project advertises them.

Freeze the actual app design and implementation plan only after that review. App bundle-size, energy, memory and refresh-latency targets need measurement; the old unverified “under 4 MB” claim is not an accepted requirement. This review adds no Swift dependency or app scaffold and changes no release version.
