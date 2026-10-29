<div align="center">
  <img src="assets/logo.svg" width="140" height="auto" alt="Kedvio Logo">
  <h1>Kedvio</h1>
  <p><strong>Local-first context optimization and tool manager for AI coding agents.</strong></p>

  <p>
    <!-- Project Health & Status -->
    <a href="https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?branch=main&label=CI&style=for-the-badge" alt="CI Status">
    </a>
    <img src="https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-black?style=for-the-badge" alt="Platform">
    <img src="https://img.shields.io/badge/Architecture-Zero--Daemon-success?style=for-the-badge" alt="Architecture: Zero-Daemon">
    <img src="https://img.shields.io/badge/Daemon-None-blue?style=for-the-badge" alt="No installed daemon">
    <img src="https://img.shields.io/badge/Compression-Up%20to%2095%25-blue?style=for-the-badge" alt="Compression: Up to 95%">
    <img src="https://img.shields.io/badge/Security-Gitleaks-success?style=for-the-badge" alt="Security: Gitleaks">
    <img src="https://img.shields.io/badge/Hooks-Lefthook-blueviolet?style=for-the-badge" alt="Hooks: Lefthook">
    <img src="https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-orange?style=for-the-badge" alt="License">
    <br/>
    <br/>
    <a href="https://ko-fi.com/D1D71U581P" target="_blank">
      <img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Buy me a coffee at ko-fi.com">
    </a>
  </p>

  <p>
    <a href="#quickstart"><b>Quickstart</b></a> •
    <a href="#why-kedvio"><b>Why Kedvio</b></a> •
    <a href="#architecture"><b>Architecture</b></a> •
    <a href="#opt-in-vs-automatic-safeguards"><b>Opt-In Matrix</b></a> •
    <a href="#command-directory"><b>Commands</b></a> •
    <a href="./docs/reference/cli.md"><b>CLI Reference</b></a> •
    <a href="./docs/README.md"><b>Documentation</b></a>
  </p>
</div>

![Kedvio workspace map and pack demo](assets/demo.gif)

---

**Kedvio** is a zero-daemon context optimization control plane for AI coding agents. It eliminates **40–80% of prompt and tool output tokens** across **Claude Code**, **OpenAI Codex**, and **OpenCode** using native transient hooks, deterministic prompt cache alignment, lexical symbol outlines, MCP schema compacting, and TOON tabular formatting—with **no installed background daemon or proxy**. The opt-in [stdio MCP server](docs/reference/mcp-server.md) consumes memory while its client session is attached; [explicit client setup](docs/reference/mcp-clients.md) preserves existing configuration and separates local connectivity from editor acceptance.

> [!IMPORTANT]
> **Kedvio is a control plane, not an in-path proxy.** It configures your agents, registers transient hooks, and exits. When your agent communicates with LLMs, it connects directly over HTTPS. Kedvio never sits as an HTTP proxy on `localhost`, never intercepts your API keys, and leaves no background process after ordinary commands. The optional stdio MCP session remains attached to its client and uses memory while active.

---

## Technical Specification

| Spec                     | Detail                                                                              |
| :----------------------- | :---------------------------------------------------------------------------------- |
| **Toolchain**            | Native Rust binary; Rust 1.88+ required when building from source                   |
| **Supported Agents**     | Claude Code CLI, OpenAI Codex CLI, OpenCode CLI                                     |
| **Runtime Memory**       | **CLI exits; attached MCP uses memory**                                             |
| **Hook Latency**         | **Sub-5ms** native transient execution (fails open if unavailable)                  |
| **Configuration Engine** | Format-preserving JSON and TOML (comments and custom keys retained)                 |
| **Telemetry & Privacy**  | **Zero external telemetry.** Metrics stay on disk as local aggregate byte counters. |

---

## Why Kedvio

Running agentic coding tools (like Claude Code, Codex, or OpenCode with local models) quickly hits two major context bottlenecks:

1. **Schema Bloat:** Loading 4–5 MCP servers dumps 15,000–25,000 tokens of JSON schemas into every prompt before the model reads your first word.
2. **Noisy Tool Outputs:** Build logs, test runs, and raw JSON arrays flood the context window, causing early auto-compaction and high API bills.

