<div align="center">
  <h1>Kedvio</h1>
  <p>
    <!-- Project Health & Status -->
    <a href="https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?style=for-the-badge" alt="CI Status">
    </a>
    <img src="https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-black?style=for-the-badge" alt="Platform">
    <img src="https://img.shields.io/badge/Runtime-0%20Daemons%20%7C%200%20MB%20RAM-success?style=for-the-badge" alt="Runtime Overhead">
    <img src="https://img.shields.io/badge/Security-Gitleaks-success?style=for-the-badge" alt="Security: Gitleaks">
    <img src="https://img.shields.io/badge/Hooks-Lefthook-blueviolet?style=for-the-badge" alt="Hooks: Lefthook">
    <img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue?style=for-the-badge" alt="License">
    <br/>
    <br/>
    <a href="https://ko-fi.com/D1D71U581P" target="_blank">
      <img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Buy me a coffee at ko-fi.com">
    </a>
    <br/>
    <br/>
    <a href="./CONTRIBUTING.md"><b>Contributing</b></a> •
    <a href="./SECURITY.md"><b>Security</b></a> •
    <a href="./ARCHITECTURE.md"><b>Architecture</b></a> •
    <a href="./CHANGELOG.md"><b>Changelog</b></a>
  </p>
</div>

---

Kedvio sets up and manages CLI tools, MCP servers, and hooks for Claude Code, Codex, and OpenCode on macOS Apple Silicon. It trims token-heavy tool definitions, rewrites verbose terminal output, and gets out of the way.

> [!IMPORTANT]
> Kedvio is a control plane, not a daemon. It updates your client configs, installs tools, and exits. When your agent runs, it talks directly to tools over standard I/O. Kedvio does not sit in the middle.

---

## Technical specification

| Spec                 | Detail                                                                |
| :------------------- | :-------------------------------------------------------------------- |
| **Platform**         | macOS 14+ on Apple Silicon (`aarch64-apple-darwin`)                   |
| **Toolchain**        | Compiled Rust static binary                                           |
| **Supported agents** | Claude Code CLI, OpenAI Codex CLI, OpenCode CLI                       |
| **Runtime memory**   | 0 MB (runs commands, mutates config, exits)                           |
| **Hook latency**     | Sub-5ms native execution (fails open if unavailable)                  |
| **Config parsing**   | Format-preserving JSON and TOML (comments and custom fields retained) |
| **Telemetry**        | None. Metrics stay on disk as local aggregate byte counts.            |

---

## Why Kedvio

Connecting four or five MCP servers to an agent easily dumps 15,000 to 20,000 tokens of tool schemas into context before the model even reads your message. On Claude that gets expensive fast. On local models like Qwen 27B on Apple Silicon, it burns up memory and forces auto-compaction before you get any real work done.

Kedvio solves this by keeping your base prompt lean and letting you turn heavy tools on or off from the terminal:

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

### Comparison against alternatives

| Metric               | Kedvio                               | Proxies and gateways                   | Manual configuration     |
| :------------------- | :----------------------------------- | :------------------------------------- | :----------------------- |
| **Resident memory**  | 0 MB (exits immediately)             | 100 to 500 MB                          | 0 MB                     |
| **Added latency**    | 0 ms (direct stdio)                  | 10 to 50 ms per request                | 0 ms                     |
| **Failure behavior** | Fails open to original commands      | Agent hangs if proxy drops             | Crashes on syntax typos  |
| **Addon control**    | Single command (`kedvio mcp`)        | Truncation heuristics                  | Hand-editing JSON / TOML |
| **Backups**          | Automatic backups before every write | None                                   | Manual backups           |
| **Data privacy**     | 100% local, no telemetry             | Often routes through external services | Local                    |

---

## Quickstart

Install the standalone binary on Apple Silicon:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

Make sure `~/.local/bin` is in your `PATH`, then run setup:

```bash
kedvio setup
kedvio doctor
```

Setup detects your installed agents, downloads pinned tools, and configures everything. Doctor checks that binaries, symlinks, and config files match catalog hashes.

> [!TIP]
> In headless setups or CI pipelines, pass `--client <name> --yes` to skip interactive prompts (for example: `kedvio setup --client opencode --yes`).

---

## Common workflows

### Managing addons

Every registered MCP server inflates the system prompt. When you are writing code and do not need documentation search or symbol navigation, turn them off to keep turns fast:

```bash
# See active tools per client
kedvio mcp list

# Disable Serena to reclaim roughly 3,000 tokens of LSP schemas
kedvio mcp disable serena

# Enable Serena only when doing cross-file symbol refactoring
kedvio mcp enable serena --client claude
```

_(You can also use `kedvio addon` as an alias for `kedvio mcp`.)_

### Checking token and byte savings

Kedvio tracks how many bytes and estimated tokens RTK and hooks have saved:

```bash
# View aggregate savings report
kedvio savings

# Include RTK's global command line compression estimates
kedvio savings --include-rtk

# Output raw JSON for scripts
kedvio savings --json

# Run local benchmarks for hook and ledger latency
kedvio benchmark

# Turn on local aggregate event recording
kedvio metrics enable
```

To turn on local event tracking, run `kedvio metrics enable`.

### Maintenance and updates

```bash
# Fix drifted symlinks or damaged configs
kedvio repair

# Update tools to catalog-pinned versions
kedvio update

# Revert a tool if an update causes issues
kedvio rollback --tool serena

# Revert client configs and remove managed tools
kedvio uninstall

# Completely wipe everything including the kedvio CLI binary
kedvio uninstall --purge
```

---

## Client support

Kedvio tailors its configuration to each agent's native capabilities:

- **Claude Code**: Configures tools in `~/.claude/settings.json`, registers MarkItDown and RTK hooks, and provides an optional `PostToolUse` Bash hook (`kedvio optimize enable --client claude`) that collapses repetitive log lines.
- **OpenCode**: Installs tools into `~/.config/opencode/`, switches Serena to the stripped `--context claude-code` profile (dropping duplicate file/bash tools to save 3.5k tokens), and installs a native output folding plugin.
- **Codex**: Updates `~/.codex/config.toml` and injects RTK optimization directives into workspace `AGENTS.md` files while leaving your personal instructions untouched.

---

## Safety and safeguards

- **Zero telemetry**: Kedvio never connects to analytics servers, sends telemetry, or requires accounts.
- **Privacy-first metrics**: When metrics are enabled, Kedvio only stores aggregate numbers like byte counts. Prompts, documents, command arguments, and credentials never touch the ledger.
- **Safe configuration edits**: File modifications preserve existing comments, indentation, and custom fields using format-preserving JSON and TOML parsers.
- **Atomic operations**: Every change creates a timestamped backup before touching disk. If an update fails halfway through, Kedvio rolls back to the prior state.

---

## Documentation

- [Quickstart walkthrough](docs/getting-started/quickstart.md)
- [Managing addons and context economy](docs/addons/overview.md)
- Client guides:
  - [Claude Code integration](docs/clients/claude-code.md)
  - [OpenCode and local model tuning](docs/clients/opencode.md)
  - [Codex CLI setup](docs/clients/codex.md)
- [Architecture and design decisions](ARCHITECTURE.md)
- [Security model](SECURITY.md)
- [Maintainer release runbook](docs/release/maintainer-runbook.md)
- [Machine-readable index for agents (`llms.txt`)](llms.txt)

---

## Building from source

Prerequisites: macOS 14+ on Apple Silicon with a working Rust toolchain.

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo build --release
```

Run quality gates:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
```

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

<br/>

<p align="center">
  ❤️ Developed by <b><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></b>
</p>
