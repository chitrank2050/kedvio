# Kedvio — Agent & Developer Guidelines

## Public Distribution Hold

GitHub Releases, tags and release/recovery workflows continue during development under the normal release process. The hold applies to making the project public and public package distribution (Homebrew, crates.io and other registries): finish the committed PLAN.md and obtain explicit user public-launch authorization first. Optional TOON/AST evaluations are not committed launch requirements. Keep `.release-policy.toml` public distribution disabled until then; passing tests alone does not lift that hold. CHANGELOG.md remains pipeline-owned.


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
  - Implementation phases belong solely in PR descriptions and milestone plans.
  - Source and test comments must be evergreen: explain *what* the module/test does, its responsibilities, and its behavior.

- **Intra-doc and Lint Requirements**:
  - Codebase enforces `#![warn(missing_docs)]` and `#![forbid(unsafe_code)]`.
  - Every public item (struct, enum, function, module, trait) must have doc comments (`///` or `//!`).
  - Do not use `unwrap()` or `expect()` in production `src/` code. Use structured error handling via `KedvioError`.

## 2. Quality Gates

Before finishing any task or committing changes, all of the following commands must pass with zero errors and zero warnings:

```bash
cargo fmt --check
cargo clippy --all-targets
cargo test
cargo doc --no-deps
```

## 3. Architecture Principles

- **Zero Runtime Overhead**: Kedvio is a single-binary CLI tool manager. It installs and configures tools for clients and exits. It never runs background daemons, proxies, or local servers.
- **Client Configuration Adapters**: All client configuration modifications (Claude Code, Claude Desktop, Codex, OpenCode) must go through the `ClientAdapter` trait and format-preserving utilities (`src/config/json.rs` and `src/config/toml.rs`).
- **Idempotency & Safety**: Always create backups before modifying client configs, perform verify-after-write with retry on config race, and respect install ledger receipts to avoid overwriting user customizations.
- **V2 metrics**: Savings reporting is opt-in, local, aggregate-only, versioned, and fail-open. Never store prompts, documents, transcripts, MCP payloads, command arguments, or credentials.
- **Release scope**: V1 publishes GitHub Releases only. Attestation is guarded for private repositories and becomes a required check only when the repository is public.

## 4. Local Model & Token Efficiency Guidelines

When running local models (e.g. Qwen 27B on Apple Silicon / oMLX / OpenCode), memory bandwidth and context length heavily dictate latency. Agents must adhere to the following token economy rules:

- **Surgical File Reads**: Never read whole files over 150 lines. For OpenCode's `read` tool, ALWAYS specify `offset` and `limit` (e.g. `limit: 100`). Always use `grep` or symbol search to locate the exact code before viewing. Never call `read` on a large file without `offset` and `limit`.
- **Surgical Edits**: Make targeted replacements instead of rewriting entire files. Avoid dumping full file contents into tool arguments.
- **Concise Reasoning (No Monologue)**: Keep pre-action reasoning to 1–2 bullet points. Do not generate lengthy stream-of-consciousness explanations before tool calls.
- **Filter Command Outputs**: Never dump hundreds of lines of command or compiler outputs into the chat. Limit search scopes with specific globs and avoid broad root searches.
- **Fast Execution**: Perform the requested edit, run tests immediately, and stop once verified.
