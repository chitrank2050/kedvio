# CLI gap closure acceptance — November 11, 2026

The changes were exercised on macOS 27.0.1 arm64 using a fresh `cargo install --path . --locked --offline` installation at `/private/tmp/kedvio-cli-ready-20261111`. The executable reports `kedvio 0.3.2`; its SHA-256 is `aca32d9d1f7cb8658752aa7610e47d7923d9016b6d5d48ce90fea0b68e3b0869`. This is an uncommitted development build, not a new release. [Provenance](provenance.json) pins source hashes and the base commit.

## Installed behavior

[CLI acceptance](cli-result.json) passed configuration compaction/restoration, drift refusal, formatting preservation, no false savings, pack selection/explanations, fail-closed output, focused maps and the shared scalar-table encoder. Configuration recovery files deliberately remain available; stop client writers before manual cleanup.

[Client acceptance](optimizer-result.json) used fresh client homes and a non-forwarding loopback provider with synthetic data. Claude Code 2.1.285 serialized tool-result bytes fell from 10,321 to 633; OpenCode 1.18.34 from 10,212 to 526. Both retained required error facts and recovered the original output. Codex CLI 0.160.0 received managed guidance; execution interception is not claimed. Client executable hashes are in the receipt. This qualifies output folding and guidance on these versions, not real-provider billing, cache behavior, every plugin transformation or every client release. The generated OpenCode TOON bridge also has direct Node/Rust integration coverage; the debug test relaxes its deadline, so it does not qualify the production 250ms deadline under all loads.

[MCP acceptance](mcp-result.json) passed isolated stdio lifecycle, tool contracts, source screening and stable-output checks. The published v0.3.2 archive checksum was verified as `b19eb1c9b81d88519d735140b20f4385b0fe39161d19d582c09e90bce00c1484`; extracted binary SHA-256 is `e1313ef9f762974e13c51161ec05dd1a9ec7683ea61440e5f8d99d9833b49ea0`. Checksums establish integrity against the recorded checksum, not publisher authenticity. Ordinary-source pack/map/outline and empty savings match stable. Credential-bearing source is checked separately because stable corrupted a Rust type annotation that this patch intentionally preserves.

## Public-source comparison

Pinned mini-redis Rust, p-queue TypeScript and Requests Python source snapshots were compared with Repomix 1.18.1 on Node 24.14.0 using equivalent selection and XML full-source output. Each result records commits, archive/executable hashes, complete serialized cl100k/o200k token counts and per-file preservation. One warm-up and five warm runs; no cold-cache claim. These are selected source trees, not whole repositories or answer-quality benchmarks.

| Corpus     | Files | Median ms, Kedvio / Repomix | o200k tokens, Kedvio / Repomix | Preserved ignoring boundary newlines, Kedvio / Repomix |
| ---------- | ----: | --------------------------: | -----------------------------: | -----------------------------------------------------: |
| rust       |    20 |                19.1 / 173.8 |                31,135 / 31,465 |                                          20/20 / 20/20 |
| typescript |     5 |                18.1 / 178.4 |                15,202 / 15,554 |                                              5/5 / 5/5 |
| python     |    19 |                23.1 / 189.2 |                57,460 / 57,794 |                                          19/19 / 19/19 |

See [Rust](rust-results.json), [TypeScript](typescript-results.json), and [Python](python-results.json). Manifest copies record input provenance; recreate inputs with `tools/context-comparison/public_corpus.py` and use its generated manifest. The earlier Python screen failed preservation in three files, exposing source redaction corruption. The final installed run passes all 19 after the correction. Source screening remains lexical: these fixtures do not establish complete language parsing or universal secret detection. No model-answer evaluation or measured all-six-competitor ranking is implied.

## Remaining gates

[Local latency](local-benchmark.json) remains above the sub-5ms target: transforming spawned optimizer p95 is approximately 13.7–15.2ms; non-document hook added-over-control p95 is 6.0ms in this run. These synthetic measurements are not client scheduling latency. Provider-billed causal savings, answer quality, strict tokenizer-backed budgets, complete omitted-path explanations and broader installed lifecycle/version coverage remain open. Native app graphical/accessibility/resource acceptance, Linux and public distribution retain their existing gates. No private client profiles were used and no launch, package publication or release was performed.

