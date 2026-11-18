# Pack evaluation closure decisions

Historical experiment: reproduce the archived probe from Git revision `6e165d0`. The current CLI/release pipeline does not depend on that research crate; recorded results retain their original scope.

Status: **initial evaluation closed; no new production representation adopted**. Date: 2026-10-20. Source baseline: ad6c5e4. This is the explicit v0.3 decision closure requested before v0.4 work, not a declaration that all future parser/codec qualification has passed. Maintainer review/merge accepts this record; no v0.4 implementation, tag or release is part of this change.

## Decisions

| Question from the v0.3 discussion                                    | Closed decision                                      | Evidence and reason                                                                                                                                                                                                                       |
| -------------------------------------------------------------------- | ---------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Reuse the hook TOON encoder inside pack?                             | **Reject**                                           | Scalar hardening does not supply a decoder or unambiguous root shape. Root-array/items-object collision reproduced.                                                                                                                       |
| Add general automatic lossless TOON now?                             | **Do not adopt**                                     | The independent conservative subset passed 16/16 round trips, but complete-envelope held-out median savings failed both pinned encodings. Large-table benefit exists; general automatic conversion is not justified by it.                |
| Replace lexical outlines with AST by default?                        | **Do not adopt**                                     | Syn passed the small top-level Rust span probe; complete nested/signature extraction, pack integration and supported-target/runtime costs remain unqualified. A default replacement would exceed the accepted v0.3 lexical contract.      |
| Which Rust parser should a future opt-in proposal investigate first? | **Select Syn 3.0.6 as the research candidate**       | 37/37 valid span cases and 3/3 malformed fallbacks. Simpler Rust-only integration and smaller probe than the native grammar candidate. This selects a candidate, not an adopted production dependency.                                    |
| Does Tree-sitter fail as a technology?                               | **No such conclusion**                               | The evaluated adapter missed three leading attribute/doc spans; the current release requires a higher MSRV. A compatible pinned release builds, and its adapter could be improved. We have no reason to carry two production engines now. |
| Does parsing imply semantic map/call resolution?                     | **No**                                               | A syntax tree neither expands all macros nor performs compiler name/type/import resolution. The module-dependency map contract stays unchanged.                                                                                           |
| Are token budgets exact model guarantees?                            | **No**                                               | Final-document UTF-8 bytes/4 remains approximate. Runtime tokenizer adoption would be a separate cost/contract decision; offline measurements do not enforce unseen-input counts.                                                         |
| Must these features ship before v0.4?                                | **No; this recorded closure must precede v0.4 work** | The user asked to resolve the loose ends, not silently broaden a completed release into indefinite new features. Production data stays original-format, outlines stay lexical, and the public distribution hold is unchanged.             |

These are decisions to retain the v0.3 behavior with stated limits, not a claim that every optional adoption criterion was completed. The only root test change is terminology plus a corpus-integrity test; there are no production source or dependency changes. Stale claims of AST/exact spans in the optimization guide and outline test header are corrected.

## Accepted limits and reopening conditions

The v0.3 contract already labels lexical spans approximate, including braces in strings/comments. The adversarial corpus reproduces these limits; it is not evidence of compiler-grade analysis. Original sources remain available. Data is never silently converted to compensate for a budget; unsatisfied budgets still fail closed. Existing targeted redaction, traversal order and atomic destination rules remain binding.

No general “implement later” task is left as a release prerequisite. Each optional reopening has an owner, trigger and acceptance boundary:

| Optional new proposal                             | Owner                                                  | Trigger to reopen                                                                                                        | Required proof before adoption                                                                                                                                                                                                                                      |
| ------------------------------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust-only syntax outline integration              | Maintainer schedules; implementing agent owns evidence | A concrete pack/navigation workload needs accurate nested/signature extraction beyond the accepted lexical contract      | Reviewed nested/signature/macro/redacted-input goldens, source fallback, unchanged-default tests, complete bundle/budget/atomic tests, actual integrated release costs and supported target builds. Start opt-in; default promotion separate.                       |
| Lossless TOON for large tables                    | Maintainer schedules; implementing agent owns evidence | Real representative large-table workloads justify a targeted conversion scope, with an explicit runtime-selection policy | Pinned spec/conformance, independent fidelity/property tests, duplicate/numeric/order guards, complete-document gains against minified JSON in both encodings, eligibility/fallback totals, integrated redaction/metadata/budget behavior and agent reconstruction. |
| Other source languages or semantic graph analysis | Maintainer approves a separate scope                   | A language-specific accuracy or navigation requirement, not simply adopting a Rust parser                                | Per-language grammar/target/cost evidence or a separately specified semantic graph model. No inferred four-language support.                                                                                                                                        |

There is no assigned release version or promised calendar date for these optional proposals. Reopening requires an explicit new scope; v0.4 telemetry/MCP work must not quietly pull them in. A concrete production correctness defect outside these accepted limits remains a normal fix regardless of this evaluation decision.

## What was completed and what was not

Completed: a hashed 70-case synthetic corpus, independent preservation comparator/source classifier, source span/fallback probes, release builds, Rust 1.88 candidate build check, two pinned tokenizer measurements, isolated size/RSS observations and an unmodified production pack baseline. Raw evidence and reproduction commands are linked below.

Not completed or claimed: blind/representative repository accuracy, nested/signature extraction qualification, official TOON conformance, broad generated round-trip testing, cold-cache/stress behavior, integrated parser/codec pack benchmarks, all-target releases, agent/model interpretation or production adoption. These are conditional future-adoption gates. Early failure/unqualified scope is why this cycle concludes without adoption; unrun gates are not marked as passed.

- [Baseline and controls](baseline.md)
- [Syntax results and limitations](syntax-results.md)
- [TOON fidelity and token results](toon-results.md)
- [Per-case raw results](results.json) and [resource observations](resources.json)
- [Evaluation plan](../../plans/pack-compaction-evaluation.md)
- Reproduction tooling: `git show 6e165d0:tools/pack-evaluation/README.md`

## Verification

Root formatting, warnings-denied Clippy, rustdoc and full tests passed: 480 passed, 2 ignored across 54 suites. The isolated harness passed its own formatting/warnings-denied Clippy and Rust 1.88 check; five Python comparator/manifest/subset guardrails passed. Fresh-context independent review reproduced the semantic source/data results and checked reported token medians and manifest hash with no actionable findings. No production source, dependency, version or pipeline-owned changelog change was made.
