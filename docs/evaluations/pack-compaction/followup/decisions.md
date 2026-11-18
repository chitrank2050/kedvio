# Targeted compaction follow-up

Observed 2026-11-02. This explicitly reopens the nested Rust signature and large homogeneous table questions, following the user's approval of competitive priorities 1–4. Historical evidence and production behavior remain unchanged.

## Rust outlines

The isolated Syn adapter now walks inline modules, traits and impls for function signatures, preserving source spelling, attributes/docs, visibility, generics and where clauses. Four Rust tests cover nested declarations, exact Unicode-column slicing, malformed already-redacted fallback and opaque macro behavior/determinism. Independent review caught a character-column/byte-offset mismatch; exact return-type and preceding-body exclusion goldens failed before the correction and passed afterward. It does not expand macros, extract all declaration kinds, resolve types or distinguish impl identities semantically. Bodies are omitted only using parsed body delimiters.

Decision: **retain lexical production outlines**. The new function-level experiment closes a concrete gap in the earlier top-level span probe, but complete declaration coverage, integrated pack costs, representative repositories and supported-target qualification remain open. This is not a production AST option or a compiler-level graph.

## Large-table TOON

The deterministic seed-61102 generator produced 100 homogeneous flat tables (2–200 rows) with nulls, booleans, numeric/string distinctions, escaping, Unicode and signed integers. All 100 eligible inputs passed an independent round-trip comparator. Seven unsafe shape/numeric controls were rejected before codec selection. The same original/minified/TOON complete envelopes were measured in XML, Markdown and JSON with tiktoken 0.12.0 and both encodings. Reproduction and case hashes are in [the manifest](manifest.json) and [raw records](results.json).

Against minified JSON inside XML, the median token reduction was **63.48% with cl100k_base and 63.71% with o200k_base**, including the probe's format labels and instruction text. All 100 eligible synthetic XML cases improved. These large repetitive tables are intentionally favorable; this does not reverse the earlier broader held-out corpus result or establish a general JSON savings percentage.

Decision: **large flat tables remain a promising targeted candidate; no production adoption in this delivery**. Official conformance, independent model reconstruction, representative real/public table workloads, an explicit runtime eligibility/selection policy and integrated redaction/budget/metadata costs are not qualified by generated round trips. Non-eligible data must retain its original representation. No app control advertises an unqualified codec.

## Reproduction and remaining scope

Run the isolated crate's locked all-features tests and release build, then `python3 tools/pack-evaluation/followup.py --binary tools/pack-evaluation/target/release/kedvio-pack-evaluation --output /private/tmp/followup.json` using the pinned tokenizer environment. Seven Python guard/comparator tests cover this and the earlier harness. Probe subprocess timings and binary size are recorded as research measurements, not integrated production pack costs. No model/provider request was made.

This is a measured decision closure for this delivery. A future adoption proposal must satisfy the specific missing gates above; it has no automatic release target. Broader language semantics and additional IDE integrations remain outside scope.
