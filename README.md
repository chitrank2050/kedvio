# Kedvio

[![CI](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml/badge.svg)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Platform](https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-black.svg)]()

Tool manager and context optimizer for AI coding agents (Claude Code, OpenAI Codex, and OpenCode). It installs tools, sets up MCP servers and hooks, and trims prompt overhead, without running background daemons or proxies.

---

## Quickstart

Install the standalone binary on macOS Apple Silicon:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

Make sure `~/.local/bin` is in your shell `PATH`, then set up your detected agents:

```bash
# Pick your agents and install tools
kedvio setup

# Verify everything is installed cleanly
kedvio doctor
```

If you prefer building from source, see the [build instructions](#building-from-source) below.

---

## How it works

When you give an agent 4 or 5 MCP servers, their tool schemas can easily take up 15,000 to 20,000 tokens before the conversation even starts. On large cloud models that gets expensive; on local models like Qwen 27B running on Apple Silicon, it burns up memory and triggers early context compaction.

Kedvio splits your setup into a minimal core and optional addons:

```text
+-------------------------------------------------------------------------+
|                              Core setup                                 |
|  • Workspace rules in AGENTS.md (surgical reads and concise reasoning)  |
|  • RTK integration to compress noisy shell command output               |
|  • Shell PATH setup and local state ledger                              |
|  • Base prompt footprint: under 1,000 tokens                            |
|  • Zero resident background processes                                   |
+------------------------------------+------------------------------------+
                                     |
                 +-------------------+-------------------+
                 |                                       |
                 v                                       v
    +-------------------------+             +-------------------------+
    |     Optional addons     |             |      Native hooks       |
    |  Enable or disable:     |             |  Fail-open handlers:    |
    |  • Serena (LSP code nav)|             |  • Bash line folding    |
    |  • Context7 (docs)      |             |  • MarkItDown converter |
    |  • Codebase Memory      |             |  • RTK command prefixer |
    +-------------------------+             +-------------------------+
```

Kedvio works as a control plane. It writes format-preserving configuration files and exits. During normal work, your coding agent talks directly to tools over standard input and output. Kedvio is not sitting in the middle.

---

## Comparison

| Feature | Kedvio | Proxies and gateways | Manual configuration |
| :--- | :--- | :--- | :--- |
| Background memory | None (exits immediately) | 100 to 500 MB resident | None |
| Added latency | None (direct stdio) | 10 to 50 ms per request | None |
| Failure handling | Native hooks fail open | Agent hangs if proxy drops | Crashes on bad JSON/TOML |
| Context control | CLI toggles (`kedvio mcp`) | Heuristic truncation | Manual file editing |
| Backups | Automatic backups and rollback | None | Manual backups |
| Telemetry | None | Often connects to remote APIs | None |

---

## Commands

### Setup and diagnostics

```bash
# Interactive setup wizard (detects Claude, Codex, and OpenCode)
kedvio setup

# Scripted setup for CI or headless environments
kedvio setup --client opencode --yes

# Check for missing tools or drifted configurations
kedvio doctor

# Fix drifted symlinks or broken settings
kedvio repair

# View installed tools and client statuses
kedvio status

# Show detected agents on your system
kedvio clients

# Dry-run what setup would do
kedvio plan
```

### Managing addons

Turn heavy MCP tools on or off without editing config files by hand:

```bash
# See which MCP servers are enabled for each client
kedvio mcp list

# Disable Serena to free up roughly 3,000 tokens of LSP schemas
kedvio mcp disable serena

# Enable Serena only for Claude Code
kedvio mcp enable serena --client claude
```

*(You can also use the alias `kedvio addon` instead of `kedvio mcp`.)*

### Token and output savings

```bash
# View local aggregate byte and token savings
kedvio savings

# Include RTK's global command line compression estimates
kedvio savings --include-rtk

# Output JSON for scripts
kedvio savings --json

# Run local benchmarks for hook and ledger latency
kedvio benchmark

# Turn on local aggregate event recording
kedvio metrics enable
```

### Updates and rollback

```bash
# Update tools to catalog-pinned versions
kedvio update

# Roll back a tool if a newer version has issues
kedvio rollback --tool serena

# Remove Kedvio-managed settings and tool binaries cleanly
kedvio uninstall
```

---

## Supported agents

- **Claude Code**: Manages settings in `~/.claude/settings.json`, configures MCP servers, and provides native `PostToolUse` Bash hooks for collapsing repeating lines.
- **OpenCode**: Configures tools in `~/.config/opencode/`, trims redundant Serena tools using the `claude-code` profile, and installs an output optimizer plugin.
- **Codex**: Manages `~/.codex/config.toml` and injects RTK optimization guidelines into workspace `AGENTS.md` files.

---

## Privacy and design rules

- No analytics, cloud accounts, or remote telemetry.
- Metrics are local, opt-in, and only record aggregate byte counts. Prompts, document contents, and credentials are never stored.
- Configuration edits preserve comments and formatting in JSON and TOML files.
- Every install or configuration change creates a backup and can be rolled back.

---

## Documentation

- [Quickstart guide](docs/getting-started/quickstart.md)
- Client guides:
  - [Claude Code](docs/clients/claude-code.md)
  - [OpenCode and local models](docs/clients/opencode.md)
  - [Codex CLI](docs/clients/codex.md)
- [Managing addons](docs/addons/overview.md)
- [Architecture details](ARCHITECTURE.md)
- [Security overview](SECURITY.md)
- [Maintainer release notes](docs/release/maintainer-runbook.md)
- [Index for LLMs (`llms.txt`)](llms.txt)

---

## Building from source

Requirements: macOS 14+ on Apple Silicon with a working Rust toolchain.

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo build --release
```

Run test suite and quality gates:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
```

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
