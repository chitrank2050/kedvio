# Pack evaluation corpus

All 70 fixtures are synthetic, authored for this evaluation under the repository license; none contains private workspace content. The manifest records SHA-256, provenance, development/held-out assignment and expected source spans or full-source fallback. Do not regenerate expectations from candidate parser output.

The 40 Rust snippets have manually specified top-level spans, including leading declaration attributes/doc comments. Ten distinct literal/comment cases reproduce the lexical closing-brace problem. The final three inputs deliberately require parser fallback. Declarations inside modules/impls/traits are opaque in this initial top-level probe; signatures and nested declaration coverage remain unqualified. Forty files do not imply broad four-language accuracy.

The 30 JSON cases include supported flat tables and adversarial/unsupported shapes. The evaluator deliberately runs the codec on unsupported inputs to expose precision/ordering/root problems; this is not a production conversion classifier. Its independent Python comparator retains numeric lexemes, duplicate members and member order. A valid JSON codec may intentionally normalize some of these; that still fails this evaluation's stronger preservation contract.

The held-out label is frozen for reproducibility, but these cases have been inspected by the evaluator author. They are not a blind external benchmark. No default promotion can rely on this corpus alone.
