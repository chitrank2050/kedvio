# Contributing to Kedvio

Thanks for helping. Read [ARCHITECTURE.md](ARCHITECTURE.md) before you change code. For anything larger than a small fix, open an issue first so we can agree on the approach.

## Prerequisites

- **Rust**: Stable toolchain. The minimum supported compiler is declared in [Cargo.toml](Cargo.toml).
- **Formatting tools**: Node.js 24+ with npm/npx for Markdown, and Python 3 for the standard-library JSONL helper (development only). The Rust project needs no npm install; only the documentation site does.
- **Target Platform**: macOS on Apple Silicon (`aarch64-apple-darwin`).
- **Git Hooks**: [Lefthook](https://github.com/evilmartians/lefthook) (optional but recommended for automated local linting).
- **Dependencies**: The dependency set is intentionally lean (`clap`, `serde`, `reqwest`/`rustls`, etc.). Do not add new external dependencies without prior discussion.

## Set up

```bash
# Clone the repository
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio

# Install git hooks (linting and commit format; gitleaks and zizmor too, if you have them)
lefthook install

# Run the full quality verification suite
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
cargo build --release
python3 -m unittest discover -s scripts/format -p 'test_*.py'
sh scripts/format/content.sh --check
```

[Local development](docs/development/local-cargo.md) explains how to run or install a build from your checkout. The [acceptance tests](docs/development/acceptance.md), the rules for the [MCP server](docs/development/mcp-server.md), [transcripts](docs/development/transcripts.md) and [JSON interface](docs/development/management-interface.md), and the [release steps](docs/release/maintainer-runbook.md) are in `docs/` too.

## Documentation

User documentation lives in `docs/content`. [Working on the documentation](docs/development/writing-docs.md) has the writing rules and how to preview the site. If you change a command, change its page in the same pull request.

## Formatting

Run `sh scripts/format/content.sh --write` to fix Markdown layout and compact JSONL records, then `sh scripts/format/content.sh --check` to check Markdown formatting/lint and JSONL formatting. Lefthook checks staged Markdown/JSONL without rewriting files; the dedicated `Content Formatting` workflow runs on PRs and main pushes, including documentation-only changes.

Markdown uses `npx --yes prettier@latest` and `npx --yes markdownlint-cli@latest`. These intentionally follow the publishers' latest stable tags rather than pinned versions; upstream releases may change formatting or lint results. Packages are cached by npm, not installed as project dependencies. Prose wrapping is preserved and embedded code formatting is disabled. Byte-sensitive test fixtures and the installed skill template are excluded explicitly in the ignore files.

The JSONL formatter changes only insignificant whitespace and line endings. It preserves numeric spelling, duplicate keys, escapes and record order; it does not parse-and-reserialize values. Default discovery checks Git-tracked `.jsonl`/`.ndjson` files. For an individual file, run `python3 scripts/format/jsonl.py --check -- path/to/file.jsonl` (or `--write`). Invalid UTF-8, BOMs, blank records and malformed JSON reject without replacing that file. Intentionally malformed/byte-sensitive fixtures require an exact repository-relative entry and explanation in `.jsonlformatignore`; ordinary valid fixtures stay checked.

## Checks before a pull request

Run these before opening a pull request, with zero errors and zero warnings. CI runs most of them again when the files they cover change:

- [ ] `python3 -m unittest discover -s scripts/format -p 'test_*.py'` and `sh scripts/format/content.sh --check`
- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test` (all unit, integration, and fixture tests)
- [ ] `cargo doc --no-deps` (must build without broken intra-doc links or missing docs)
- [ ] `#![forbid(unsafe_code)]` is strictly honored across all crates
- [ ] `#![warn(missing_docs)]`: Every public struct, enum, function, module, and trait must have doc comments (`///` or `//!`)
- [ ] No `unwrap()` or `expect()` in production `src/` code (use structured error handling via `KedvioError`)
- [ ] No temporary plan phase or milestone numbers in code, comments, or docstrings

## Rules for changes

1. **Nothing stays running**: Commands do their work and exit. Don't add a daemon, a proxy or a network listener. `kedvio serve` runs only while the client that started it is connected.
2. **Format-Preserving Client Adapters**: Client configuration edits must preserve comments, formatting, and unrelated user fields using `src/config/json.rs` and `src/config/toml.rs`.
3. **Idempotency & Safety**: Back up to the `backups` folder before modifying client configuration files. Operations must be safe to re-run and verifiable via `kedvio doctor`.
4. **Fail-Open Hooks**: Any hook or wrapper (e.g. MarkItDown converter, Claude Code Bash output folding) must fail open under timeouts or unexpected input to avoid blocking the agent's work.
5. **Local & Private Metrics**: All metrics are aggregate-only, opt-in, versioned, and fail-open. Never store or transmit raw prompts, documents, transcripts, MCP payloads, command arguments, or credentials.

## Adding an agent or a tool

### An agent

1. Implement the `ClientAdapter` trait in `src/clients/<client>.rs`.
2. Implement detection, capability discovery, config backup, tool/hook registration, and verification.
3. Use format-preserving config helpers. Never clobber existing user customizations.
4. Add comprehensive test fixtures in `tests/fixtures/` and integration tests in `tests/`.

### A tool

1. Add an entry to `assets/catalog.toml` with a pinned version, download URL, and SHA-256 checksum (never use `latest`).
2. Implement installation, removal, health verification, and rollback in `src/integrations/<tool>.rs`.
3. Register the integration in the catalog loader and doctor/repair diagnostics.
4. Add integration test coverage including bad-checksum and rollback scenarios.

## Commits and pull requests

### Branch names

- Features: `feat/<description>`
- Bug fixes: `fix/<description>`
- Documentation: `docs/<description>`
- Maintenance: `chore/<description>`

### Commit messages

Kedvio strictly follows [Conventional Commits](https://www.conventionalcommits.org/):

```text
feat(clients): add support for new agent client
fix(state): handle concurrent lock release safely
docs(readme): add installation guide
chore(deps): update rust dependencies
```

Lefthook validates commit messages locally via `git-hygiene`.

### Open a pull request

1. Open a PR against the `main` branch.
2. Fill out the [Pull Request Template](.github/PULL_REQUEST_TEMPLATE.md).
3. Ensure all CI status checks are passing.

## License

By contributing, you agree that your contributions are licensed under Kedvio's dual license:

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)

You keep the copyright to your work. Please only send work you have the right to share, which may mean asking your employer first.
