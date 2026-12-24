# Kedvio CLI release contract

Written for v0.4.0, released on November 18, 2026. The 0.4.x releases since then follow the same contract, and their GitHub release notes say what each one changed. Tool versions below are the ones v0.4.0 shipped with; `kedvio tools` lists the current ones.

Approved in chat on November 12, 2026. This is the sole active release plan. “v4” means **v0.4.0**, not 4.0.0. The Codebase Memory exception below was explicitly approved on November 13, 2026. Apart from that amendment, its scope is fixed during implementation; Git commits and the existing release record track execution. Earlier plans and receipts are historical evidence, not additional checklists. The previous master plan is preserved in Git through `ddd7669:PLAN.md`.

## Product

**Kedvio is a context optimization control plane for AI coding agents, with a minimal zero-daemon local core and explicit opt-in integrations, optimization and measurement.** Tool management supports that purpose. Ordinary core commands exit; the Kedvio core installs no detached service, HTTP listener or in-path proxy. An explicitly launched Kedvio stdio MCP child remains attached to its client session and uses memory while active. Separately selected Codebase Memory 0.10.8 is an approved third-party exception: it starts its own detached local daemon. It is excluded from the recommended bundle and is available only through explicit tool selection with its runtime behavior disclosed before apply. No free/sign-in runtime split is assumed.

| Layer                | Contract                                                                                                                                                                                                                                                                                          |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Core                 | Native outline, pack, map, inspection, diagnostics and safe integration management. Core context commands require no external model, Node/Python runtime, transcript ingestion or content retention. Ownership receipts and configuration backups remain necessary recovery state.                |
| Managed integrations | Install only explicitly selected catalogue tools and their required runtimes. Codebase Memory requires its own selection and is excluded from the recommended bundle. Plain interactive setup asks for a selection; unattended setup requires explicit tools or a named bundle plus confirmation. |
| Optimization         | Explicitly enabled output transforms preserve recoverable originals in private local artifacts. Do not add another consent hierarchy or remove existing recovery. Stop storing full command text as display metadata. Explain retention when enabling.                                            |
| Measurement          | Aggregate metrics and per-client transcript accounting have separate explicit consent. Metrics contain no content, command arguments or credentials. Disabling collection preserves existing state; reset/prune remain explicit.                                                                  |
| MCP                  | Explicit stdio mode, approved workspace roots and separate artifact grants. Connecting MCP does not enable optimization, metrics or transcript ingestion.                                                                                                                                         |

`--json` controls serialization only. It never supplies confirmation to mutate client configuration. Unattended apply requires `--yes`; dry-run remains non-mutating. Existing installations and custom configuration are preserved unless the user explicitly chooses a management action.

## Supported release surface

Release platform: **macOS Apple Silicon**. Linux and distribution expansion belong to [the roadmap](ROADMAP.md).

The qualification matrix is finite: the following catalogue versions and every declared client configuration, using the existing ownership/adapter mechanisms. Test installation, invocation, update/repair, rollback/removal and failure recovery; perform a genuine upgrade from checksum-verified published stable. Configuration coverage and native client execution must be labelled separately.

| Tool            | Version | Declared CLI clients         |
| --------------- | ------- | ---------------------------- |
| MarkItDown      | 0.1.2   | Claude Code, Codex, OpenCode |
| Context7        | 4.0.6   | Claude Code, Codex, OpenCode |
| Serena          | 1.7.0   | Claude Code, Codex, OpenCode |
| Codebase Memory | 0.10.8  | Claude Code, Codex, OpenCode |
| Ponytail        | 1.0.0   | Claude Code, Codex           |
| RTK             | 0.49.0  | Claude Code, Codex, OpenCode |

Record exact client versions in the single release record. Optional native MCP acceptance retains the existing VS Code/Antigravity matrix and immutable provenance. Other adapters retain their automated coverage without a new native-support claim. The app, app builds, graphical acceptance and repository extraction are excluded from this release work.

## Fixed behavior and evidence

- All client configuration writes use ClientAdapter, format-preserving documents, backups, ownership receipts, verification and safe recovery. Unrelated keys/comments survive; stale plans and concurrent changes are rejected safely.
- Hooks retain bounded input/output and fail-open behavior. Explicit pack/access validation fails closed without partial output. Reversible transformations retain exact original retrieval; no savings are credited for configuration whitespace.
- The approved warm Mac contract is p95 **10ms passthrough / 50ms durable transformation**, measured on the established fixtures with metrics on/off and exact recovery. The old 5ms target was explicitly replaced; cold/universal latency is not claimed. The OpenCode helper deadline remains **250ms**.
- Pack preserves data/configuration representations, redacts under its documented targeted screening contract, and enforces the complete serialized byte-based estimate. Selection/explanations respect ignored-directory and symlink boundaries.
- Map is conservative structural navigation with documented bounded local dependency resolution. Frozen context questions are regression controls, not proof of general model intelligence.
- Optimization retains sensitive original output only after enablement. While optimization is on, originals past the user's limits are deleted when a new one is saved (7 days/50MiB unless changed; 1-90 days, 10-500MiB). This is documented and shown by `kedvio artifacts limits` and in the app. Unreadable limits delete nothing. Backups are never silently purged.
- No blanket 40–80% prompt reduction, cache-hit guarantee, provider-billed savings, universal secret detection or zero-memory MCP claim. Publish measurements only with their workload and mechanism.

