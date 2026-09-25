# Kedvio

[![CI](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml/badge.svg)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

> Local-first tool manager for AI coding agents. Install and maintain MCP servers, plugins, skills, and hooks across Claude, Codex, and OpenCode — without a runtime proxy.

**Kedvio is a control plane.** It sets up your tools, configures your agents, and gets out of the way. It does not run a daemon or proxy MCP traffic. Managed hooks run only for their configured events; optional metrics recording runs asynchronously.

## Why Kedvio

- **No always-on overhead** — no proxy, daemon, or gateway
- **No external runtime prerequisites** — Kedvio manages Python and Node for installed tools
- **Fully reversible** — every change is tracked, backed up, and can be rolled back
- **Privacy-first** — no telemetry, no cloud, no accounts
- **Single binary** — download the GitHub Release archive and verify its checksum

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
# Download a published Apple Silicon release and verify its checksum.
VERSION=0.1.0
WORK_DIR="$(mktemp -d)"
ARCHIVE="kedvio-aarch64-apple-darwin.tar.gz"
RELEASE_URL="https://github.com/chitrank2050/kedvio/releases/download/v${VERSION}"
curl -fL "${RELEASE_URL}/${ARCHIVE}" -o "${WORK_DIR}/${ARCHIVE}"
curl -fL "${RELEASE_URL}/${ARCHIVE}.sha256" -o "${WORK_DIR}/${ARCHIVE}.sha256"
EXPECTED="$(awk '{print $1}' "${WORK_DIR}/${ARCHIVE}.sha256")"
ACTUAL="$(shasum -a 256 "${WORK_DIR}/${ARCHIVE}" | awk '{print $1}')"
test "${EXPECTED}" = "${ACTUAL}"
tar -xzf "${WORK_DIR}/${ARCHIVE}" -C "${WORK_DIR}"
mkdir -p "$HOME/.local/bin"
install -m 0755 "${WORK_DIR}/kedvio" "$HOME/.local/bin/kedvio"

# These commands use the downloaded release binary installed above.
kedvio setup
kedvio doctor
```

Ensure `~/.local/bin` is on your `PATH`. Homebrew distribution can be restored
after the tap and release automation are ready for public distribution.

### Prerequisites

- macOS 14+ on Apple Silicon
- Claude Code and/or Codex installed
- Internet during first setup

That's it. No Python, Node, Docker, or anything else.

This quick start installs the published release. To run from source or install a
local Cargo build during development, use the [Local Cargo Workflow](docs/development/local-cargo.md).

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
kedvio setup        # Select detected clients, then install + configure tools
kedvio status       # Show current state
kedvio doctor       # Check for drift and broken components
kedvio repair       # Fix broken or drifted components
kedvio update       # Update tools to pinned catalog versions
kedvio rollback     # Revert a tool to a previous version
kedvio uninstall    # Remove only Kedvio-owned changes
kedvio clients      # Show detected agents
kedvio tools        # Show installed tools
kedvio plan         # Preview what setup would do
kedvio benchmark    # Measure local command, hook, ledger, and offline compression paths
kedvio savings      # Show local aggregate savings
```

All CLI commands are the same for a published binary and a Cargo-installed
binary; only the install/run method differs. Developers can also use
`cargo run -- <command>` to run the checkout without installing it. See the
[Local Cargo Workflow](docs/development/local-cargo.md) for exact commands.

Optional features have separate controls: enable/disable local recording with
`kedvio metrics enable` / `kedvio metrics disable`; request RTK's estimates for
one report with `kedvio savings --include-rtk`; and enable/disable the experimental
optimizer with `kedvio optimize enable --client <claude|opencode>` /
`kedvio optimize disable`. Details, reset behavior, and limitations are below.

`kedvio benchmark` is opt-in. It reports p50/p95 timings for `status`, `plan`,
the synthetic MarkItDown non-document path, temporary ledger operations, and an
offline repeated-line shell-output candidate using synthetic repetitive, mixed,
and unique fixtures. The compression benchmark reports byte reduction and
transform latency for synthetic fixtures, not token savings. It does not
install tools or edit client configuration; plan timing includes local client
version checks used by setup planning. The experimental runtime adapter is
available only as an explicit Claude Code opt-in below.

In an interactive terminal, setup starts with detected clients selected; use Space to toggle clients and Enter to confirm. `--client` selects one client directly and keeps scripted setup non-interactive. Canceling the picker makes no changes.

```bash
kedvio plan --client codex
kedvio setup --client codex --dry-run
kedvio setup --client codex --yes
```

## Status

**V1 release process:** run the repository's **Release** workflow with a semantic version such as `0.1.0`. It validates and packages the candidate before creating `v0.1.0`, generates offline categorized notes from Conventional Commits, checks those notes and a changelog fixture, then publishes the GitHub release with a SHA-256 file. The workflow summary records the candidate run ID. If publication fails after tagging, rerun the workflow with the same version, select `recover`, and provide that original candidate run ID; recovery reuses the archived candidate for 90 days and verifies its tag, source commit, and digest before publication.

See the [release recovery and rollback procedure](docs/release/live-acceptance.md#release-recovery-and-rollback) before operating a failed release.

Release artifacts currently target macOS 14+ on Apple Silicon.

### Optional savings reporting

V2 savings reporting is disabled by default and local. Run `kedvio metrics enable`
to opt in; `kedvio metrics disable` stops future writes while keeping existing
events, and `kedvio metrics reset` prompts before deleting stored events. For
non-interactive reset or prune, pass `--yes`. `kedvio metrics prune --before`
removes earlier events using an RFC 3339 UTC cutoff. `kedvio metrics status`
shows the recording setting and stored event count. It records aggregate counts and
metadata only; it does not store prompts, documents, transcripts, MCP payloads,
command arguments, or credentials. Values supplied by a client are labeled
**measured**. Byte counts describe processing volume, not token or billing savings. Savings
remain **unavailable** (`null` in JSON) until a validated output comparison is
available. `kedvio savings --include-rtk` separately asks the managed RTK binary
for its global aggregate summary; RTK token counts are estimates and ignore
Kedvio's report filters. The option is off by default, does not copy RTK command
history into Kedvio, and reports unavailable if RTK cannot respond. Unmeasured
Kedvio token totals are `null`; a measured zero remains `0`. The
report's `ledger_status` distinguishes `missing`, `empty`, `available`, `corrupt`,
`incompatible`, and `unavailable` data. Historical RTK command lengths are
excluded from byte totals. Metrics are versioned, resettable, and best effort;
if reporting fails, agent tools continue unchanged.

The ledger is stored in Kedvio's local application-support directory. Use the
filters on `kedvio savings` to narrow results by source, tool, command category,
client, or ISO-8601 date range. MarkItDown hooks invoke accounting when the
opt-in marker exists and the local `kedvio` binary is available on `PATH` (or via
`KEDVIO_METRICS_BIN`). The recorder runs asynchronously with a one-second watchdog,
so it cannot delay the client hook response. If the first recording fails or times out,
the hook makes one separately bounded attempt to record an aggregate
`recorder_failure` or `recorder_timeout` event; recording that outcome is best effort
when the ledger itself is unavailable. After upgrading Kedvio, rerun setup
for Claude Code to refresh the managed hook. Document sizes are not a token savings
comparison; when opted in, failed document conversion is counted as a fail-open
event without storing the document. New
RTK hooks only rewrite commands and do not record savings because they never see
command output. Existing installed hooks are not changed by rebuilding Kedvio;
the report excludes their legacy RTK lengths as well.

### Experimental output optimization

The experimental optimizer adapters are disabled by default. Enable with
`kedvio optimize enable --client claude` (attaches a native `PostToolUse` Bash hook)
or `kedvio optimize enable --client opencode` (installs a native output plugin in
`~/.config/opencode/plugins/`). Both fold consecutive identical stdout lines only
when the result is smaller. Input is capped at 256 KiB, hooks fail open, and
malformed, unsupported, oversized, or non-reducing output is left unchanged.
It does not intercept MCP, retain original output, run a daemon, or send data
over the network. Disable with `kedvio optimize disable`.

This is an experimental lossy display transformation: repeated lines are
replaced by one line with a repetition count, so review the changed output
before relying on it for exact logs. Byte reductions are not token-savings
claims. Aggregate byte events are sent to the short-lived local recorder only
when `kedvio metrics enable` has separately opted in; recording is best effort,
so a savings report may briefly lag behind a transformed result. The
`kedvio optimize status` command reports the opt-in marker, not Claude's current
hook configuration. Other client adapters remain future work pending
client-specific verification and representative acceptance tests. The terminal
TUI is deferred. Kedvio does not run a daemon, proxy MCP traffic, upload
metrics, or route requests through a cloud service.

### Testing and releases

The repository has three testing layers:

- Rust unit and integration tests for adapters, transactions, archives, hooks,
  metrics, and failure paths.
- macOS Apple Silicon CI plus a portable Linux container job.
- A manually triggered macOS acceptance workflow documented in
  [docs/release/live-acceptance.md](docs/release/live-acceptance.md).

The macOS acceptance workflow is manual-only while this repository is private,
to avoid recurring scheduled usage. GitHub's included private-repository
minutes depend on the account plan, and usage beyond the allowance can be billed.

Releases are GitHub-only for now. The workflow builds and validates one Apple
Silicon archive, writes a SHA-256 checksum, generates release notes with
`git-cliff`, and stores the archive, checksum, and notes as a 90-day candidate
artifact. To recover a failed publication, use `recover` with the original
candidate workflow run ID from its summary; Kedvio verifies the artifact's tag,
commit, digest, and checksum before reusing it. If the original candidate has a
provenance attestation, recovery verifies it against the archive, repository,
and Release workflow identity. Candidates created while attestations are
unavailable are reported as unattested. Recovery does not rebuild or create a
new attestation; the summary identifies the original candidate run.

## Documentation

| Document | Description |
|---|---|
| [PLAN.md](PLAN.md) | V2 roadmap for savings reporting, testing, releases, and optional optimization |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Architecture, design decisions, module structure |
| [SECURITY.md](SECURITY.md) | Security model, threat mitigations, vulnerability reporting |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Development setup, code style, testing guide |
| [Local Cargo Workflow](docs/development/local-cargo.md) | Source runs, local binary installation, opt-in controls, and cleanup |

## Building from source

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo build --release
```

This builds `target/release/kedvio`; it does not install or replace a `kedvio`
command on your `PATH`. For source runs, Cargo installation, opt-in controls,
fresh-state reset, and build-cache cleanup, see the [Local Cargo Workflow](docs/development/local-cargo.md).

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
