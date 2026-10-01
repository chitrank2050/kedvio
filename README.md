<div align="center">
  <img src="assets/logo.png" width="140" height="auto" alt="Kedvio Logo" />
  <h1>Kedvio</h1>
  <p><strong>Zero-overhead control plane & context optimizer for AI coding agents.</strong></p>

  <p>
    <a href="https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?style=flat-square&logo=github&label=CI" alt="CI Status"></a>
    <img src="https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-black?style=flat-square&logo=apple" alt="Platform">
    <img src="https://img.shields.io/badge/Runtime-0%20Daemons%20%7C%200%20MB%20RAM-emerald?style=flat-square" alt="Runtime">
    <img src="https://img.shields.io/badge/Compression-Up%20to%2095%25-blue?style=flat-square" alt="Compression">
    <img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-orange?style=flat-square" alt="License">
  </p>

  <p>
    <a href="#quickstart"><b>Quickstart</b></a> •
    <a href="#key-capabilities"><b>Features</b></a> •
    <a href="#architectural-comparison"><b>Architecture</b></a> •
    <a href="./docs/reference/cli.md"><b>CLI Reference</b></a> •
    <a href="./docs/clients/codex.md"><b>Codex</b></a> •
    <a href="./docs/clients/claude-code.md"><b>Claude Code</b></a>
  </p>
</div>

---

**Kedvio** is a local-first control plane for AI coding agents on macOS Apple Silicon. It eliminates **40–80% of prompt and tool output tokens** across **Claude Code**, **OpenAI Codex**, and **OpenCode** using native transient hooks, deterministic prompt cache alignment, AST symbol outlines, MCP schema compacting, and TOON tabular formatting—with **0 background daemons, 0 MB resident RAM, and 0 proxy latency**.

> [!NOTE]
> **Kedvio is a zero-daemon control plane, not an in-path proxy.** It configures your agents, registers transient hooks, and exits. When your agent communicates with LLMs, it connects directly over HTTPS. Kedvio never sits as an HTTP proxy on `localhost`, never intercepts your API keys, and transmits zero telemetry.

---

## Benchmark: Without vs With Kedvio

| Action | Without Kedvio | With Kedvio | Token Reduction |
| :--- | :--- | :--- | :--- |
| **Inspect 500-line file** | 500 lines dumped into context | `kedvio outline` (22 lines) | **~95%** |
| **Verbose test runner** (`cargo test`, `vitest`) | 80 KB raw stdout stream | `rtk` filtered summary (2 KB) | **~97%** |
| **MCP server loading** (4–5 tools) | 15,000–25,000 schema tokens | `kedvio mcp compact` | **-5,000 to -10,000 base tokens** |
| **Repetitive log loops** | Hundreds of duplicate failure lines | TOON tabular folding | **~80%** |
| **Background overhead** | 200–500 MB RAM (HTTP proxy daemon) | **0 MB resident RAM** | **100% saved** |

---

## Quickstart

### 1. Install

Install the standalone binary via Cargo or the Apple Silicon curl installer:

```bash
cargo install kedvio
```

*Or via standalone script:*
```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

### 2. Configure Your Agents

```bash
# Detect installed agents (Claude Code, Codex, OpenCode) and configure tools
kedvio setup

# Validate configurations, runtimes, and format-preserving configs
kedvio doctor
```

### 3. Enable Context Optimization

```bash
# Enable optimization across your active clients
kedvio optimize enable --client claude
kedvio optimize enable --client codex
kedvio optimize enable --client opencode

# Verify status across all clients
kedvio optimize status
```

---

## Key Capabilities

### 1. Live Context Savings Dashboard (`kedvio dashboard`)

Monitor real-time token reductions, dollar savings, and tool compression rates in an interactive terminal TUI:

```bash
kedvio dashboard
```

- **Zero resident memory:** Runs strictly in your foreground terminal; pressing `q` or `Esc` exits immediately with 0 background processes.
- **Combined Telemetry:** Combines local AST outline measurements with external RTK command compression metrics.

### 2. AST-Aware Symbol Outlines (`kedvio outline`)

Inspect signatures, classes, methods, and line numbers without flooding context with raw file text:

```bash
# Inspect symbol outline with exact line spans (L008-L032)
kedvio outline src/service.rs

# Filter to show only structs, interfaces, and types
kedvio outline --types-only src/api.ts

