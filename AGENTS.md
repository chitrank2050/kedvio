# Kedvio — Agent & Developer Guidelines

Guidelines and rules for AI agents and developers working on the Kedvio codebase.

## 1. Documentation and Comment Rules

- **No Milestone or Phase Numbers in Code**:
  - Never mention temporary plan phase numbers (e.g. `//! Phase 7 tests:`, `// Phase 2 implementation`, `Phase 4 linter`) in source code, docstrings, or test module headers.
  - Implementation phases belong solely in [PLAN.md](PLAN.md) and PR descriptions.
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
