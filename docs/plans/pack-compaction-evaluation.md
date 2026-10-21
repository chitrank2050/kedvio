# Pack compaction evaluation: lossless TOON and syntax-tree outlines

## Verdict and scope

Evaluate the two ideas independently. Keep original-format data and lexical outlines as the production defaults until an adoption decision is supported by evidence. Start with a shared baseline, then the outline experiment: the current scanner has an observable span error, whereas the practical benefit of another data representation is still unmeasured. Adoption remains optional. The user subsequently required explicit closure of these decisions before continuing v0.4 implementation; a documented rejection or bounded deferral satisfies decision closure, while an unexamined checkbox does not. Neither feature is automatically added to the committed public-launch scope. GitHub Releases retain their separate policy. This evaluation does not add features, dependencies or release promises.

This document consolidates the v0.3 discussion, current implementation and remaining decisions. It is an evaluation plan, not authorization to ship either implementation or promote a default. Prototype implementation plans follow after the corpus, preservation contract and cost limits are reviewed.

## Decisions recovered from the v0.3 discussion

| Topic                    | Decision retained                                | Why and current evidence                                                                                                                                                                                   |
| ------------------------ | ------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Automatic TOON in `pack` | Deferred                                         | The initial proposal reused a lossy encoder. The later audit hardened hook conversion, but `pack` still never invokes it. A hook being transient does not excuse lost facts.                               |
| Data preservation        | Original JSON/YAML/TOML/CSV                      | Redaction and output-envelope escaping are deliberate transformations; arbitrary data conversion is not part of the released contract.                                                                     |
| AST claims               | Lexical outlines, explicitly approximate         | `outline` uses prefixes and brace/indent tracking. Its API and implementation are not a grammar parser.                                                                                                    |
| Dependency graph         | Approximate module imports, module PageRank      | Outlining with a syntax tree would not automatically turn `map` into symbol-call analysis. Keep that decision separate.                                                                                    |
| Budgeting                | Approximate final-document estimate, fail closed | Keep ceil(UTF-8 bytes / 4), full envelopes, empty stdout on budget failure and atomic destination replacement. No exact model-window claim.                                                                |
| Credentials              | Bounded targeted redaction                       | Redact before deriving representations and check resulting logical values. Neither experiment may claim zero leaks or full Gitleaks compatibility.                                                         |
| Traversal/determinism    | Existing hermetic rules and stable ordering      | Hold file selection, exclusions, entrypoint ranking and compaction order constant while comparing representations.                                                                                         |
| Versions/releases        | Adoption version unassigned                      | Optional evaluations do not silently become v0.4 features. GitHub Releases continue; public distribution still needs committed-plan completion and explicit authorization. Changelog stays pipeline-owned. |

The original discussion first scoped future TOON explicitly and then added AST evaluation at the user's request. Both are now tracked in PLAN.md and ROADMAP.md. Deferral meant “prove prerequisites before deciding,” not “implement automatically in the next release.”

## Current baseline and gaps

Baseline source: `ad6c5e4` (main inspected on 2026-10-20); record the actual SHA again when executing measurements.

- `src/commands/pack.rs`: data stays in original format; budget-driven source compaction calls `outline::extract_outline` on redacted text. It keeps a skeleton only when the whole serialized document shrinks. It does not call the TOON encoder.
- `src/optimizer/toon.rs`: the audit now rejects heterogeneous rows, nested values, container siblings, unsafe headers, duplicate keys and numbers whose spelling changes through parsing. Strings use JSON escaping and distinguish null, strings and booleans. Describing all those earlier data-loss bugs as current behavior is stale.
- The hook encoder still has no paired decoder or conformance proof for `pack`. In particular, a root array and an object containing only `items` both receive the same `items[N]{...}` header. Root shape cannot be recovered from that output alone. Current tests demonstrate scalar output preservation, not a complete reversible source-file codec.
- `src/commands/outline.rs`: a four-line Rust function containing `let text = "}";` is reported as ending on line 2 by the current checkout binary (`target/debug/kedvio`, version 0.3.1). The source counts braces inside strings. This is concrete motivation to evaluate syntax-aware extraction, not proof that any candidate meets cost or coverage requirements.
- Cargo.toml currently requires Rust **1.88**. The previous evaluation text's 1.85 prerequisite was stale. `forbid(unsafe_code)` applies to Kedvio source; it is not proof that transitive/native parser code contains no unsafe implementation.
- Existing focused suites passed: 32 tests across `optimizer_toon_integrity_test`, `outline_test`, `pack_test` and `pack_redaction_test`. These tests establish a baseline, not experimental success. `tests/outline_test.rs` also has a stale “AST-aware” header; correct that terminology in a future outline implementation change.