Other tools solve this by running an in-path HTTP proxy daemon (like Headroom or ExtraHeadroom) on `localhost:8787`. While that works, it forces you to keep a 200–500 MB daemon running in the background, adds 20–50ms network latency to every streaming token, intercepts your API keys, and crashes your entire session if the proxy drops.

Kedvio takes the opposite approach: **zero daemons, native transient hooks, and deterministic control plane optimization.**

---

## Architecture

```text
+-------------------------------------------------------------------------+
|                      KEDVIO CONTROL PLANE (NO INSTALLED DAEMON)                     |
|  • Deterministic prompt cache alignment (alphabetical configs & rules)  |
|  • MCP tool schema minification (kedvio mcp compact: -5k base tokens)   |
|  • Lexical symbol outline mode (kedvio outline: slice file reads)     |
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

---

## Benchmark: Without vs With Kedvio

| Action                                           | Without Kedvio                      | With Kedvio                   | Token Reduction                   |
| :----------------------------------------------- | :---------------------------------- | :---------------------------- | :-------------------------------- |
| **Inspect 500-line file**                        | 500 lines dumped into context       | `kedvio outline` (22 lines)   | **~95%**                          |
| **Verbose test runner** (`cargo test`, `vitest`) | 80 KB raw stdout stream             | `rtk` filtered summary (2 KB) | **~97%**                          |
| **MCP server loading** (4–5 tools)               | 15,000–25,000 schema tokens         | `kedvio mcp compact`          | **-5,000 to -10,000 base tokens** |
| **Repetitive log loops**                         | Hundreds of duplicate failure lines | TOON tabular folding          | **~80%**                          |
| **Background overhead**                          | 200–500 MB RAM (HTTP proxy daemon)  | **No installed daemon**       | **Attached MCP uses memory**      |

---

## Quickstart

### 1. Install

Install the standalone binary via Cargo or the standalone installer:

```bash
cargo install kedvio
```

_Or via standalone script:_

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

## Opt-In vs Automatic Safeguards

Top developer tools are transparent about what runs automatically versus what requires explicit user opt-in. Kedvio adheres to strict local-first, opt-in safeguards:

| Capability                       | Default State | Safeguards & Boundary                                                  | Command                   |
| :------------------------------- | :------------ | :--------------------------------------------------------------------- | :------------------------ |
| **Tool & Client Management**     | **Automatic** | Local-first, zero background processes, format-preserving backups      | `kedvio setup`, `status`  |
| **Health & Integrity Audits**    | **Automatic** | Read-only checksum validation; never mutates without confirmation      | `kedvio doctor`, `repair` |
| **Prompt Cache Alignment**       | **Automatic** | Deterministic alphabetical sorting for 90%+ KV cache hit rate          | Handled during `setup`    |
| **Lexical Symbol Outlines**      | **On Demand** | Foreground surgical file reading; runs and exits immediately           | `kedvio outline <path>`   |
| **Interactive TUI Dashboard**    | **On Demand** | Foreground Ratatui UI; 0 background RAM after pressing `q`             | `kedvio dashboard`        |
| **MCP Schema Compacting**        | **Opt-In**    | Strips redundant schema descriptions; 100% reversible via `uncompact`  | `kedvio mcp compact`      |
| **Client Output Hooks**          | **Opt-In**    | Transient `PostToolUse` Bash hooks and proactive steering              | `kedvio optimize enable`  |
| **Local Metrics Recording**      | **Opt-In**    | Zero-trust local byte ledger; prompts, code, and keys are never logged | `kedvio metrics enable`   |
| **Adaptive Failure Learning**    | **Opt-In**    | Pattern mining from git commits; requires confirmation or `--yes`      | `kedvio learn`            |
| **Local Performance Benchmarks** | **Opt-In**    | Evaluates local disk and outline throughput                            | `kedvio benchmark`        |

---

## Hero Capabilities

### 1. Live Context Savings Dashboard (`kedvio dashboard`)

Monitor real-time token reductions, dollar savings, and tool compression rates in an interactive terminal TUI:

```bash
kedvio dashboard
```

- **Zero resident memory:** Runs strictly in your foreground terminal; pressing `q` or `Esc` exits immediately with 0 background processes.
- **Combined Telemetry:** Combines local outline measurements with external RTK command compression metrics.
- **Custom Cost Modeling:** Configure cost per million input tokens with `--cost-per-million 3.0`.

### 2. Lexical Symbol Outlines (`kedvio outline`)

Inspect signatures, classes, methods, and line numbers without flooding context with raw file text:

```bash
# Inspect lexical declarations with approximate source line ranges
kedvio outline src/service.rs

