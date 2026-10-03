# Workspace Pack Implementation Plan

Goal: ship `kedvio pack` as a deterministic, transient Rust bundler.
Spec: PLAN.md, Workspace Context Intelligence implementation contract.
Execution: user authorized takeover and inline implementation in the existing checkout.

- [x] Replace draft traversal with Git-compatible `ignore` matching: local .ignore over .gitignore, .kedvioignore highest, nested rules; no parent/global/exclude files. Hard-exclude .git, all symlinks and resolved output. Default generated directories overridable by explicit unignore of directories and children.
- [x] Redact entire private key blocks, supported provider token prefixes, Bearer tokens and bounded sensitive assignments; handle JSON escaped strings without altering unrelated data.
- [x] Reuse in-memory lexical outline API on redacted source only. Fold recognized source languages, secondary before entrypoints, largest first with stable path ties. Never fold data/configuration files.
- [x] Emit escaped XML, collision-safe Markdown fences and JSON with path/content/mode/estimated content tokens. Budget final serialized output using ceil(UTF-8 bytes / 4), explicitly approximate. Fail with empty stdout and unchanged destination when impossible.
- [x] Replace destinations via exclusive randomized sibling temporary files, validate before writes; reject symlink destinations. Include size-skip markers; bounded reads; fail on unreadable text rather than silently producing incomplete output.
- [x] Wire CLI flags, add command and adversarial regression tests, update guides, plan and roadmap without changing release version.
- [x] Run fmt, clippy with warnings denied, tests and rustdoc. Independent review and fix material findings.

Review focus: nested ignores, escaped/multiple credentials, XML content and Markdown fence injection, low budgets preserving output, symlink/self inclusion.

Validation: source/API mismatch observed before changes; adversarial regressions observed failing before corrections. Independent review findings fixed and verified. Format, Clippy (warnings denied), integration tests and rustdoc checked. Full suite: 434 passed, 2 ignored across 47 suites. All four repository quality gates passed; git diff --check passed. Repository smoke check: 77 files, 38 outlines, 63,404 estimated tokens within a 64,000 budget; 32,000 fails closed.

Rulings: automatic TOON and map remain separate work; development version remains unchanged. Build directly in the user-authorized existing draft checkout. Token heuristic is UTF-8 bytes/4; source reduction is best effort, with unsatisfied budgets returning an error.
