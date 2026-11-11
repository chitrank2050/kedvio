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
