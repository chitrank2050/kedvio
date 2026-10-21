# v0.4.0 phased delivery

v0.3.2 is published. The TOON/AST evaluation has decision closure and does not block this milestone. The [contract review](contracts.md) defines proposed boundaries; it implements no runtime feature. [Decisions and challenged assumptions](decisions.md) distinguish accepted direction from evidence still required.

## Sequence

| Phase             | Reviewable deliverable                                                                                                                          | Exit gate                                                                                   |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| Contract review   | Align PLAN.md, ROADMAP.md and agent guidance; record privacy, accounting, access and lifecycle requirements.                                    | Human review of this written contract before production implementation.                     |
| Telemetry         | Focused implementation plan, pinned provider fixture evidence, opt-in adapters, bounded transactional ingestion and basic counts/coverage JSON. | Production tests pass the ingestion evidence gate; unsupported live layouts stay unclaimed. |
| Reporting         | Separate implementation plan for `savings --cache`, dashboard and explicitly qualified pricing.                                                 | Unknown/zero/coverage, money and existing-report compatibility tests pass.                  |
| MCP tools         | SDK/protocol probe, then a focused server implementation plan and scoped tools.                                                                 | Protocol, access, cancellation, redaction and bounded-output gates pass.                    |
| Client acceptance | Client-specific adapters/setup and real-client verification for the four named targets.                                                         | All supported-client acceptance records and rollback tests pass.                            |
| Stable release    | Synchronized docs, quality gates and artifact validation.                                                                                       | Prepare Release creates the version PR; after review/merge, Release publishes v0.4.0.       |

Each implementation phase begins with its own plan and human review, then focused code and an independent review. Do not write a large speculative plan covering every implementation detail now. Dependencies are sequential: reporting consumes accepted ingestion; client setup consumes the accepted server interface. Each PR must challenge the decisions it introduces under AGENTS.md's PR review rule.

## Release and remaining gates

Phase PRs merge in order onto main; stable v0.4.0 follows their acceptance. No intermediate version bumps or tags are authorized by this document. The old draft's alpha/beta/rc schedule is not adopted: Prepare Release currently accepts stable versions only. If intermediate prereleases are requested, first review version validation, prerelease/latest classification and recovery behavior in a separate release-control change.

Protocol/SDK pins and numerical work limits are deliberately not adopted from an unmeasured draft. The named probes in the contract must freeze them in the relevant implementation plan before its code begins. Provider envelope provenance and the four-client matrix are compatibility gates, not completed checkboxes. Do not inspect private transcripts or rewrite real client configs to close a gate without explicit authorization.

No TOON/AST default change, daemon, HTTP proxy, Homebrew/crates.io publication, repository visibility change or manual changelog edit is included. Existing public-launch policy remains in force.
