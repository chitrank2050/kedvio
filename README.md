# Kedvio

[![CI](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml/badge.svg)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

> Local-first tool manager for AI coding agents. Install and maintain MCP servers, plugins, skills, and hooks across Claude, Codex, and OpenCode — without a runtime proxy.

**Kedvio is a control plane.** It sets up your tools, configures your agents, and gets out of the way. At runtime, tools talk directly to your agent — Kedvio adds zero overhead.

## Why Kedvio

- **Zero runtime overhead** — no proxy, no daemon, no gateway
- **Zero prerequisites** — no Python, Node, npm, uv, or Docker required
- **Fully reversible** — every change is tracked, backed up, and can be rolled back
- **Privacy-first** — no telemetry, no cloud, no accounts
- **Single binary** — one `brew install` and you're done

## What it manages

| Tool | Integration | What it does |
|---|---|---|
| **MarkItDown** | Hook / Instructions | Convert PDF, DOCX, PPTX, XLSX to Markdown for agents |
| **Context7** | MCP (stdio) | Library documentation lookup |
| **Serena** | MCP (stdio) | Code-aware LSP assistant |
| **Codebase Memory** | MCP (stdio) | Persistent codebase knowledge graph |
| **Ponytail** | Plugin (native) | Prompt history and session management |
| **RTK** | Hook / Instructions | Reduce verbose shell output before an agent reads it |

## Supported agents

- Claude Code
- Claude Desktop
- Codex CLI
- Codex App
- OpenCode

## Quick start

```bash
# Install
brew install chitrank2050/tap/kedvio

# Set up everything
kedvio setup

# Check health
kedvio doctor
```

### Prerequisites

- macOS 14+ on Apple Silicon
- Claude Code and/or Codex installed
- Internet during first setup

That's it. No Python, Node, Docker, or anything else.

## How it works

```text
SETUP                          RUNTIME

  Kedvio                       Claude / Codex
    │                              │
    ├── download runtimes          ├── Context7     (direct MCP)
    ├── install tools              ├── Serena        (direct MCP)
    ├── configure clients          ├── Codebase Memory (direct MCP)
    ├── register MCP entries       ├── MarkItDown    (hook)
    └── install plugins            └── Ponytail      (plugin)
                                        │
  Kedvio is NOT running.          Kedvio is NOT running.
```

## Commands

```bash
kedvio setup        # Detect agents, install + configure all tools
kedvio status       # Show current state
kedvio doctor       # Check for drift and broken components
kedvio repair       # Fix broken or drifted components
kedvio update       # Update tools to pinned catalog versions
kedvio rollback     # Revert a tool to a previous version
kedvio uninstall    # Remove only Kedvio-owned changes
kedvio clients      # Show detected agents
kedvio tools        # Show installed tools
kedvio plan         # Preview what setup would do
kedvio savings      # Show local aggregate savings
kedvio savings --json
kedvio savings --source rtk --tool rtk --category cargo
kedvio savings --client codex --since 2026-09-01T00:00:00Z
```

Setup can target one client and can be previewed without changes:

```bash
kedvio plan --client codex
kedvio setup --client codex --dry-run
kedvio setup --client codex --yes
```

## Status

**V1 release process:** run the repository's **Release** workflow with a semantic version such as `0.1.0`. It validates and packages the candidate before creating `v0.1.0`, generates Keep-a-Changelog-style notes from Conventional Commits, and publishes the GitHub release with a SHA-256 file. If publication fails after tagging, rerun the workflow with the same version and `recover`; it verifies the existing asset instead of replacing it.

Release artifacts currently target macOS 14+ on Apple Silicon.

### Optional savings reporting

V2 savings reporting is opt-in and local. It records aggregate counts and
metadata only; it does not store prompts, documents, transcripts, MCP payloads,
command arguments, or credentials. Values supplied by a client are labeled
**measured**. Values derived from bytes or tokenizers are labeled **estimated**
and are not billing-accurate. Metrics are versioned, resettable, and best effort;
if reporting fails, agent tools continue unchanged.

The ledger is stored in Kedvio's local application-support directory. Use the
filters on `kedvio savings` to narrow results by source, tool, command category,
client, or ISO-8601 date range. RTK and MarkItDown hooks invoke accounting only
when the recorder is available; the original hook path remains fail-open.

The V2 optimizer and terminal TUI are deferred. Kedvio does not run a daemon,
proxy MCP traffic, upload metrics, or route requests through a cloud service.

### Testing and releases

The repository has three testing layers:

- Rust unit and integration tests for adapters, transactions, archives, hooks,
  metrics, and failure paths.
- macOS Apple Silicon CI plus a portable Linux container job.
- A scheduled/manual macOS acceptance workflow documented in
  [docs/release/live-acceptance.md](docs/release/live-acceptance.md).

Releases are GitHub-only for now. The workflow builds and validates one Apple
Silicon archive, writes a SHA-256 checksum, generates release notes with
`git-cliff`, and supports `recover` mode when publication needs to be retried.

## Documentation

| Document | Description |
|---|---|
| [PLAN.md](PLAN.md) | V2 roadmap for savings reporting, testing, releases, and optional optimization |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architecture, design decisions, module structure |
| [SECURITY.md](SECURITY.md) | Security model, threat mitigations, vulnerability reporting |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Development setup, code style, testing guide |

## Building from source

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo build --release
```

### Running the local build

Use `cargo run --` to run Kedvio directly from the checkout without installing
the binary globally:

```bash
# Preview setup for one client
cargo run -- plan --client codex

# Install and configure one client
cargo run -- setup --client codex --yes

# Verify clients, runtimes, tools, hooks, and configuration
cargo run -- doctor
cargo run -- status

# Remove Kedvio-managed state safely
cargo run -- uninstall --dry-run
cargo run -- uninstall --yes
```

To start completely fresh, remove Kedvio's local application data after
uninstalling:

```bash
rm -rf "$HOME/Library/Application Support/Kedvio"
```

This deletes Kedvio's local runtimes, tools, cache, receipts, backups, logs,
state, and metrics. It does not remove Claude, Codex, or OpenCode themselves.

Cargo build artifacts are separate from Kedvio state. Remove them when you need
disk space:

```bash
du -sh target
cargo clean
```

`cargo clean` deletes compiled dependencies, debug data, test binaries, and
incremental artifacts under `target/`; it does not delete source files or
Kedvio's application data.

### Development

```bash
cargo fmt --check           # Formatting
cargo clippy --all-targets -- -D warnings # Linting
cargo test                  # Full test suite
cargo doc --no-deps         # Documentation build
cargo deny check            # License + security audit
```

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
