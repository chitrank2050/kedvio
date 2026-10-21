# Syntax-outline feasibility results

Decision: retain lexical production behavior in the v0.3 contract; select **Syn for a potential Rust-only integration proposal**, not an adopted parser or a new release feature.

## Results

| Engine      | Exact reviewed top-level spans | Required malformed fallback | Median of per-file p95 probe times |
| ----------- | ------------------------------ | --------------------------- | ---------------------------------- |
| lexical     | 14/37                          | 0/3                         | 2.291 µs                           |
| syn         | 37/37                          | 3/3                         | 11.875 µs                          |
| tree-sitter | 34/37                          | 3/3                         | 10.959 µs                          |

Each parser timing has five warmups and thirty measured calls on a tiny source string; parser construction/extraction and JSON result construction are included, process startup and file reads excluded. This is not full-pack p95. All ten literal/comment closing-brace cases reproduce lexical span failures. The corpus is intentionally adversarial; 14/40 must not be advertised as general lexical accuracy or compared to an unrelated repository corpus.

The Tree-sitter adapter's three differences are leading attributes, doc comments and cfg attributes. These are adapter span-aggregation omissions, not proof that Tree-sitter cannot parse the declarations. Syn matches this narrow corpus, including opaque top-level macros/modules/impls and full-source fallback signals. It does not expand macros or check types. Neither probe establishes complete nested declaration or signature preservation.

## Resource observations

| Probe feature build | Stripped bytes | Delta from probe baseline | Single-process peak RSS bytes |
| ------------------- | -------------- | ------------------------- | ----------------------------- |
| baseline            | 353,104        | +0                        | 5,668,864                     |
| syn                 | 735,808        | +382,704                  | 6,144,000                     |
| tree-sitter         | 1,527,632      | +1,174,528                | 6,275,072                     |

These are probe binaries, not Kedvio release executable deltas. RSS samples use one small macro-invocation input; they are not p95 or a stress bound. Tree-sitter brings native C runtime/grammar build inputs; Syn is the simpler Rust-only path for this specific initial scope. Forbid-unsafe in Kedvio/probe source does not audit transitive implementation safety.

## Why production adoption is not closed as “passed”

The small span probe supports a candidate choice, but required nested/signature goldens, redacted-input integration, full-pack budget/determinism/fallback behavior, integrated release costs and supported-target builds remain unqualified. Adding a parser now would expand the accepted lexical v0.3 scope without those tests. The [closure decision](decisions.md) accepts that existing documented limitation and defines a finite reopening condition; it does not claim an AST implementation was completed.

Raw per-case observations and expected spans: [results.json](results.json). See [baseline](baseline.md) for exact versions and limitations.