# Emit machine-readable JSON for automated subagents
kedvio outline --json src/worker.py
```

### 3. Proactive & Reactive Client Optimization (`kedvio optimize`)

Kedvio tailors its optimization engine to each client's runtime capabilities:

- **Codex CLI (Proactive Steering):** Injects prompt-cache-aligned rules into `~/.codex/AGENTS.md` and links `RTK.md` for proactive CLI command compression at the source.
- **Claude Code (Reactive Bash Hook):** Registers a sub-5ms `PostToolUse` Bash hook in `~/.claude/settings.json` that folds repetitive logs and compacts JSON into TOON tables.
- **OpenCode (Plugin Middleware):** Deploys a zero-dependency JavaScript output-folding plugin to `~/.config/opencode/plugins/`.

```bash
kedvio optimize enable --client codex
kedvio optimize status
```

### 4. MCP Schema Compacting (`kedvio mcp`)

Inspect, toggle, and minify MCP server schemas across clients to reclaim thousands of base prompt tokens:

```bash
# View active tools across all clients
kedvio mcp list

# Minify tool schemas by stripping redundant descriptions and whitespace
kedvio mcp compact

# Disable heavy LSP servers during general coding sessions
kedvio mcp disable serena

# Re-enable on demand
kedvio mcp enable serena --client claude
```

### 5. Adaptive Failure Learning (`kedvio learn`)

Analyze recent git commits and compiler diagnostics to extract workspace rules and prevent repetitive error loops:

```bash
# Analyze last 20 git commits and synthesize rules for AGENTS.md
kedvio learn

# Preview rules without modifying files
kedvio learn --dry-run
```

---

## Architectural Comparison

| Metric | Kedvio | In-Path HTTP Proxies | Manual Config |
| :--- | :--- | :--- | :--- |
| **Resident Memory** | **0 MB** (exits immediately) | 150–500 MB background daemon | 0 MB |
| **Added Latency** | **0 ms** (direct HTTPS to LLM) | 20–50 ms network hop per token | 0 ms |
| **Crash Risk** | **Zero** (transient hooks fail open) | Agent hangs if proxy drops or OOMs | Syntax typos break config |
| **API Key Privacy** | **Zero-Trust** (never touches keys) | Intercepts all keys in local HTTP proxy | Direct |
| **Prompt Caching** | **Deterministic Alignment** (byte-identical) | Heuristic reordering | Uncontrolled drift |
| **Reversible Output** | `kedvio expand <id>` via local store | Proxy retrieval endpoint | None |
| **Live Monitoring** | `kedvio dashboard` (Ratatui TUI, 0 RAM) | Dedicated desktop app | Manual scripts |

---

## Client Compatibility

| Client | Configuration Path | Optimization Engine | MCP Tool Support |
| :--- | :--- | :--- | :--- |
| **Claude Code CLI** | `~/.claude/settings.json` | `PostToolUse` Bash hook + TOON tabular compacting | Stdio MCP |
| **OpenAI Codex CLI** | `~/.codex/config.toml` + `AGENTS.md` | Proactive `AGENTS.md` steering + RTK command compression | Stdio MCP |
| **OpenCode CLI** | `~/.config/opencode/` | Native JavaScript output-folding plugin | Stdio MCP |

---

## Safeguards & Privacy

- **Zero External Telemetry:** Kedvio never connects to external servers or tracks usage.
- **Zero-Trust Metrics:** When metrics are enabled, Kedvio records only aggregate byte numbers in a local ledger (`metrics.jsonl`). Prompts, documents, command arguments, and API keys never touch the ledger.
- **Format-Preserving Edits:** Configuration edits preserve existing comments, indentation, and custom keys using `toml_edit` and format-preserving JSON engines.
- **Atomic Transactions:** Every disk modification creates a timestamped backup before committing. If an update fails, Kedvio rolls back immediately.

---

## Documentation

- [Quickstart Guide](docs/getting-started/quickstart.md)
- [Context Optimization Deep-Dive](docs/guides/token-optimization.md)
- [CLI Reference Manual](docs/reference/cli.md)
- [Architecture & Design Invariants](ARCHITECTURE.md)
- [Security Model & Threat Boundaries](SECURITY.md)
- Client Guides:
  - [OpenAI Codex Setup](docs/clients/codex.md)
  - [Claude Code Integration](docs/clients/claude-code.md)
  - [OpenCode & Local Model Tuning](docs/clients/opencode.md)

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

<br/>

<p align="center">
  Developed by <b><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></b>
</p>
