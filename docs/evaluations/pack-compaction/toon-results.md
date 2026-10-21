# Lossless TOON feasibility results

Decision: **do not reuse the hook encoder as a pack codec; do not adopt general automatic TOON conversion for pack**. The bounded Rust codec deserves a narrower large-table study only if a future proposal explicitly requests one. This is not a claim that TOON never saves tokens.

## Fidelity

The official Rust candidate toon-format 0.7.0 passed 16/16 independently classified supported inputs. Its raw unconstrained decode/re-encode matched 25/30 under our stronger numeric-spelling/member-preservation contract. Five negative controls were duplicate keys, an oversized integer, long decimal precision, exponent spelling and negative zero. Some are deliberately normalizing JSON operations, not upstream codec bugs. They prove why an input classifier must run before conversion, rather than permitting arbitrary JSON through a serde Value.

The current hook's root-array and sole-items-object controls produce an identical header/body: `True`. That output cannot by itself prove original root shape. The audit's scalar hardening remains valuable, but it is not a general reversible codec or conformance certification. In the isolated build, the codec also enables serde_json preserve_order/float_roundtrip for shared dependencies; hook observations are diagnostic, not byte-identical production-hook benchmarks.

Unsupported cases are measured adversarially here, never converted by a production pack path. No fixture/source is modified. Whole-source byte restoration is not claimed; the conservative classifier accepts flat homogeneous root arrays with canonical signed-64 integer tokens and other scalar types, rejects floating numeric forms and duplicates, and retains source member order. Future broader numeric/container support needs separate proof.

## Token gate

The source-only eligible set has 16 cases, including 4 assigned held-out cases. This small authored set is exploratory, not a blind model-quality benchmark. Measured complete single-file envelopes include explicit TOON/4.4 metadata and decoding instructions. Markdown uses a toon fence; original source paths remain .json. Positive values mean savings against minified JSON; negative values mean expansion.

| Format   | Held-out median savings, cl100k_base | Held-out median savings, o200k_base |
| -------- | ------------------------------------ | ----------------------------------- |
| xml      | -20.55%                              | -18.77%                             |
| markdown | -75.61%                              | -70.73%                             |
| json     | -60.94%                              | -60.47%                             |

The proposed >=10% median gate fails independently for both encodings in every format. Selecting only successful files after measuring would conceal eligibility/fallback costs. A future byte/estimated-token runtime guard could decline expansion, but cannot guarantee actual-token improvement on unseen input. We do not add a tokenizer dependency to the production binary.

A single 100-row case demonstrates why this is a scoped decision rather than a blanket rejection of the format:

| Format   | Minified JSON tokens | TOON tokens | Savings (cl100k_base) |
| -------- | -------------------- | ----------- | --------------------- |
| xml      | 3520                 | 1054        | 70.06%                |
| markdown | 1424                 | 1058        | 25.70%                |
| json     | 1635                 | 1075        | 34.25%                |

One large favorable table cannot justify automatic conversion across fixtures/configuration generally. Per-file instructions are intentionally counted here; amortizing a shared bundle instruction could improve a future multi-file design and must be measured rather than inferred. Original pretty JSON is also in raw results so whitespace-removal gains remain visible separately from TOON gains.

## Deliberate stopping point

The general conversion proposal failed its usefulness gate. Official conformance fixtures, broad property testing, integrated redaction/budget/atomic-write behavior, integrated memory/binary costs and paired agent interpretation were therefore not completed. They remain conditional prerequisites for a **new** adoption proposal, not dangling v0.3 release tasks. There were no paid model calls, private prompts, host config changes or production conversion changes.

[Raw results](results.json), [baseline and versions](baseline.md), [closure and reopening rules](decisions.md).