## Verification

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo doc --no-deps` passed. The final Rust suite reports **648 passed, 3 ignored across 75 suites**. Python comparison harness: 9 tests passed; acceptance scripts compile and document links resolve. Independent source review found no remaining concrete high/medium blockers; a separate evidence review verified receipt values and current source hashes.

## CLI stability follow-up

Commit `0c484bc` fixes both optimizer paths returning shortened output after an artifact-store failure. New regressions first failed for Claude and OpenCode; after the fix, Claude emits no replacement and OpenCode retains the original. A fresh installation at `/private/tmp/kedvio-cli-recovery-20261111` has SHA-256 `a4593c9e899b77b6bb9e051a6b4dbd85ddcd99e0e1ce9aa72f438f5b7abf6cd5`. The source was built before the commit and matches its recorded source bytes. Full gates pass: **650 passed, 3 ignored across 76 suites**.

[The follow-up receipt](stability-followup.json) retains exact CLI/client versions, hashes, commands and timings. Installed synthetic-client folding/retrieval and Codex guidance checks passed again. The installed generated OpenCode plugin passed supported/unsupported data checks under Node 24.14.0 without relaxing its production 250ms helper deadline. A deliberately slow helper returned the original and was reaped; the observed 284.6ms includes Node startup. This is an installed plugin boundary check, not native-client coverage under every load.

The expanded isolated lifecycle checks cover setup preview, customized-hook refusal and retry, independent output/transcript consent, synthetic retained-version rollback, repair preview and uninstall preserving user settings/source logs. They do not qualify real tool download/update/repair or arbitrary client versions. Public CLI Markdown now lives under `docs/content`; old paths forward to it so frozen plan and historical evidence links remain usable. PLAN.md and app files were checked byte-for-byte unchanged.

The subsequent local benchmark still reports transforming spawned optimizer p95 about **14.1–16.8ms**. Non-document added-over-control p95 was 3.8ms, but total p95 was 6.5ms: this does not close the sub-5ms target. A local diagnostic measured roughly 4ms per dirty `sync_data`; two such writes contribute to artifact persistence cost. No persistence guarantee or target was weakened to claim success. Earlier receipts remain historical results for their original binary, not substituted results for this follow-up.

## Command-output controls

[The isolated output replay](output-comparison.json) compares raw fixture commands, the actual managed RTK 0.49.0 binary, and RTK plus the installed Kedvio recovery candidate. One warm-up and five warm runs were used; no real build or test workload was executed. The exact fixture/executable hashes and required-fact misses are retained.

Serialized warning output was 1,485 bytes raw and 1,185 with either filtered mode. Failing pytest output was 1,318 bytes raw and 430 with either filtered mode. Exit status was preserved in all six rows. All four warning facts survived; RTK omitted the required `tests/test_stream.py:42` location in the pytest case, and Kedvio could not restore it. These two fixtures show **no incremental size reduction from the Kedvio hook after RTK**, with additional invocation time. They do not establish universal filtering usefulness or a savings ranking. Run the original command when exact diagnostics are needed. Headroom/LLMLingua executions and model-answer usefulness remain unqualified.

## CLI source-package boundary

The Cargo include list now limits the source archive to CLI code, assets, Rust tests/fixtures, release history and licenses. The regression check first failed against the broad default archive, then passed with the scoped **314-file** archive. `cargo package --allow-dirty --offline` successfully built the extracted source; every archived source/asset/test/fixture byte and original manifest matched the checkout. This changes archive selection only; app files and PLAN.md remain untouched.

[Package follow-up](package-followup.json) records the archive checksum, dirty VCS provenance and fresh Cargo installation from the extracted archive. Its executable SHA-256 matches the recovery candidate. Installed CLI, production plugin deadline, synthetic lifecycle and MCP/stable-binary checks passed. Final gates report **650 passed, 3 ignored across 76 suites**, with fmt, warnings-denied Clippy and rustdoc clean. Nine comparison-harness tests and release policy/version/preparation fixtures passed. Independent final review found no introduced high/medium blockers.

This is a local candidate, not a release or public-distribution action. The public distribution policy remains disabled. Broader real tool installation/update/repair, the sub-5ms target, model-answer usefulness and provider-billed savings remain unqualified; no app acceptance is implied.

## Real managed-tool lifecycle

[The RTK lifecycle receipt](real-tool-lifecycle.json) qualifies actual installation, repair and removal of the embedded RTK 0.49.0 pin on this Mac, using the packaged CLI in a fresh installation prefix and disposable home. The downloaded archive matched the embedded SHA-256. After deliberately replacing only the disposable RTK binary with a failing executable, repair restored its exact original checksum and version. Removal cleared the owned hook, instructions, receipt and active tool directory, retaining the exact executable in a recovery backup. Both unrelated fixture settings survived.

The same-version update request returned `already_current`; rollback without a receipt-backed previous version returned `rollback_unavailable`. A config edit after reviewing a repair plan caused `stale_plan`, preserving that edit; a newly reviewed repair succeeded. These results do not qualify cross-version updates, real two-version rollback, other tools/platforms/client versions or a live Claude session. The broader lifecycle matrix remains open. PLAN.md, app files, dependency pins and catalog versions remain unchanged.

Full gates passed again: **650 passed, 3 ignored across 76 suites**, with fmt, warnings-denied Clippy and rustdoc clean. The checksum-verified stable executable still has no top-level command absent from this candidate; command presence alone is not full behavioral compatibility. The previously recorded installed behavior comparisons retain their separate scope.

## Version transitions and interrupted management

[The transition receipt](version-transitions.json) records a fresh CLI installation with the same executable checksum, actual catalog RTK installation, cancelled update preserving the older version, update to 0.49.0, rollback to a real 0.48.0 executable, completed replay, re-update and removal retaining both exact binaries. The older upstream archive matched the GitHub release asset SHA-256. Its initial executable/ownership receipt were explicitly seeded test fixtures; this does not qualify an older-version Kedvio installation or arbitrary upgrades. The separate network-opt-in `real_tools.py` harness is reproducible without modifying catalog pins or normal client homes.

The default installed harness now also exercises partial failure and process interruption through a fixture plugin command. Partial/running operations retain the ownership receipt and do not replay the command; after inspection, a fresh reviewed plan succeeds. The interrupted case terminates only the disposable CLI process group. CLI partial outcomes correctly return nonzero; the first harness expectation was corrected to this documented behavior. No production behavior changed. Full gates pass again: **650 passed, 3 ignored across 76 suites**, with fmt, warnings-denied Clippy and rustdoc clean. Broader tool/client/version compatibility remains open.

## Reviewed context usefulness controls

[Three frozen questions](../../../tools/context-comparison/questions.json) define two required files and three reviewed body facts each on the existing pinned Rust/Python/TypeScript source subsets. [Results](context-usefulness.json) compare maps at an estimated 500-token budget and packs at an estimated 12,000-token budget using the unchanged installed candidate. This is file/literal-fact availability, not model-answer quality or an Aider/Repomix ranking. Twelve comparison harness tests pass, including controls that distinguish file presence and unrelated-file text from required fact retention.

All three whole-subset packs contained the required filenames but omitted all three required body facts after skeletonization. Explicitly selecting the two reviewed files retained all nine facts. Those files were supplied by the reviewer; the map did not discover the selection automatically. Global and focused maps each found one of two required Rust files, one of two Python files, and both TypeScript files. Focus alone did not close the missing-dependency gap.

Whole-subset output plus a separate retrieval pack totaled **68,154 / 90,290 / 8,409 bytes** for Rust/Python/TypeScript; initial explicit-file packs totaled **20,348 / 42,936 / 5,683 bytes** with no retrieval needed. Totals include serialized envelopes, use no provider tokenizer and can exceed the initial budget after follow-up. They show the value of reviewed selection on these questions, not universal automatic relevance or savings. Source hashes and reviewed fact baselines are validated before measurement; no provider, private workspace or app was used. The latency target remains open; this candidate has the same executable bytes as the prior persistence profile.

## Shared Headroom compression controls

[Three shared synthetic inputs](shared-compression.json) were actually passed through the connected Headroom MCP compressor/retriever and the installed Kedvio hook. Each has 120 service results and one reviewed outlier; required request ID, status, latency and error text remain together in one output row. Exact original retrieval passed for both transforming mechanisms; Kedvio's unchanged unique-log input needs no retrieval.

Content bytes, raw → Kedvio / Headroom: **18,771 → 6,878 / 5,895** for the JSON table; **7,127 → 543 / 7,127** for the repetitive log; **8,198 → 8,198 / 8,198** for the unique log. Headroom's response reports a protected-input route for both logs; that is an observation about this connected instance and these inputs, not a universal engine limit. The receipt retains complete compressed responses and normalized JSON sizes separately from content sizes. Fifteen comparison controls pass.

The connected Headroom response exposes no implementation version, engine runtime, cold start or dependency footprint. This closes a missing-execution control, not the pinned local deployment/runtime comparison or model-answer evaluation. Headroom token/cost estimates remain opaque response metadata and are not billed savings. LLMLingua is still unavailable pending an isolated model/runtime evaluation; no model downloads, private conversations, app work or publication were performed. The Rust source is unchanged and its latest full gates remain 650 passed, 3 ignored across 76 suites.

Independent final review of `8901b9d..c3ee29a` found no Critical/Important findings and reproduced both installed management recovery cases and all three Kedvio shared-input outputs/retrieval. Captured Headroom sizes, hashes and fact checks agree internally. The reviewer relied on supplied network-installer/full-Rust evidence; its Python run passed 14 controls while the existing `/usr/bin/time -l` control hit the sandbox restriction. The implementer's permission-enabled run passed all 15.

Two minor evaluation-harness issues remain deferred: follow-up scoring considers retrieval alone rather than combining initially retained facts (the current all-or-none cases are unaffected); the shared receipt's generic mechanism string incorrectly calls every Kedvio case TOON, although the repetitive log is folded and the unique log is unchanged. The recorded sizes, replacement flag, fact checks and retrieval results remain valid. Older-version installer compatibility, live client/provider behavior, general answer quality, Headroom local deployment/runtime and LLMLingua effectiveness remain outside this review's demonstrated scope. The latency target remains open.

## Review finding fixes

Both previously deferred harness findings are now fixed. New subprocess-level regressions first reproduced the incorrect mixed-retention result and the incorrect TOON label, then passed after the minimal fixes. Follow-up misses are now limited to facts absent from both the initial and retrieved context. The shared report uses the neutral installed-hook mechanism label; the saved receipt changes that label only, preserving its measured values and historical provenance. All **17 comparison tests** pass. Full Rust gates pass again: **650 passed, 3 ignored across 76 suites**, with fmt, warnings-denied Clippy and rustdoc clean. No production Rust behavior, dependency/catalog pin, PLAN.md or app file changed.

## Final local CLI validation

[The final receipt](wrapup-validation.json) records a fresh installation at `/private/tmp/kedvio-cli-wrapup-20261111`, still SHA-256 `a4593c9e899b77b6bb9e051a6b4dbd85ddcd99e0e1ce9aa72f438f5b7abf6cd5`. Installed CLI recovery, production OpenCode deadline/fallback, interrupted-management recovery, MCP/stable comparisons and isolated Claude 2.1.285/OpenCode 1.18.34/Codex 0.160.0 acceptance passed. Claude/OpenCode folding and exact original retrieval remain qualified; Codex remains guidance-only. Full gates, all 17 comparison tests, the 314-file package boundary, release policy/version/preparation fixtures, documentation checks and frozen PLAN/app hashes passed. Both review findings are resolved.

The final synthetic benchmark still **fails the sub-5ms target**: spawned transforming p95 is 17.03ms for repetitive output, 36.67ms for mixed output and 16.77ms for the npm-tree fixture. Unique/git-status passthrough p95 is 4.84/4.74ms; non-document hook total p95 is 7.22ms and added-over-control p95 is 4.05ms. These are local observations, not client scheduling/cold-cache guarantees; background activity is uncontrolled, so the larger mixed timing does not by itself prove a regression in this unchanged binary. Prior persistence profiling remains relevant. No durability guarantee was weakened and no target revision was approved.

This closes the outstanding review fixes and final local validation pass, **not the complete CLI release gate**. The committed latency requirement remains open. Arbitrary tool/client/version coverage and live-provider/model-quality claims remain unqualified; Headroom deployment/runtime and LLMLingua research remain outside demonstrated results. Public distribution stays disabled and plan completion remains false. No app work, plan edits, version bump, push, release or publication occurred.

## Approved scoped latency closeout — November 12, 2026

After the measured startup/persistence investigation, the user explicitly approved **warm Mac core passthrough p95 ≤10ms and durable transformations p95 ≤50ms**, subject to fresh validation. Original recovery, fail-open behavior and the OpenCode 250ms helper deadline remain required. This is an approved scoped contract change, not an optimization claim or evidence that the historical 5ms requirement was met. PLAN.md remains frozen; this approval governs the scoped acceptance below without rewriting earlier evidence.

[Fresh installed acceptance](approved-latency.json) uses `/private/tmp/kedvio-cli-approved-latency-20261112`; its executable checksum matches the previously qualified candidate. All **12 cases pass**, with three warm-ups and 50 measured processes each, metrics off/on, and reused/distinct artifact IDs for folding and scalar-table encoding. Maximum measured p95 across passthrough/control rows is **4.69ms**; across durable-transform rows it is **15.91ms**. Every transformed invocation retained the fixture's stderr/exit status and recovered its exact original outside the timed interval. Persistence and production Rust source are unchanged. The historical 5ms check remains false in the receipt.

Full gates pass: **650 Rust tests passed, 3 ignored across 76 suites**, fmt, warnings-denied Clippy and rustdoc clean; **5 contract-boundary tests** and **17 comparison regressions** pass. Fresh installed recovery and production OpenCode deadline/fallback acceptance pass. Source packaging remains 314 files; all 30 documentation entrypoints/94 links and fragments and frozen PLAN/app hashes pass. Independent harness review found no findings or important coverage concerns.

This closes the remaining **local CLI performance gate under the approved scope**. Results are fixed warm synthetic fixtures on this Mac, not every-input/cold-cache/native-client scheduling or other-machine guarantees. Broader tool/client/version compatibility, live-provider billing/cache savings, general answer quality, Headroom deployment/runtime and LLMLingua effectiveness retain their explicit qualification limits. Full roadmap completion, app work and public distribution remain outside this closeout; the public-distribution hold stays enabled.