Initial evaluation evidence and closure decisions are now recorded under [evaluation results](../evaluations/pack-compaction/decisions.md). This section describes the pre-trial baseline, not a claim that every adoption gate has passed.

## Contracts to settle before a prototype

### TOON preservation boundary

Define “lossless” as equivalent **redacted logical data**, not identical JSON file bytes and not restoration of deliberately removed secrets. The source files remain untouched. Array order, root shape, keys, scalar types and exact string contents must survive. Start conservatively: preserve object member order and numeric source spelling, or decline conversion. Unsupported duplicate keys, nonstandard JSON, nesting or numeric forms stay original; never silently stringify a number to avoid precision loss.

Initial supported subset: a root array of at least two homogeneous, nonempty flat objects, identical keys and scalar values only. Do not add container objects, arbitrary nesting, YAML, TOML or CSV in this experiment. Include root-type evidence in a versioned representation or use a pinned standard representation that preserves it intrinsically. The existing hook `items[...]` wrapper is not sufficient by itself.

First compare a conformant Rust codec candidate against the pinned official TOON spec and fixtures. Retaining a restricted supported subset is acceptable; silently inventing incompatible quoting/root rules and calling it standard TOON is not. If standard decoding normalizes numbers beyond our preservation contract, decline those inputs or reject that candidate. Any custom extension needs its own version and documented compatibility boundary.

Each bundle must label the transformed content and original path/format unambiguously in XML, Markdown and JSON. Include labels, root metadata and reconstruction instructions in every size/token comparison. Define how the decoded representation is consumed; this is not a claim that current `kedvio expand` decodes TOON. Do not overload `mode=outline` to mean converted data.

### Outline preservation boundary

Compare **declarations and signatures within declared syntax scope**, plus byte/line spans. Body omission remains intentional outline compaction; an outline is not a reversible program representation. Preserve attributes/decorators, visibility, generics and signature text needed to interpret declarations. Record macro invocations as opaque syntax where supported; do not claim macro expansion or semantic resolution.

Start with Rust because it is Kedvio's implementation language and gives a concrete baseline. Compare a Rust syntax-tree candidate (`syn`) and a grammar-based concrete-syntax-tree candidate (Tree-sitter with Rust grammar). Tree-sitter is a CST, not a compiler AST; either can support declaration extraction. Choose neither until evaluated. Rust-only `syn` does not provide a future TypeScript/Python solution automatically.

Audit parser/grammar versions, Rust 1.88 compatibility, licenses, native build requirements, transitive unsafe/FFI, supported target builds and span APIs. Do not add runtime Node/Python, grammar generation at startup, a daemon or network parsing. Later language trials are independent: TypeScript including TSX, JavaScript including JSX/module extensions, then Python, only if evidence justifies each.

A recovered/partial tree is not proof of a complete outline. Detect error and missing-node conditions and initially retain full redacted source for that file. Unsupported grammar versions, parse failure, cancellation, resource bounds or inability to account for required declarations also retain source. Redaction can itself make code unparsable; test that path. If the remaining bundle cannot meet its budget, fail closed. Source slices rendered from the redacted input avoid accidental original-secret reintroduction and printer-induced signature changes.

## Execution outcome

The user authorized continuing this evaluation before v0.4. The initial synthetic feasibility cycle is complete with [explicit no-adoption decisions](../evaluations/pack-compaction/decisions.md), measured results and bounded reopening conditions. Source spans/fallbacks and the conservative codec subset were probed; full signatures/nested extraction, conformance, integrated cost and agent tasks were not qualified. Proposed cost limits were retained, not relaxed after seeing results.

Ruling: stop at demonstrated failure or unqualified adoption scope, rather than add new production features merely to close an experiment. The uncompleted steps below remain **conditional future-adoption requirements**, not open v0.3 release deliverables. No measured benefit alone authorizes a default change.

