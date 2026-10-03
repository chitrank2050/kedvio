# Module Map Implementation Plan

Spec: PLAN.md Workspace Context Intelligence contract, Tasks 1.3 and 1.4.
Execution: user authorized implementation inline in the existing checkout.
Goal: verified import dependency edges between workspace source files; deterministic PageRank and a bounded architectural digest.

- [x] Reuse pack traversal via crate-local APIs; scan Rust/TS/JS/Python only, preserve ignore/redaction safety and no metrics/source persistence.
- [x] Implement a lexical token scanner distinguishing comments, strings and punctuation. Extract only static import statements; skip dynamic calls, strings/comments, and unsupported inline Rust module scopes.
- [x] Resolve conventional declared Rust module trees and crate/self/super paths; relative TS/JS files/index candidates; Python package imports within the selected root. Link only unique known targets; no compiler, tsconfig or runtime sys.path claims.
- [x] Rank file nodes with damping 0.85, dangling-node redistribution, up to 100 iterations and 1e-10 convergence. Deduplicate edges, omit self edges, stable path tie ordering.
- [x] Add `map [DIR] --max-tokens N --json --max-file-size BYTES`; default estimated budget 500. Render ranked paths, public declaration headers and import summaries. JSON uses the same bounded selection. Report omitted modules/symbols/imports; fail before stdout if even the minimal useful digest cannot fit. Reuse ceil(UTF-8 bytes/4) estimate.
- [x] Integration tests: Rust and TypeScript centrality; Python packages; aliases and groups; cycles/dangling/disconnected nodes; ambiguous and unresolved imports; strings/comments; ignores/redaction; complete envelope budgets and CLI flags.
- [x] Update plan, roadmap, guide and CLI reference; run fmt, Clippy with warnings denied, full tests, rustdoc; independent code review and fixes.

Rulings: module/file centrality, not symbol-call ranking. Recognized public declarations are lexical summaries. No AST or TOON adoption and no release version changes. No workspace configuration writes. Full graph is available through the library API; stdout is a budgeted digest, including JSON mode.

Validation: 15 map integration tests; full suite 449 passed and 2 ignored. Formatting, Clippy with warnings denied, and rustdoc passed. Independent review findings were fixed and verified.
