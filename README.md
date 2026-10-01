<div align="center">
  <img src="assets/logo.png" width="160" height="auto" alt="Kedvio Logo">
  <h1>Kedvio</h1>
  <p><strong>Zero-overhead tool manager & context optimizer for AI coding agents.</strong></p>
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
    <a href="./docs/reference/cli.md"><b>CLI Reference</b></a>
  </p>
</div>

---

Kedvio is a zero-daemon context optimization control plane for AI coding agents on macOS Apple Silicon. It cuts 40–80% of prompt and tool output tokens using native transient hooks, deterministic prompt cache alignment, AST code outlines, schema pruning, and TOON tabular compacting—with 0 background daemons, 0 MB resident RAM, and 0 proxy latency.

> [!IMPORTANT]
> Kedvio is a control plane, not an in-path proxy. It configures your agents, registers transient hooks, and exits. When your agent runs, it communicates directly with models over HTTPS. Kedvio never sits as an HTTP proxy on `localhost`, never intercepts your API keys, and consumes zero background memory.

---

## Technical specification

| Spec                 | Detail                                                                |
| :------------------- | :-------------------------------------------------------------------- |
| **Platform**         | macOS 14+ on Apple Silicon (`aarch64-apple-darwin`)                   |
| **Toolchain**        | Standalone static Rust binary                                         |
| **Supported agents** | Claude Code CLI, OpenAI Codex CLI, OpenCode CLI                       |
| **Runtime memory**   | **0 MB** (runs commands, mutates config, exits)                       |
| **Hook latency**     | **Sub-5ms** native transient execution (fails open if unavailable)    |
| **Config parsing**   | Format-preserving JSON and TOML (comments and custom fields retained) |
| **Telemetry**        | **None.** Metrics stay on disk as local aggregate byte counters.      |

---

## Why Kedvio

Running agentic coding tools (like Claude Code, Codex, or OpenCode with local models like Qwen 27B) quickly runs into two major bottlenecks:

1. **Schema bloat:** Loading 4–5 MCP servers dumps 15,000–25,000 tokens of JSON schemas into every prompt before the model reads your first word.
2. **Noisy tool outputs:** Build logs, test runs, and raw JSON arrays flood the context window, causing early auto-compaction and high API bills.

In-path HTTP proxy solutions solve this by running a background daemon on `localhost:8787`. While that works, it forces you to keep a 200–500 MB daemon running in the background, adds 20–50ms network latency to every streaming token, intercepts your API keys, and crashes your entire session if the proxy drops.

Kedvio takes the opposite approach: **zero daemons, native transient hooks, and deterministic control plane optimization.**

```text
+-------------------------------------------------------------------------+
|                      KEDVIO CONTROL PLANE (0 MB RAM)                     |
|  • Deterministic prompt cache alignment (alphabetical configs & rules)  |
|  • MCP tool schema minification (kedvio mcp compact: -5k base tokens)   |
|  • AST-aware symbol outline mode (kedvio outline: slice file reads)     |
|  • Adaptive failure learning from git history (kedvio learn)            |
+------------------------------------+------------------------------------+
                                     |
                 +-------------------+-------------------+
                 |                                       |
                 v                                       v
    +-------------------------+             +-------------------------+
    |     Managed Addons      |             |  Native Transient Hooks |
    |  Enable / Disable:      |             |  Sub-5ms, Fail-Open:    |
    |  • Serena (LSP code nav)|             |  • RTK CLI output fold  |
    |  • Context7 (docs)      |             |  • TOON tabular compact |
    |  • Codebase Memory      |             |  • Reversible artifacts |
    +-------------------------+             +-------------------------+
```

### Architectural comparison

| Metric | Kedvio | In-Path HTTP Proxies | Manual Config |
| :--- | :--- | :--- | :--- |
| **Resident memory** | **0 MB** (exits immediately) | 150 to 500 MB background process | 0 MB |
| **Added latency** | **0 ms** (direct HTTPS to LLM) | 20 to 50 ms network proxy hop | 0 ms |
| **Crash risk** | **Zero** (transient hooks fail open) | Agent hangs if proxy drops or OOMs | Syntax typos break config |
| **API key privacy** | **Zero-Trust** (never touches keys) | Intercepts all keys in local HTTP proxy | Direct |
| **JSON compression** | **TOON** tabular output compacting | Proxy-level heuristic truncation | None |
| **Reversible output** | `kedvio expand <id>` via local store | Proxy retrieval endpoint | None |
| **Live monitoring** | `kedvio dashboard` (Ratatui TUI, 0 RAM) | Dedicated desktop app | CLI scripts |

---

## Quickstart

Install the standalone binary on Apple Silicon:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

Verify your installation:

```bash
kedvio setup
kedvio doctor
```

Setup detects installed agents, downloads pinned tools into an isolated sandbox, and aligns configurations. Doctor validates binaries, symlinks, and format-preserving configs against catalog checksums.