# Filter to show only structs, interfaces, and types
kedvio outline --types-only src/api.ts

# Emit machine-readable JSON for automated subagents
kedvio outline --json src/worker.py
```

### 3. MCP Schema Compacting (`kedvio mcp`)

Inspect, toggle, and minify MCP server schemas across clients to reclaim thousands of base prompt tokens:

```bash
# View active tools across all clients
kedvio mcp list

# Minify tool schemas by stripping redundant descriptions and whitespace
kedvio mcp compact

# Aggressively strip parameter documentation for maximum token savings
kedvio mcp compact --aggressive

# Restore original uncompacted schemas from backup
kedvio mcp uncompact

# Disable heavy LSP servers during general coding sessions
kedvio mcp disable serena

# Re-enable on demand
kedvio mcp enable serena --client claude
```

### 4. Stored Output Retrieval & Artifacts (`kedvio expand` & `kedvio artifacts`)

When tool output exceeds thresholds, Kedvio folds repetitive content into a breadcrumb referencing a local disk artifact. Agents or developers can unfold original outputs at any time:

```bash
# Retrieve original stdout from a breadcrumb ID
kedvio expand art_01j7xyz...

# Print only the first 20 lines
kedvio expand art_01j7xyz... --head 20

# View artifact metadata without printing content
kedvio expand art_01j7xyz... --meta

# List all stored output artifacts
kedvio artifacts list

