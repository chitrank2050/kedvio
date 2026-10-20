# v0.4.0 challenged decisions

Reviewed 2026-10-20 against v0.3.2, current metrics/path/client code, the preserved unmerged contract draft and the primary references in [the contract](contracts.md). These are design conclusions, not completed runtime acceptance.

| Question challenged | Decision and reason | Evidence still needed |
| --- | --- | --- |
| Does headless mean a background daemon or zero memory? | No. Headless means no graphical interface; client-launched means an explicit session-bound process. Use both terms and qualify active memory. | SDK and active-tool shutdown/resource measurements. |
| Can provider fields be counted uniformly? | No. Claude API categories are disjoint; Codex candidate input includes cache reads and its totals can be cumulative/display-adjusted. Use separate adapters and unknown/coverage states. | Pinned on-disk envelopes and production-adapter fixtures, including inherited/reset counters. |
| Do transcripts prove exact cache hits or Kedvio's savings? | No. Report observed token share and qualified net cache estimates separately from compression estimates. Preserve negative estimates and missing-price states. | Fixture-backed denominators, TTL/tier/rate profiles and output labels. |
| Is existing metrics consent sufficient? | No. Transcript access gets explicit independent consent. Reuse platform paths; keep private ingestion metadata out of aggregate exports. | Consent/reset, atomic checkpoint/accounting, capacity and privacy-sentinel tests. |
| Can current builders be exposed unchanged over MCP? | No. Root policy, redaction, cancellation and encoded-response limits must hold throughout their I/O. Expand needs independent artifact grants. | All-tool adversarial access and process-lifecycle tests; any required builder changes are implementation work. |
| Should we handwrite the protocol or adopt a named SDK immediately? | Prefer a maintained minimal Rust SDK, conditional on an isolated probe. Do not freeze an untested pin or MSRV increase in a docs PR. | Exact version/features, protocol matrix, dependency/license/advisory and runtime-cost evidence. |
| Must phase delivery introduce prereleases now? | No. Use sequential PRs and stable v0.4.0 acceptance. The current preparation workflow is stable-only; changing release controls is outside this contract. | Separate reviewed prerelease support only if that release strategy is requested. |
| Should the earlier draft's corpus and arithmetic checks ship now? | No. Keep them as research inputs; add reviewed fixtures with the production-adapter work. Static synthetic checks cannot qualify a parser that does not exist. | Source provenance, actual adapter behavior and explicitly approved sanitized/live acceptance. |

## PR self-review outcome

This PR changes documentation and review policy only. It adds no dependency, version bump, parser, server, telemetry collection or client-config mutation. It removes unsupported claims, defines where acceptance can fail and preserves unresolved evidence gates instead of checking them off. The cost is later probe/compatibility work before feature claims can be made; that work belongs to the phase that needs it.
