# Kedvio — Agent & Developer Guidelines

Guidelines and rules for AI agents and developers working on the Kedvio codebase.

<!-- BEGIN KEDVIO MANAGED -->

When running verbose CLI commands such as `cargo test`, `cargo clippy`,
`git status`, or `pytest`, prefix them with `rtk` when the local installation
supports it (for example, `rtk cargo test`).

For files over 150 lines, run `kedvio outline <path>` to inspect symbol signatures
and line number ranges before full file read.
<!-- END KEDVIO MANAGED -->

## 1. Documentation and Comment Rules

- **No Milestone or Phase Numbers in Code**:
  - Never mention temporary plan phase numbers (e.g. `//! Phase 7 tests:`, `// Phase 2 implementation`, `Phase 4 linter`) in source code, docstrings, or test module headers.
  - Implementation phases belong solely in PR descriptions.
  - Source and test comments must be evergreen: explain _what_ the module/test does, its responsibilities, and its behavior.

- **Intra-doc and Lint Requirements**:
  - Codebase enforces `#![warn(missing_docs)]` and `#![forbid(unsafe_code)]`.
  - Every public item (struct, enum, function, module, trait) must have doc comments (`///` or `//!`).
  - Do not use `unwrap()` or `expect()` in production `src/` code. Use structured error handling via `KedvioError`.

## 2. Quality Gates

Runtime, configuration, installer, catalogue, dependency and release-control changes require all of the following commands with zero errors and zero warnings before completion. Documentation-only changes require formatting and local link/fragment checks. Run focused regressions while implementing and all required gates on the final versioned candidate. Evidence may be reused only when its applicable executable/source/build inputs are unchanged; changed behavior requires fresh affected checks.

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
```

### Local phase acceptance

For changed runtime behavior, use a fresh installation prefix and state and test that installed binary in addition to automated tests. Verify its executable path, version and build provenance; do not substitute a target/debug run. Preserve existing client configurations and conversations. Record exact client/binary versions, commands, outcomes and limitations in the PR. Check relevant behavior against checksum-verified published stable. Use fresh isolated client homes/sessions by default; existing private conversations require explicit permission. A fixture API qualifies serialization/integration, not provider billing. Record isolated-state Mac acceptance separately from clean Apple Silicon runner installation and pinned native-client qualification. Do not repeat unchanged qualification or create a new receipt for every documentation fix.

## 3. Architecture Principles

- **Process boundaries**: Ordinary CLI work and hooks exit after completion. Opt-in MCP mode is an explicit client-launched stdio child with session lifetime and active memory usage. Never install a Kedvio detached daemon, HTTP/socket listener or in-path proxy. The one third-party exception is Codebase Memory 0.10.8: keep it outside the recommended bundle, and disclose its detached local daemon before apply. This does not allow a daemon in Kedvio core.
- **Client Configuration Adapters**: All client configuration modifications (Claude Code, Claude Desktop, Codex, OpenCode) must go through the `ClientAdapter` trait and format-preserving utilities (`src/config/json.rs` and `src/config/toml.rs`).
- **Idempotency & Safety**: Always create backups before modifying client configs, perform verify-after-write with retry on config race, and respect install ledger receipts to avoid overwriting user customizations.
- **V2 metrics**: Savings reporting is opt-in, local, aggregate-only, versioned, and fail-open. Never store prompts, documents, transcripts, MCP payloads, command arguments, or credentials.
- **Releases**: GitHub Releases are the delivery channel. Release notes are generated from commits; do not edit CHANGELOG.md by hand. Keep `public_distribution` in `.release-policy.toml` false until a maintainer turns on Homebrew or crates.io.
- **Claims**: State measurements only with their workload and method. Do not claim a general percentage saved, lower bills, guaranteed cache hits or detection of every secret.

## 4. Local Model & Token Efficiency Guidelines

When running local models (e.g. Qwen 27B on Apple Silicon / oMLX / OpenCode), memory bandwidth and context length heavily dictate latency. Agents must adhere to the following token economy rules:

- **Surgical File Reads**: Never read whole files over 150 lines. For OpenCode's `read` tool, ALWAYS specify `offset` and `limit` (e.g. `limit: 100`). Always use `grep` or symbol search to locate the exact code before viewing. Never call `read` on a large file without `offset` and `limit`.
- **Surgical Edits**: Make targeted replacements instead of rewriting entire files. Avoid dumping full file contents into tool arguments.
- **Concise Reasoning (No Monologue)**: Keep pre-action reasoning to 1–2 bullet points. Do not generate lengthy stream-of-consciousness explanations before tool calls.
- **Filter Command Outputs**: Never dump hundreds of lines of command or compiler outputs into the chat. Limit search scopes with specific globs and avoid broad root searches.
- **Fast Execution**: Perform the requested edit, run tests immediately, and stop once verified.

## 5. PR Decision Review

Before creating or updating a PR, challenge the decisions introduced by its final diff:

- What concrete problem does it solve, and is this the smallest sufficient scope? Remove machinery added only to manage our own complexity.
- Which claims are proven by current source/tests, and which remain assumptions or deferred gates? Distinguish estimates, missing data and compatibility evidence.
- What happens on malformed/adversarial input, partial failure, retry and concurrent changes? Check privacy, resource bounds, preservation and rollback where applicable.
- Do focused tests exercise those failure cases, do required quality gates pass, and do docs match the actual behavior?

Record the relevant conclusions, evidence and remaining limitations in the PR description. Scale review to the change; do not add unrelated features, generic checklists or approval stages. Obtain an independent review for substantial behavior changes and fix important findings before requesting merge.
