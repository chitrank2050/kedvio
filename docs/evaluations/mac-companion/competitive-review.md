# Mac companion competitive review

Reviewed 2026-11-02 against Kedvio main `d7624a38ba5c44589f1aa53ffb7db68146bf3db1` (merged PR #29). This is a decision brief for the app scope, not approval to implement an app or publish a release.

## Verdict

Kedvio should offer a native companion for its context workflows and managed integrations, with trustworthy local reporting. A small metrics-only panel is the quickest delivery, but the comparison gives it a weak differentiator. The more useful proposed first release adds one explicit workspace-pack workflow to the overview, manual diagnostics and terminal-dashboard action. The user selected that expanded scope after the comparison. The [written app design](../../plans/v0.5/mac-companion-design.md) now awaits review; filesystem access, process ownership and export/cancellation acceptance remain implementation requirements.

Local operation, usage charts and reversible configuration changes already exist elsewhere. Kedvio should earn trust through bounded access, honest estimates, inspectable context and reliable integration. Those qualities are not claimed as unique. No comparative speed, accuracy, memory or savings superiority was established by this review.

## Evidence and selection

The [repository receipt](repository-evidence.json) records 14 distinct repositories: both named targets plus 12 additional references. Metadata came from GitHub REST, README contents were pinned to the observed default-branch commit, and releases were recorded separately. Features below are documented capabilities at those commits, not our installed-client acceptance results; default branches can be ahead of releases. No competitor was installed or executed and no private usage data was inspected.

The [discovery receipt](discovery-evidence.json) records three reproducible GitHub searches sorted by stars: token optimization, Claude/Codex usage and codebase context. Selection then covered direct context competitors, leading usage tools and relevant desktop/configuration references; these overlapping searches are not an exhaustive global market ranking. Stars measure attention, not software quality or current growth.

GitHub's retrieved [daily Trending listing](https://github.com/trending) included `thedotmack/claude-mem` with 1,526 stars today. Stargazer API requests returned HTTP 404, so seven-day additions remain unknown; weekly/monthly page retrievals did not provide usable repository listings. We cannot substantiate a claim that ten of these are currently trending. The other entries are explicitly popular/relevant references, with recent commit dates where available. Missing growth data is not zero growth.

ExtraHeadroom's own [product site](https://extraheadroom.com) links to `gglucass/headroom-desktop` for its desktop shell and `headroomlabs-ai/headroom` for its engine. Those are the two named targets here. Unrelated quota apps also called Headroom are not substitutes. The desktop shell is MIT-licensed, while the product requires an account and active subscription; commercial does not mean that its shell source is unavailable.

## Repository inventory

Counts are the API observations in the receipt, not live counters. The date is the last observed default-branch commit, not a guarantee of recent functional development. Aider is a mature architectural reference whose observed commit was in May; it is not labeled recently active. Licenses refer to the repository/component scopes shown, not all bundled dependencies.

| Repository                                                                | Stars   | Default-branch commit | License scope                      |
| ------------------------------------------------------------------------- | ------- | --------------------- | ---------------------------------- |
| [farion1231/cc-switch](https://github.com/farion1231/cc-switch)           | 151,008 | 2026-11-02            | MIT                                |
| [thedotmack/claude-mem](https://github.com/thedotmack/claude-mem)         | 109,748 | 2026-11-02            | Apache-2.0                         |
| [rtk-ai/rtk](https://github.com/rtk-ai/rtk)                               | 85,259  | 2026-11-02            | Apache-2.0                         |
| [headroomlabs-ai/headroom](https://github.com/headroomlabs-ai/headroom)   | 78,588  | 2026-10-30            | Apache-2.0                         |
| [upstash/context7](https://github.com/upstash/context7)                   | 64,061  | 2026-10-30            | MIT                                |
| [Aider-AI/aider](https://github.com/Aider-AI/aider)                       | 49,889  | 2026-05-22            | Apache-2.0                         |
| [oraios/serena](https://github.com/oraios/serena)                         | 31,005  | 2026-10-28            | GPL-3.0-or-later app; MIT SolidLSP |
| [yamadashy/repomix](https://github.com/yamadashy/repomix)                 | 29,111  | 2026-11-01            | MIT                                |
| [steipete/CodexBar](https://github.com/steipete/CodexBar)                 | 22,938  | 2026-10-31            | MIT                                |
| [ccusage/ccusage](https://github.com/ccusage/ccusage)                     | 19,289  | 2026-11-02            | MIT (LICENSE reviewed)             |
| [getagentseal/codeburn](https://github.com/getagentseal/codeburn)         | 11,648  | 2026-11-01            | MIT                                |
| [junhoyeo/tokscale](https://github.com/junhoyeo/tokscale)                 | 5,786   | 2026-10-30            | MIT                                |
| [robinebers/openusage](https://github.com/robinebers/openusage)           | 4,518   | 2026-11-01            | MIT                                |
| [gglucass/headroom-desktop](https://github.com/gglucass/headroom-desktop) | 629     | 2026-10-31            | MIT                                |

GitHub returned `NOASSERTION` for ccusage and Serena. The separately recorded LICENSE texts identify MIT for ccusage and component-specific licensing for Serena. The pinned upstream RTK README documents a linked BUSL-1.1 `rtk-engine` as well as a separate BUSL-1.1 optional proxy, including grant/change-date terms. The repository-level Apache identifier does not describe all those components; review exact component terms when evaluating an upgrade or reuse. No competitor implementation is copied here.

## What each teaches us

| Reference                                                             | Documented strength and integration model                                                                                                                   | Implication for Kedvio                                                                                                                                                            |
| --------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [ExtraHeadroom Desktop](https://github.com/gglucass/headroom-desktop) | Tauri tray shell, managed runtimes, setup/cleanup disclosure, per-client charts; local Rust/Python proxy path and paid account.                             | Explain setup effects and health clearly. Preserve our existing non-proxy boundary and measure total installed footprint, not only the app bundle.                                |
| [Headroom engine](https://github.com/headroomlabs-ai/headroom)        | Compression library, proxy and MCP choices, reversible retrieval, cache-aware processing and published evaluation links.                                    | Show what was transformed and how originals are retrieved; compare workload/quality evidence before any savings claim.                                                            |
| [RTK](https://github.com/rtk-ai/rtk)                                  | Command-specific output filters, explicit escape hatches, estimated token analytics; optional provider proxy is a separate mode/binary.                     | Keep managed command filtering separate from optional upstream services. Label estimates and qualify the pinned integration, not every upstream feature.                          |
| [Repomix](https://github.com/yamadashy/repomix)                       | Workspace packaging, ignores, credential-pattern screening, token accounting and optional Tree-sitter structure extraction.                                 | A selected-workspace, budget, preview and export flow is meaningful. Our lexical outlines are not AST-equivalent; AST/TOON adoption still requires the existing evaluation gates. |
| [Aider](https://github.com/Aider-AI/aider)                            | Coding agent with a token-budgeted repository map; [map docs](https://aider.chat/docs/repomap.html) describe graph-based selection of relevant identifiers. | Make structural navigation explainable. Kedvio's conservative file dependencies do not become compiler-resolved symbol calls because the UI draws a graph.                        |
| [CodexBar](https://github.com/steipete/CodexBar)                      | Native provider meters, refresh policies, status/permission disclosure and CLI; data sources vary by provider and optional feature.                         | Use clear freshness, provider separation and manual refresh. Actual provider quotas require their own sources; stored usage totals cannot supply them.                            |
| [ccusage](https://github.com/ccusage/ccusage)                         | Local usage reports, cache token categories, structured exports, period/session breakdowns across multiple clients.                                         | Use a stable machine-readable boundary. Do not display daily/cache timelines unless Kedvio actually exports the required time attribution.                                        |
| [Tokscale](https://github.com/junhoyeo/tokscale)                      | Rust parsing core with terminal reporting, breakdowns, pricing and optional sharing/task-analysis workflows.                                                | Detailed breakdowns are useful only when the underlying data exists. Public sharing, fetched pricing and LLM-based grouping are separate privacy/behavior decisions.              |
| [OpenUsage](https://github.com/robinebers/openusage)                  | Current pinned README describes explicit account sign-in, app-owned credentials and provider-API limits in a native panel.                                  | Keep account authorization separate from local log consent. A quota product has a different data contract from our aggregate companion.                                           |
| [CodeBurn](https://github.com/getagentseal/codeburn)                  | Local spend attribution with desktop/CLI views, actionable setup findings and documented review/apply/undo/report flows.                                    | A useful next action matters more than a large counter. Kedvio should disclose config changes and source its findings instead of promise causal savings.                          |
| [CC Switch](https://github.com/farion1231/cc-switch)                  | Broad desktop client/provider, MCP, skill and configuration management; includes optional routing and usage/session features.                               | There is demand for integration control, but rebuilding a provider manager would enlarge our trust boundary. Reuse ClientAdapter and receipts for any later write UI.             |
| [Serena](https://github.com/oraios/serena)                            | Semantic code tools backed by LSP or a JetBrains backend, with distinct operational/dependency requirements.                                                | Explain managed semantic-tool readiness separately from Kedvio's lexical outline capabilities. Avoid duplicating a semantic engine in Swift.                                      |
| [Claude-Mem](https://github.com/thedotmack/claude-mem)                | Progressive retrieval over stored observations, hooks, a worker service and local databases.                                                                | Reuse the summary-then-details interaction idea. Its session capture/storage/service model is not part of our passive companion scope.                                            |
| [Context7](https://github.com/upstash/context7)                       | Version-oriented external documentation retrieval through agent tools.                                                                                      | Show installed/configured/qualified states distinctly. A local app must not describe an online docs integration as an offline context parser.                                     |

## Closest comparisons and limits

ExtraHeadroom is the closest product-packaging comparison: it exposes optimization, managed tools and lifecycle state in an app. Its documented two-hop interception and account dependency are substantive architectural differences. Its slim shell is not its entire runtime footprint. Its reduction/quality claims were not rerun against Kedvio's workloads.

Headroom's [architecture](https://docs.headroomlabs.ai/docs/architecture) distinguishes request processing and provider cache behavior. Those are capabilities of an optimization pipeline, not evidence that a retrospective dashboard caused savings. The pinned README also documents a default-on anonymous beacon with opt-outs. Kedvio's first passive UI should have no provider credentials or outbound telemetry path.

CodexBar and OpenUsage are closer UX/data-source references than Repomix. Their documented provider-specific authorization and quota sources support fields Kedvio does not have: current limits, resets and balances. OpenUsage's pinned README describes a newer account-owned model than some indexed summaries of its earlier behavior. Snapshotting source commits avoids blending those different versions.

CodeBurn is a useful challenge to a broad “local stats plus optimization” pitch: its documented actions already connect diagnostics to follow-up. CC Switch similarly challenges a generic “all-in-one setup” pitch. Our recommendation is a small, coherent workflow using Kedvio's verified contracts, not a claim that no other tool combines these ideas.

## Selected scope and design review

The user selected the context-companion option below. These alternatives record the tradeoff; the separate written design and implementation plan still need review.

| Option                       | User value                                                                              | Cost and limitation                                                                                                                                                        |
| ---------------------------- | --------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Read-only companion          | Overview, per-client cache/coverage/freshness, manual diagnostics and dashboard launch. | Fastest and closest to the prior brief; limited differentiation and no new context task completed inside the app.                                                          |
| Context companion — selected | The same overview plus one explicit selected-workspace pack/preview/export workflow.    | Useful direct action, but adds workspace/output permissions, long-running operation handling and broader native acceptance. Scope selected; written design review remains. |

Keep three connected surfaces in the recommended design: a quiet menu-bar summary, a popover explaining the selected metric/status and its next action, and a workspace sheet opened only on explicit request. Do not add a large provider/account dashboard by default. A useful empty state explains that usage consent has not been enabled and offers the existing CLI route; it must not quietly ingest logs to fill a chart.

The passive overview consumes `savings --json` and schema-1 `savings --cache --json` through a known absolute executable and explicit root when configured. No shell interpolation or provider credential inheritance. The ordinary export needs its qualified legacy decoder, while cache needs schema/metric checks. Shared development version 0.3.2 cannot establish capabilities by itself. Preserve per-client consent, unavailable/partial/stale states and collection times; do not manufacture active-client indicators, quotas, event-period charts or invoice savings.

Manual diagnostics can use the existing `doctor --json` route after its field/permission/process behavior is qualified for the app. `status` is currently human-readable; a Swift UI must not scrape its text as a stable API. Diagnostics are not a continuous background poll and “configured” does not mean a client is authenticated, running or natively qualified. Any future repair/setup action remains behind ClientAdapter, existing receipts/backups and a concrete user-reviewed change.

For the proposed workspace sheet, ask for a directory and an output destination, show the estimated budget and redaction/compaction limits, then invoke the existing pack implementation. Reuse its deterministic ignores and fail-closed output behavior rather than reimplement them in Swift. Preview summaries first; reveal/copy/export bundled content only through explicit actions. Generate into app-owned staging and commit an export only after success and an explicit user action. Cancellation before that commit must leave the destination untouched and reap the owned CLI process; a completed commit must be reported as completed rather than rolled back implicitly. No automatic workspace discovery or background packing.

## What must pass before a native app is called stable

1. Review and approve [the written design](../../plans/v0.5/mac-companion-design.md) for the selected scope; then review one implementation plan covering the complete first user workflow. This research alone does not start app code.
2. Qualify decoder compatibility, integer/null/unknown-schema handling, bounded child output/timeouts, cancellation, non-overlapping refresh and root/executable selection. Use synthetic exported reports and a fresh isolated CLI installation.
3. If workspace packing is selected, test explicit root grants, redaction boundaries, large files, symlinks/ignores, budget overflow, output preservation and export permissions through the native UI.
4. On this Mac, test first launch, menu/popup, keyboard/VoiceOver, appearance/reduced motion, sleep/wake, stale/error states, dashboard launch and quit with no owned child left. Measure installed disk, idle/refresh memory, energy and latency before adopting numeric promises. Minimum-OS claims need evidence beyond this newer Mac.
5. Keep release/version/CHANGELOG generation in the existing pipeline. Official future published-artifact acceptance, signing/notarization and public distribution are separate gates; this review closes none of them by assertion.

Kedvio currently pins RTK 0.49.0; the observed upstream release is 1.1.0. Upstream documentation is not evidence that the managed pin has every current feature, and this review does not upgrade it or enable its optional provider proxy. Qualify dependency changes separately.

The [existing readiness review](../../plans/v0.5/mac-companion-readiness.md) remains the technical input contract. AST/TOON experiments and broader IDE qualification retain their existing decisions; competitive breadth alone is not a reason to reopen them.

## Kedvio wording correction found during review

The generated Codex RTK guide still called outline compression AST-based and advertised roughly 96% token savings. The outline module explicitly documents lexical-structural extraction and approximate spans. This change corrects the generated wording to that accepted contract and keeps the useful “inspect signatures before bodies” guidance without an unqualified percentage. This does not change outline behavior or rewrite the normal Mac's client profile.

Validation for the wording-only runtime change: [fresh local installation receipt](local-validation.json), 552 Rust tests passed (two ignored), formatting, Clippy and rustdoc passed. A pure compiled factory-output check confirmed the generated wording without writing a profile; the fresh CLI passed synthetic redaction/original-JSON and 12 snapshot-contract checks. This is not competitor benchmarking or native app acceptance.
