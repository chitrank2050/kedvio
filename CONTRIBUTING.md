# Contributing to Kedvio

Thanks for contributing. Kedvio is a control plane for AI agent tooling — see [ARCHITECTURE.md](ARCHITECTURE.md) before making structural changes, and keep [PLAN.md](PLAN.md) updated when work changes scope.

## Prerequisites

- Rust (stable, recent)
- macOS on Apple Silicon (V1 target platform)
- `clap`, `serde`, `reqwest/rustls` and friends are already in the dependency set — don't add new dependencies without a reason

## Getting started

```bash
git clone <repo-url> kedvio
cd kedvio

cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
cargo build --release
```

All five must pass before you open a PR.

## Development workflow

1. Create a branch off `main`: `feat/<topic>` or `fix/<topic>`.
2. Keep changes surgical — one concern per PR where possible.
3. Every mutating code path must go through the transaction engine in `core/` and produce or update a receipt.
4. Client adapters are the only modules that write to client-owned files.
5. No new top-level commands without a PLAN.md entry.

## Code style

- `rustfmt` defaults, enforced in CI.
- `clippy` with `-D warnings`.
- Use `thiserror` for error types; no `unwrap()` in non-test code.
- No comments unless the *why* is non-obvious.

## Testing

- Unit tests live next to the code they test.
- Integration tests go in `tests/`.
- Config-mutation behavior must be covered by tests using fixtures: clean config, existing Claude config, existing Codex config, existing MCP tools, partial install, corrupt state, modified config, missing client, offline mode, bad checksum, upgrade, rollback, uninstall (see [PLAN.md](PLAN.md)).
- Snapshot tests are expected for CLI output (`setup`, `status`, `doctor`, `plan`).

## Adding a managed tool

1. Add an entry to `assets/catalog.toml` with a pinned version and SHA-256 checksum.
2. Add `src/integrations/<tool>.rs` implementing install, uninstall, health check, and rollback steps.
3. Register the integration in the catalog loader and in `commands/`.
4. Add doctor/repair coverage for the new tool.
5. Add tests including the bad-checksum and rollback fixtures.

## Adding a client adapter

1. Add `src/clients/<client>.rs` implementing the adapter trait: detect, version, capabilities, config read, MCP/plugin/hook install+remove, verify.
2. Never write outside the client's own config surface.
3. Preserve user-authored config entries; test against the existing-config fixtures.

## Commit and PR conventions

- Conventional-style commits: `feat: ...`, `fix: ...`, `docs: ...`, `test: ...`, `chore: ...`.
- PRs must pass CI (fmt, clippy, test, release build).
- Link the PLAN.md phase or issue the work belongs to.

## License

By contributing, you agree that your contributions are licensed under the project's dual license (MIT or Apache-2.0), see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