# Prune artifacts older than 7 days or exceeding 50 MB
kedvio artifacts prune --days 7 --max-mb 50
```

---

## Command Directory

Rather than bloating the root guide with every syntax variation, Kedvio maintains an exhaustive, searchable dictionary for all 20 subcommands in the [CLI Reference Manual](docs/reference/cli.md).

| Category                    | Available Subcommands                                                    | Documentation                                                                            |
| :-------------------------- | :----------------------------------------------------------------------- | :--------------------------------------------------------------------------------------- |
| **Agent Setup & Discovery** | `kedvio setup` • `kedvio clients` • `kedvio tools` • `kedvio plan`       | [Setup Reference](docs/reference/cli.md#core-management-commands)                        |
| **Diagnostics & Health**    | `kedvio doctor` • `kedvio status` • `kedvio repair` • `kedvio benchmark` | [Diagnostics Reference](docs/reference/cli.md#core-management-commands)                  |
| **Module Maps**             | `kedvio map [DIR] --max-tokens 500`                                      | [Module Maps](docs/guides/module-maps.md)                                                |
| **Workspace Bundles**       | `kedvio pack [DIR] --max-tokens 32000 --format xml`                      | [Workspace Packing](docs/guides/workspace-packing.md)                                    |
| **Optimization & Outlines** | `kedvio optimize` • `kedvio outline` • `kedvio learn`                    | [Optimization Reference](docs/reference/cli.md#context-optimization--telemetry-commands) |
| **MCP Server Management**   | `kedvio mcp list` • `compact` • `uncompact` • `enable` • `disable`       | [MCP Addons Reference](docs/reference/cli.md#addon--mcp-management-commands)             |
| **Telemetry & Metrics**     | `kedvio dashboard` • `kedvio savings` • `kedvio metrics`                 | [Metrics Reference](docs/reference/cli.md#metrics--savings-commands)                     |
| **Output & Artifacts**      | `kedvio expand` • `kedvio artifacts list` • `artifacts prune`            | [Artifacts Reference](docs/reference/cli.md#context-optimization--telemetry-commands)    |
| **Lifecycle & Maintenance** | `kedvio update` • `kedvio rollback` • `kedvio uninstall`                 | [Lifecycle Reference](docs/reference/cli.md#maintenance--lifecycle-commands)             |

Explicitly opted-in Codex and Claude transcript accounting is available through `kedvio metrics transcripts`; see [counts, consent and limitations](docs/reference/transcripts.md). Pinned installed clients passed local fixture-backed acceptance; real-provider billing remains unverified.

---

## Architectural Comparison

| Metric                | Kedvio                                                                                                                               | In-Path HTTP Proxies                    | Manual Config             |
| :-------------------- | :----------------------------------------------------------------------------------------------------------------------------------- | :-------------------------------------- | :------------------------ |
| **Resident Memory**   | **CLI exits; attached MCP uses memory**                                                                                              | 150–500 MB background daemon            | 0 MB                      |
| **Added Latency**     | **0 ms** (direct HTTPS to LLM)                                                                                                       | 20–50 ms network hop per token          | 0 ms                      |
| **Crash Risk**        | **Zero** (transient hooks fail open)                                                                                                 | Agent hangs if proxy drops or OOMs      | Syntax typos break config |
| **API Key Privacy**   | No LLM traffic interception; [optional Context7 key file](docs/addons/context7.md#client-onboarding-authentication-and-verification) | Intercepts all keys in local HTTP proxy | Direct                    |
| **Prompt Caching**    | **Deterministic Alignment** (byte-identical)                                                                                         | Heuristic reordering                    | Uncontrolled drift        |
| **Reversible Output** | `kedvio expand <id>` via local store                                                                                                 | Proxy retrieval endpoint                | None                      |
| **Live Monitoring**   | `kedvio dashboard` (Ratatui TUI, 0 RAM)                                                                                              | Dedicated desktop app                   | Manual scripts            |

---

## Client Compatibility

| Client               | Configuration Path                                        | Optimization Engine                                      | MCP Tool Support |
| :------------------- | :-------------------------------------------------------- | :------------------------------------------------------- | :--------------- |
| **Claude Code CLI**  | `~/.claude/settings.json` (hooks), `~/.claude.json` (MCP) | `PostToolUse` Bash hook + TOON tabular compacting        | Stdio MCP        |
| **OpenAI Codex CLI** | `~/.codex/config.toml` + `AGENTS.md`                      | Proactive `AGENTS.md` steering + RTK command compression | Stdio MCP        |
| **OpenCode CLI**     | `~/.config/opencode/`                                     | Native JavaScript output-folding plugin                  | Stdio MCP        |

---

## Safeguards & Privacy

- **Zero External Telemetry:** Kedvio never connects to external servers or tracks usage.
- **Zero-Trust Metrics:** When metrics are enabled, Kedvio records only aggregate byte numbers in a local ledger (`metrics.jsonl`). Prompts, documents, command arguments, and API keys never touch the ledger.
- **Format-Preserving Edits:** Configuration edits preserve existing comments, indentation, and custom keys using `toml_edit` and format-preserving JSON engines.
- **Atomic Transactions:** Every disk modification creates a timestamped backup before committing. If an update fails, Kedvio rolls back immediately.

---

## Documentation

Explore the complete Diátaxis documentation site in [`docs/`](docs/README.md):

- [Master Documentation Hub](docs/README.md)
- [Quickstart Guide](docs/getting-started/quickstart.md)
- [CLI Reference Manual](docs/reference/cli.md)
- [Directory Layout Reference](docs/reference/directory-structure.md)
- Core Concepts:
  - [Zero-Daemon Architecture](docs/concepts/zero-daemon-architecture.md)
  - [Prompt Cache Alignment](docs/concepts/prompt-caching.md)
  - [Storage & Privacy](docs/concepts/storage-and-privacy.md)
- Feature Guides:
  - [Context & Token Optimization](docs/guides/token-optimization.md)
  - [Interactive TUI Dashboard](docs/guides/dashboard.md)
  - [Lexical Symbol Outlines](docs/guides/symbol-outlines.md)
  - [Adaptive Failure Learning](docs/guides/adaptive-learning.md)
- Client Guides:
  - [OpenAI Codex Setup](docs/clients/codex.md)
  - [Claude Code Integration](docs/clients/claude-code.md)
  - [OpenCode & Local Models](docs/clients/opencode.md)
- Managed Addons:
  - [Overview](docs/addons/overview.md) • [RTK](docs/addons/rtk.md) • [Serena](docs/addons/serena.md) • [Context7](docs/addons/context7.md) • [Codebase Memory](docs/addons/codebase-memory.md) • [MarkItDown](docs/addons/markitdown.md) • [Ponytail](docs/addons/ponytail.md)

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

<br/>

<p align="center">
  Developed with ❤️ by <b><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></b>
</p>