## Evaluation phases and deliverables

Each phase is a reviewable unit on a separate evaluation branch. Do not change the default binary merely to run a benchmark.

### E0 — Freeze controls and decision rules

- [ ] Create a corpus manifest with hashes, licenses/provenance, synthetic/real classification and train/development versus held-out labels. No private workspaces or credentials.
- [ ] Add reviewed JSON expectations for data and declaration/span goldens for syntax. Target at least 30 data cases and 40 source files, including ten demonstrated lexical failures; keep all existing regression inputs.
- [ ] Data cases: null/empty/boolean-like/numeric strings, escaping, delimiters, multiline strings, Unicode, integer boundaries, long decimals, exponent/negative-zero forms, duplicate keys, root array versus object, heterogeneous/nested rows and tiny/incompressible documents.
- [ ] Syntax cases: braces in strings/comments/raw strings, multiline/where-clause declarations, attributes, impl/trait methods, generics/lifetimes, nested items, macros, cfg blocks, Unicode, CRLF, incomplete files and credential redaction that changes parseability.
- [ ] Freeze machine/OS, compiler/target/profile, candidate/spec/grammar versions, tokenizer package/encoding versions and the per-encoding pass rule (both encodings must pass independently). Keep dependency changes out of the baseline build.
- [ ] Record baseline full bundles, lexical results, errors, wall time, peak RSS and stripped executable bytes. Compare original JSON and minified JSON as separate controls; otherwise whitespace removal can masquerade as a TOON benefit.
- [ ] Approve cost limits before seeing candidate results. Suggested initial limits: p95 added pack time <= max(20% of baseline, 25 ms), peak-RSS increase <= max(25%, 8 MiB), stripped-binary increase <= 2 MiB for the initial experiment. These are proposed review thresholds, not measured results or existing product guarantees; revise explicitly before a trial if unsuitable.

Proposed files: `tests/fixtures/pack-evaluation/manifest.json`, `data/`, `source/`, reviewed `expected/`, and `docs/evaluations/pack-compaction/baseline.md`. Fixtures and benchmark tooling need their own implementation review.

### E1 — Syntax extraction trial

- [ ] Build isolated, pinned Rust-only candidate harnesses under `tools/pack-evaluation/`, with no default CLI/dependency changes. Adapt outputs to a common declaration/span schema rather than rewriting pack ranking.
- [ ] Compare lexical and candidate outputs against reviewed goldens. Measure precision/recall, exact span/signature matches, false declarations, unresolved/opaque macro cases and full-source fallback rate separately.
- [ ] Require zero lost or corrupted required declarations on the supported golden corpus and no regression on previously correct cases. Require a useful improvement: at least 50% fewer reviewed span/extraction errors across the ten known-failure cases, without hiding them through unreported fallback.
- [ ] Run identical workspace/format/budget matrices. Report token changes even if more accurate outlines are larger; fewer tokens alone is not an accuracy success.
- [ ] Record cold and warm release runs, median/p95, at least 30 measured runs after five warmups, peak RSS and stripped binary delta. Treat noisy results as inconclusive. Verify deterministic output, failure limits and existing atomic/redaction/budget tests.
- [ ] Publish `docs/evaluations/pack-compaction/syntax-results.md`: select one candidate for an opt-in integration design, retain lexical, or reject/defer. No default switch or map graph changes.

### E2 — TOON codec and interpretation trial