## Closed product decisions

Keep the explicitly approximate native estimator for v0.4.0. Do not add an exact-tokenizer runtime, general AST/TOON pack replacement, semantic model, embedded Headroom engine or LLMLingua model runtime in this release. Existing named-tokenizer and compression evidence informs this decision; unperformed experiments remain unperformed, not completed benchmarks. These are approved exclusions, not open release gates or promises of later adoption.

Use the existing RTK integration, deterministic workspace tools, conservative mapping, reversible transformations and local privacy boundaries. Competitor comparisons describe actual interfaces and evidence; they do not require feature parity or unsupported superiority claims.

## Execution sequence

| Order | Previous points | Deliverable                                                                                                                            | Why the sequence changed                                                                         |
| ----- | --------------- | -------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| 1     | 1, 5, 6, 7      | Establish this fixed product/support contract and supersede contradictory release authorities.                                         | Define completion before more implementation; make adoption decisions explicit.                  |
| 2     | 1, 2            | Selective setup, explicit unattended confirmation, minimal artifact metadata and accurate retention language.                          | Close concrete core/opt-in mismatches without replacing existing recovery or adding a framework. |
| 3     | 7               | One active plan, canonical user docs, one maintainer procedure and one release-results record; streamline active harness dependencies. | Reduce competing authority and repeated acceptance while preserving useful tests/history.        |
| 4     | 2, 3, 4         | Complete the declared catalogue/client matrix and documented context contracts against a fixed candidate.                              | Every failed or unrun matrix entry stays open; no vague all-version/all-repository requirement.  |
| 5     | 7               | Prepare the actual 0.4.0 candidate, required quality gates, installed artifact acceptance and one independent final CLI review.        | Qualify exact release bytes; fix concrete security/correctness/regression findings.              |
| 6     | 7               | Publish through the normal GitHub Release process and verify downloaded artifacts, version, hashes and supported behavior.             | The finish line includes release and verification, rather than another candidate-only closeout.  |

Commit each completed step. Follow dependency order; parallel work may use distinct files. New defects affecting this contract are blockers. New feature ideas require a separate product decision and cannot silently extend it.

## Verification and records

Runtime/configuration/installer/catalogue/dependency/release-control changes require fmt, warnings-denied all-target Clippy, full Rust tests and rustdoc. Run focused regressions during implementation and all required gates on the final candidate. Documentation-only changes use formatting/link checks. Reuse evidence only for identical applicable executable/source/build inputs; changed behavior needs fresh affected checks.

Use fresh prefixes, homes and state. Preserve personal configurations and conversations. Qualify CLI installation on a clean Apple Silicon runner and the declared native routes separately; an isolated home on a populated Mac is recorded as isolated-state evidence, not a clean machine. This replaces the old clean-physical-device-only wording without inventing equivalent results.

Keep user documentation under `docs/content`, the maintainer procedure under `docs/release/maintainer-runbook.md`, and execution/results in the existing [release record](docs/evaluations/cli-gap-closure/acceptance.md). Raw repeated logs belong in run artifacts. Do not create another plan/spec/report family per fix. Historical receipts keep their hashes and original scope; do not rewrite them into current completion claims.

## Release channels

GitHub release/recovery workflows remain the delivery channel. Prepare the milestone version only after required implementation and qualification; use the normal reviewed preparation/publication process. CHANGELOG.md remains pipeline-owned.

Making the repository public or publishing Homebrew/crates.io packages requires the separate history/app-privacy decision and explicit public-launch authorization. Keep `.release-policy.toml` public distribution disabled. Completing this CLI contract does not complete the future roadmap or authorize public launch, app changes, history rewriting or repository extraction.

## Approved amendment — November 13, 2026

| Previous contract                                                                                       | Approved change                                                                                                                                                                              | Why, and effect on the sequence                                                                                                                                                                                                                                                                                       |
| ------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Zero-daemon promise covered every managed tool; Codebase Memory was included in the recommended bundle. | Keep a zero-daemon Kedvio core. Retain Codebase Memory 0.10.8 only as an explicitly selected third-party daemon exception, outside the recommended bundle, with accurate runtime disclosure. | Exact upstream implementation and native probing showed a detached daemon is mandatory; no free/sign-in switch provides a daemon-free variant. The owner approved this exception after review. Implement selection/disclosure during catalogue qualification; execution order and all remaining gates stay unchanged. |

This is an explicit owner-approved scope amendment, not an implementation-time rewrite of completion criteria. Existing installations remain preserved. The exception does not authorize a Kedvio daemon, listener, proxy or app work.