> [!TIP]
> In headless setups or CI pipelines, pass `--client <name> --yes` to bypass interactive prompts (e.g. `kedvio setup --client opencode --yes`).

---

## Key Workflows

### 1. Live Context Savings Dashboard

Monitor token savings, dollar reductions, and tool compression ratios in real time with an interactive terminal UI:

```bash
# Launch live telemetry dashboard
kedvio dashboard

# Or run savings monitor in watch mode
kedvio savings --watch
```

- **Zero background memory:** The dashboard runs strictly in your foreground terminal; pressing `q` or `Esc` restores your shell with 0 lingering processes.
- **Real-time metrics:** Displays tokens saved, cost reductions, context compression percentages, and a live stream of recent tool optimizations.

### 2. AST-Aware File Outlines (`kedvio outline`)

Inspect signatures, classes, methods, and line numbers without dumping hundreds of lines of code into your agent's context:

```bash
# Inspect symbol outline with exact line spans (L008-L032)
kedvio outline src/service.rs

# Filter to show only structs, interfaces, and types
kedvio outline --types-only src/api.ts

# Emit machine-readable JSON for automated subagents
kedvio outline --json src/worker.py
```

Agents use the emitted line numbers to run surgical reads (e.g., `read(offset=38, limit=20)`) rather than loading entire files.

### 3. Adaptive Failure Learning (`kedvio learn`)

Analyze recent git commits and compiler failures to extract workspace rules and prevent repetitive token-wasting loops:

```bash
# Analyze last 20 git commits and synthesize rules for AGENTS.md
kedvio learn

# Preview synthesized rules without modifying workspace files
kedvio learn --dry-run

# Automatically apply rules non-interactively
kedvio learn --yes
```

### 4. Output Compacting & Reversible Retrieval (`kedvio expand`)

Kedvio folds repetitive terminal logs and compacts uniform JSON query arrays into single-header TOON tables. Full raw outputs are stored in `~/.local/state/kedvio/artifacts/`:

```bash
# Retrieve full output from a folded breadcrumb handle
kedvio expand <artifact-id>

# View only the first 50 lines of an artifact
kedvio expand <artifact-id> --head 50

# List stored artifacts or prune files older than 7 days
kedvio artifacts list
kedvio artifacts prune --days 7 --max-mb 50
```

### 5. Managing & Minifying MCP Addons

Toggle heavy tools on demand and minify tool schemas to reclaim thousands of prompt tokens:

```bash
# View active tools across all clients
kedvio mcp list

# Minify tool schemas to cut 5k-10k base tokens
kedvio mcp compact

# Disable heavy LSP servers during coding sessions
kedvio mcp disable serena

# Re-enable Serena when performing cross-file symbol refactoring
kedvio mcp enable serena --client claude
```

### 6. Checking Savings & Metrics

```bash
# View local savings summary
kedvio savings

# Include RTK's global command line compression estimates
kedvio savings --include-rtk

# Output raw JSON for custom dashboards
kedvio savings --json

# Turn on local aggregate event recording
kedvio metrics enable
```

---

## Client Support

Kedvio tailors its configuration to each agent's native capabilities:

- **Claude Code**: Configures tools in `~/.claude/settings.json`, registers MarkItDown and RTK hooks, and provides a transient `PostToolUse` Bash optimizer hook with TOON compacting and reversible breadcrumbs.
- **OpenCode**: Installs tools into `~/.config/opencode/`, provides a native output folding plugin, and configures lightweight profiles for local Apple Silicon models.
- **Codex**: Updates `~/.codex/config.toml` and injects deterministic instruction sequences into workspace `AGENTS.md` files while preserving user customizations.

---

## Safety and Safeguards

- **Zero telemetry**: Kedvio never connects to external analytics servers or tracks usage.
- **Zero-trust metrics**: When metrics are enabled, Kedvio records only aggregate byte numbers. Prompts, documents, command arguments, and credentials never touch the ledger.
- **Format-preserving edits**: Configuration edits retain existing comments, indentation, and custom fields using format-preserving JSON and TOML engines.
- **Atomic transactions**: Every change creates a timestamped backup before touching disk. If an update fails, Kedvio rolls back to the prior state.

---

## Documentation

- [Quickstart Guide](docs/getting-started/quickstart.md)
- [CLI Reference Manual](docs/reference/cli.md)
- [Architecture & Design Invariants](ARCHITECTURE.md)
- [Security Model & Threat Boundaries](SECURITY.md)
- [Addons Guide & Context Economy](docs/addons/overview.md)
- Client Guides:
  - [Claude Code Integration](docs/clients/claude-code.md)
  - [OpenCode & Local Model Tuning](docs/clients/opencode.md)
  - [Codex CLI Setup](docs/clients/codex.md)
- [Troubleshooting & Diagnostics](docs/troubleshooting.md)
- [Machine-Readable Agent Index (`llms.txt`)](llms.txt)

---

## Building from Source

Prerequisites: macOS 14+ on Apple Silicon with a working Rust toolchain (Rust 1.85+).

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
  Developed by <b><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></b>
</p>