- [ ] Build an isolated encode/decode harness; enforce the supported-subset classifier before conversion. Differential-test pinned official fixtures/reference behavior and property-test round trips. Include a root-array/object collision regression.
- [ ] Require zero semantic mismatches across supported examples and generated cases. Unsupported inputs must be retained unchanged apart from the existing redaction/envelope contract. Measure eligibility and fallback rate; do not bury unsupported cases in a successful average.
- [ ] Measure **entire emitted documents**, using the existing estimator and at least two pinned tokenizer encodings (for example `cl100k_base` and `o200k_base`). Encoding counts do not establish exact counts for every model/provider. Compare original JSON, minified JSON and TOON separately, including reconstruction instructions.
- [ ] Proposed usefulness gate: >=10% median measured-token reduction against minified-JSON bundles on the eligible held-out corpus **for each of the two pinned encodings independently**, with no converted case increasing measured tokens for either encoding in that corpus. Do not pool encodings or select the favorable result. Mixed results mean defer/reject under these gates; targeting a different encoding requires a new explicit decision. The runtime selection rule must also prevent increases under its declared byte/estimated-token measure; corpus measurements do not guarantee unseen-input tokenizer behavior. Report corpus-wide totals including fallback, not only favorable tables.
- [ ] Resolve a current design gap explicitly: an offline tokenizer benchmark cannot enforce per-file measured-token savings at runtime. Either choose a pinned runtime tokenizer and accept its dependencies, or use an honest final-byte/estimated-token nonincrease guard and limit actual-token claims to measured workloads. The initial recommendation is the latter; it changes no claim about exact model windows. A runtime selection policy must be approved before integration.
- [ ] Run paired agent tasks on held-out data: field/type/root reconstruction, lookups, filtering and editing fixtures. Pin model/settings/prompts and report exact successes/failures plus confidence/limitations. Keep all deterministic adversarial cases correct; any misleading reconstruction blocks adoption. Do not transmit private corpora. Human assessment alone does not substitute for a decoder.
- [ ] Publish `docs/evaluations/pack-compaction/toon-results.md`: adopt a bounded codec opt-in, request more evidence, or reject. A codec passing round-trip tests alone is insufficient if agents misread it or net token savings disappear.

### E3 — Independent adoption decisions, then integration design

- [x] Write one decision per experiment in `docs/evaluations/pack-compaction/decisions.md`: evidence, supported subset/languages, failure behavior, measured costs, limits and adopt opt-in / defer / reject. “Not enough evidence” is a valid completed evaluation outcome.
- [ ] Only for an adopted opt-in candidate, write an implementation plan naming PackOptions/representation metadata, CLI settings, supported languages/subsets, error/fallback handling and integration tests. Any flag names discussed before then are proposals, not CLI promises.
- [x] Preserve no-option output for existing inputs. Evaluate data conversion and syntax extraction separately first; only then test their combination with unchanged traversal/ranking, redaction, final-document budgets and atomic output behavior.
- [x] Update PLAN.md, ROADMAP.md and user documentation together. Assign a release version only after implementation scope and acceptance evidence exist. Default promotion requires a separate explicit decision after broader use.

## Failure decisions

- Fidelity or disclosure regression: reject the representation for that input, fix the classifier/codec or reject adoption; do not relax the preservation contract to manufacture savings.
- Tiny gains after minified-JSON/envelope controls: retain original data; do not add maintenance cost for marketing claims.
- More accurate syntax but unacceptable cost: keep lexical default; consider opt-in only if costs and scope are accepted. An unaccepted threshold breach means defer/reject, not automatic adoption.
- Parser failure or unsupported syntax: full-source fallback; budget failure still produces no output.
- Both trials fail: record both decisions and continue the committed v0.4/v0.5 plan. No permanent “deferred” checkbox without an owner, missing evidence and a revisit trigger.

## Sources and evidence

Local implementation and audit references: `src/commands/pack.rs`, `src/commands/outline.rs`, `src/optimizer/toon.rs`, `tests/optimizer_toon_integrity_test.rs`, and [repository audit](repository-audit-cleanup.md). Earlier decisions are preserved in [pack implementation](pack-implementation.md) and [map implementation](map-implementation.md).

Current documentation consulted through Context7 on 2026-10-20: [TOON specification/data model](https://github.com/toon-format/spec/blob/main/SPEC.md), [TOON API normalization](https://github.com/toon-format/toon/blob/main/docs/reference/api.md), [Tree-sitter Rust bindings](https://github.com/tree-sitter/tree-sitter/blob/master/lib/binding_rust/README.md), [Tree-sitter missing/error syntax](https://github.com/tree-sitter/tree-sitter/blob/master/docs/src/using-parsers/queries/1-syntax.md), and [Syn parsing](https://docs.rs/syn/latest/syn/fn.parse_file.html). These moving documentation links are candidate research, not pinned experimental dependencies; E0 must record actual spec commits and crate/grammar versions.
