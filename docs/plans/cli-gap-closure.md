# CLI gap closure before further app expansion

**Historical record.** The approved November 12 CLI-only [release contract](../../PLAN.md) supersedes this document as a release authority. Preserve its original decisions/evidence below; its older requirements and checkboxes are not a second active plan.

Requested November 11, 2026 following the CLI competitive comparison. Work stays on the existing branch. This is a completion ledger, not a public-launch or release authorization. The independent CLI remains the source of app operations.

## Correctness and accounting

Implemented:

- Embedded JSON/JSONC tool metadata compaction now goes through ClientAdapter and the shared syntax-preserving configuration document. Normal dynamic registrations and Codex TOML remain unchanged.
- Original private no-clobber backups and schema-1 path/hash receipts precede mutation. Backup, parse and write failures are errors. Repeated compaction preserves the first original; changing aggressiveness requires restoration first.
- Restore refuses later edits, missing configuration, legacy backups without ownership evidence and incomplete snapshots. Recovery files remain available for manual inspection. An interrupted pre-commit snapshot can be cleared by uncompact when the original still matches.
- Atomic exchange validates the displaced identity/content and attempts safe race recovery. Displaced inodes remain named `.kedvio-compact-recovery-*` beside the configuration because clients can retain writable descriptors after replacement. These files can contain the full original configuration and require deliberate manual cleanup after client writers stop; no automatic pruning is installed.
- Configuration bytes are no longer recorded as output savings. Historical `schema_compact` observations remain in the source ledger but are excluded from savings and dashboard aggregates.
- Regressions cover changed configurations, ignored backup failures, missing ownership, idempotency, ordinary registrations, syntax preservation, size/permission/link bounds and concurrent writes through retained file descriptors.

Validation results and installed-binary provenance belong in the acceptance record, including failures and limitations. Passing source tests alone does not qualify actual clients or a published artifact.

## Installed client qualification

Use disposable homes, state, workspaces and a fixture provider that never forwards requests. Record exact client/binary versions and hashes. Inspect what the next model-facing request contains after each tool result. Qualification is per mechanism, not a universal savings claim.

- Claude Code: verify native Bash output replacement, original error facts, artifact recovery and fail-open behavior. Current official hook documentation supports `updatedToolOutput`; fixture JSON generation alone is insufficient.
- Codex: qualify managed guidance as guidance, not enforced interception. Deliberately forced direct shell commands must not be credited as optimized merely because instructions were configured.
- OpenCode: qualify the installed plugin against the pinned client and its real output boundary; a JavaScript unit call is not installed-client acceptance.
- Keep provider cache accounting, synthetic request serialization and actual billed savings separate. No provider invoice claim is implied by loopback tests.

## Comparative evidence

Extend the existing hash-pinned context-comparison harness instead of inventing a single score across unrelated tasks. Existing six-file results remain historical evidence with their original provenance.

1. Full-source packing: public Rust, TypeScript and Python workspaces with named commits, equivalent file selection, complete serialized token counts and preservation controls; compare Kedvio and Repomix.
2. Command output: compare raw output, pinned managed RTK and additional Kedvio transformations on build/test/log fixtures; preserve errors, exit statuses and original retrieval.
3. Context usefulness: fixed questions and reviewed required facts, including misses and retrieval overhead, before any answer-quality claim.
4. Headroom/LLMLingua: compare shared appropriate inputs and include setup/runtime costs. Missing tools/results remain unavailable, never zero or fabricated.

## Focused context selection

Implemented, with installed acceptance recorded separately:

- Pack now has explicit include/exclude and named-local-commit changed-file selection without bypassing hard traversal exclusions.
- A schema-1 explain manifest reports final selected full/outline/skipped records and estimates without exporting source or writing a destination. It does not enumerate every ignored or otherwise omitted path. Existing bundle serialization and atomic failure behavior are retained.
- Map focus prioritizes explicit files and immediate verified import neighbors using the existing conservative graph. It does not add semantic search or compiler call resolution.
- Evaluate optional named tokenizers and binary/runtime costs; keep the existing estimate labeled as approximate.

## Standalone acceptance and release boundaries

Exercise installed CLI-only setup, update, repair, rollback, removal, consent changes and partial-operation recovery in disposable state. Retain stale-plan/concurrent-edit checks and test the extracted published stable baseline by verified checksum when accessible. Run format, warnings-denied Clippy, the full suite and rustdoc. The app graphical/accessibility/resource matrix, Linux, CI token-budget action and public packaging retain their separate existing requirements.

Status: correctness fixes, focused selection, isolated installed CLI/MCP acceptance, pinned Claude/OpenCode output folding and Codex guidance checks are recorded in [the acceptance report](../evaluations/cli-gap-closure/acceptance.md). Three public-source comparisons now include preservation controls. Complete lifecycle coverage, latency, provider effectiveness and the remaining measured gaps below remain open.

## Benchmark-discovered source correction

The larger source comparison exposed generic sensitive-assignment masking corrupting Python expressions and annotations in three Requests files. Source content now uses literal-boundary screening while configuration/data retain bare-scalar screening. Quoted connection strings remain screened; separate regression cases prevent mixed quotes and comment apostrophes from capturing following code. Pack, map, native source queries and scoped MCP access/verification share the boundary. Exact source preservation is corpus evidence, not parser or universal secret-detection qualification.

## Remaining measured gaps

The existing local benchmark reports transforming optimizer process p95 above the sub-5ms target. That latency target remains open; neither code correctness nor UI readiness closes it. Provider-billed/causal savings, model answer quality, a strict tokenizer-backed CLI budget, complete omitted-path explanations and full real-world lifecycle coverage across every managed tool/client version remain unqualified. Existing native acceptance and public-distribution gates remain separate.
