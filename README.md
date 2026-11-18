<div align="center">
  <img src="assets/logo.svg" width="140" height="auto" alt="Kedvio Logo">
  <h1>Kedvio</h1>
  <p><strong>Context optimization control plane with a zero-daemon core.</strong></p>

  <p>
    <!-- Project Health & Status -->
    <a href="https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/chitrank2050/kedvio/ci.yml?branch=main&label=CI&style=for-the-badge" alt="CI Status">
    </a>
    <img src="https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-black?style=for-the-badge" alt="Platform">
    <img src="https://img.shields.io/badge/Architecture-Zero--Daemon-success?style=for-the-badge" alt="Architecture: Zero-Daemon">
    <img src="https://img.shields.io/badge/Core_Daemon-None-blue?style=for-the-badge" alt="No Kedvio core daemon">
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
    <a href="./docs/content/reference/cli.md"><b>CLI Reference</b></a> •
    <a href="./docs/README.md"><b>Documentation</b></a>
  </p>
</div>

![Kedvio workspace map and pack demo](assets/demo.gif)

---

**Kedvio** is a context optimization control plane for AI coding agents, with a minimal zero-daemon local core and explicit opt-in integrations, optimization and measurement. It combines managed command filtering, lexical outlines, deterministic workspace packing, reversible artifacts, and separately consented local usage reporting across Claude Code, Codex, and OpenCode. Effectiveness depends on the client mechanism and workload; configured integrations do not prove observed execution or provider savings. The opt-in [stdio MCP server](docs/content/reference/mcp-server.md) consumes memory while its client session is attached. The [v0.4.0 release contract](PLAN.md) defines the approved delivery scope and remaining implementation.

> [!IMPORTANT]
> **Kedvio is a control plane, not an in-path proxy.** It configures your agents, registers transient hooks, and exits. When your agent communicates with LLMs, it connects directly over HTTPS. Kedvio never sits as an HTTP proxy on `localhost`, never intercepts your API keys, and leaves no Kedvio background process after ordinary core commands. Separately selected Codebase Memory is a third-party exception: its local daemon is disclosed before apply and it is excluded from the recommended bundle. The optional Kedvio stdio MCP session remains attached to its client and uses memory while active.

---

## Technical Specification

| Spec                     | Detail                                                                                        |
| :----------------------- | :-------------------------------------------------------------------------------------------- |
| **Toolchain**            | Native Rust binary; Rust 1.88+ required when building from source                             |
| **Supported Agents**     | Claude Code CLI, OpenAI Codex CLI, OpenCode CLI                                               |
| **Runtime Memory**       | **CLI exits; attached MCP uses memory**                                                       |
| **Hook Latency**         | Warm Mac core acceptance: p95 ≤10ms passthrough, ≤50ms durable transformation; fixed fixtures |
| **Configuration Engine** | Format-preserving JSON and TOML (comments and custom keys retained)                           |
| **Telemetry & Privacy**  | **Zero external telemetry.** Metrics stay on disk as local aggregate byte counters.           |

---

## Why Kedvio

Running agentic coding tools (like Claude Code, Codex, or OpenCode with local models) quickly hits two major context bottlenecks:

1. **Tool Context:** Advertised MCP tools can consume context. Disabling unused servers changes tool availability; editing registration-file whitespace does not establish a reduction in advertised schemas.
2. **Noisy Tool Outputs:** Build logs, test runs, and raw JSON arrays flood the context window, causing early auto-compaction and high API bills.

Kedvio keeps ordinary commands transient and provider connections direct. Its optional MCP process is launched and owned by the client session. See the [v0.4.0 release contract](PLAN.md) for product boundaries, qualification and release requirements. Earlier competitive reports retain their original dated scope.

---

## Architecture

```text
+-------------------------------------------------------------------------+
|                      KEDVIO CONTROL PLANE (NO INSTALLED DAEMON)                     |
|  • Deterministic workspace packing and context ordering                 |
|  • Embedded metadata edits (model-context savings unverified)   |
|  • Lexical symbol outline mode (kedvio outline: slice file reads)     |
|  • Adaptive failure learning from git history (kedvio learn)            |
+------------------------------------+------------------------------------+
                                     |
                 +-------------------+-------------------+
                 |                                       |
                 v                                       v
    +-------------------------+             +-------------------------+
    |     Managed Addons      |             |  Native Transient Hooks |
    |  Enable / Disable:      |             |  Bounded, Fail-Open:    |
    |  • Serena (LSP code nav)|             |  • RTK CLI output fold  |
    |  • Context7 (docs)      |             |  • TOON tabular compact |
    |  • Codebase Memory      |             |  • Reversible artifacts |
    +-------------------------+             +-------------------------+
```

---

## Measurement evidence

The [CLI acceptance ledger](docs/evaluations/cli-gap-closure/acceptance.md) records installed recovery, client mechanisms, public-source comparisons and the approved warm Mac latency scope. The earlier [six-file synthetic packing comparison](docs/evaluations/context-comparison/verdict.md) records pinned versions, complete tokenizer counts, process timings, memory and preservation controls. It does not establish representative repository performance or downstream answer quality. Output-byte estimates, provider-reported cache counts and optional price estimates are distinct measurements; none establishes invoice savings caused by Kedvio.

---

## Quickstart

### 1. Install

Public registry distribution is on hold. From an authorized source checkout:

```bash
cargo install --path . --locked
```

_Existing GitHub release installation:_

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

### 2. Configure Your Agents

```bash
# Select tools and clients interactively (nothing preselected)
kedvio setup

# Or choose integrations explicitly for unattended setup
kedvio setup --tools context7,rtk --client codex --yes --json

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

| Capability                         | Default State | Safeguards & Boundary                                                   | Command                   |
| :--------------------------------- | :------------ | :---------------------------------------------------------------------- | :------------------------ |
| **Tool & Client Management**       | **Opt-In**    | Explicit tool/client selection, required runtimes only, private backups | `kedvio setup`, `status`  |
| **Health & Integrity Audits**      | **On Demand** | Read-only checks; repairs are explicit                                  | `kedvio doctor`, `repair` |
| **Deterministic Workspace Output** | **On Demand** | Stable packing; no provider cache-hit guarantee                         | `kedvio pack`, `map`      |
| **Lexical Symbol Outlines**        | **On Demand** | Foreground surgical file reading; runs and exits immediately            | `kedvio outline <path>`   |
| **Interactive TUI Dashboard**      | **On Demand** | Foreground Ratatui UI; 0 background RAM after pressing `q`              | `kedvio dashboard`        |
| **MCP Schema Compacting**          | **Opt-In**    | Backup-backed restoration; later configuration drift is rejected        | `kedvio mcp compact`      |
| **Client Output Hooks**            | **Opt-In**    | Transient `PostToolUse` Bash hooks and proactive steering               | `kedvio optimize enable`  |
| **Local Metrics Recording**        | **Opt-In**    | Zero-trust local byte ledger; prompts, code, and keys are never logged  | `kedvio metrics enable`   |
| **Adaptive Failure Learning**      | **Opt-In**    | Pattern mining from git commits; requires confirmation or `--yes`       | `kedvio learn`            |
| **Local Performance Benchmarks**   | **Opt-In**    | Evaluates local disk and outline throughput                             | `kedvio benchmark`        |

---

## Hero Capabilities

### 1. Live Context Savings Dashboard (`kedvio dashboard`)

Inspect local byte reductions, approximate token estimates and explicitly configured cost estimates in an interactive terminal TUI:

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

Inspect and toggle MCP registrations. Experimental compaction edits only tool metadata explicitly embedded in JSON/JSONC configuration. Normal dynamically advertised server schemas are unchanged; model-context savings remain unverified:

```bash
# View active tools across all clients
kedvio mcp list

# Remove redundant metadata from explicitly embedded tool definitions
kedvio mcp compact

# Also remove embedded tool descriptions
kedvio mcp compact --aggressive

# Restore only an unchanged, verified compacted configuration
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

The [CLI Reference Manual](docs/content/reference/cli.md) describes command syntax, behavior and limits.

| Category                    | Available Subcommands                                                    | Documentation                                                                                    |
| :-------------------------- | :----------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------- |
| **Agent Setup & Discovery** | `kedvio setup` • `kedvio clients` • `kedvio tools` • `kedvio plan`       | [Setup Reference](docs/content/reference/cli.md#core-management-commands)                        |
| **Diagnostics & Health**    | `kedvio doctor` • `kedvio status` • `kedvio repair` • `kedvio benchmark` | [Diagnostics Reference](docs/content/reference/cli.md#core-management-commands)                  |
| **Module Maps**             | `kedvio map [DIR] --max-tokens 500`                                      | [Module Maps](docs/content/guides/module-maps.md)                                                |
| **Workspace Bundles**       | `kedvio pack [DIR] --max-tokens 32000 --format xml`                      | [Workspace Packing](docs/content/guides/workspace-packing.md)                                    |
| **Optimization & Outlines** | `kedvio optimize` • `kedvio outline` • `kedvio learn`                    | [Optimization Reference](docs/content/reference/cli.md#context-optimization--telemetry-commands) |
| **MCP Server Management**   | `kedvio mcp list` • `compact` • `uncompact` • `enable` • `disable`       | [MCP Addons Reference](docs/content/reference/cli.md#addon--mcp-management-commands)             |
| **Telemetry & Metrics**     | `kedvio dashboard` • `kedvio savings` • `kedvio metrics`                 | [Metrics Reference](docs/content/reference/cli.md#metrics--savings-commands)                     |
| **Output & Artifacts**      | `kedvio expand` • `kedvio artifacts list` • `artifacts prune`            | [Artifacts Reference](docs/content/reference/cli.md#context-optimization--telemetry-commands)    |
| **Lifecycle & Maintenance** | `kedvio update` • `kedvio rollback` • `kedvio uninstall`                 | [Lifecycle Reference](docs/content/reference/cli.md#maintenance--lifecycle-commands)             |

Explicitly opted-in Codex and Claude transcript accounting is available through `kedvio metrics transcripts`; see [counts, consent and limitations](docs/content/reference/transcripts.md). Pinned installed clients passed local fixture-backed acceptance; real-provider billing remains unverified.

---

## Architectural Comparison

| Metric                | Kedvio                                                                                                                                       | In-Path HTTP Proxies                          | Manual Config             |
| :-------------------- | :------------------------------------------------------------------------------------------------------------------------------------------- | :-------------------------------------------- | :------------------------ |
| **Resident Memory**   | **CLI exits; attached MCP uses memory**                                                                                                      | Implementation-dependent memory               | 0 MB                      |
| **Added Latency**     | No network hop; local processing takes time                                                                                                  | Implementation-dependent processing           | 0 ms                      |
| **Crash Risk**        | Bounded hooks fail open; explicit validation can reject unsafe operations                                                                    | Implementation-dependent recovery             | Syntax typos break config |
| **API Key Privacy**   | No LLM traffic interception; [optional Context7 key file](docs/content/addons/context7.md#client-onboarding-authentication-and-verification) | Implementation-dependent credentials boundary | Direct                    |
| **Prompt Caching**    | Deterministic configuration ordering; no guaranteed provider hit rate                                                                        | Implementation-dependent ordering             | Uncontrolled drift        |
| **Reversible Output** | `kedvio expand <id>` via local store                                                                                                         | Proxy retrieval endpoint                      | None                      |
| **Live Monitoring**   | On-demand terminal process using memory while active                                                                                         | Dedicated desktop app                         | Manual scripts            |

---

## Client Compatibility

| Client               | Configuration Path                                        | Optimization Engine                                      | MCP Tool Support |
| :------------------- | :-------------------------------------------------------- | :------------------------------------------------------- | :--------------- |
| **Claude Code CLI**  | `~/.claude/settings.json` (hooks), `~/.claude.json` (MCP) | `PostToolUse` Bash hook + TOON tabular compacting        | Stdio MCP        |
| **OpenAI Codex CLI** | `~/.codex/config.toml` + `AGENTS.md`                      | Proactive `AGENTS.md` steering + RTK command compression | Stdio MCP        |
| **OpenCode CLI**     | `~/.config/opencode/`                                     | Native JavaScript output-folding plugin                  | Stdio MCP        |

---

## Safeguards & Privacy

- **Zero External Telemetry:** Kedvio does not upload local metrics as product analytics. Setup, updates and selected managed tools can use the network.
- **Zero-Trust Metrics:** When metrics are enabled, Kedvio records only aggregate byte numbers in a local ledger (`metrics.jsonl`). Prompts, documents, command arguments, and API keys never touch the ledger.
- **Format-Preserving Edits:** Configuration edits preserve existing comments, indentation, and custom keys using `toml_edit` and format-preserving JSON engines.
- **Atomic Transactions:** Managed configuration mutations use backups and ownership receipts. Installs use staged verification and recovery; concurrent user edits can require manual resolution.

---

## Documentation

Explore the complete Diátaxis documentation site in [`docs/`](docs/README.md):

- [Master Documentation Hub](docs/README.md)
- [Quickstart Guide](docs/content/getting-started/quickstart.md)
- [CLI Reference Manual](docs/content/reference/cli.md)
- [Directory Layout Reference](docs/content/reference/directory-structure.md)
- Core Concepts:
  - [Zero-Daemon Architecture](docs/content/concepts/zero-daemon-architecture.md)
  - [Prompt Cache Alignment](docs/content/concepts/prompt-caching.md)
  - [Storage & Privacy](docs/content/concepts/storage-and-privacy.md)
- Feature Guides:
  - [Context & Token Optimization](docs/content/guides/token-optimization.md)
  - [Interactive TUI Dashboard](docs/content/guides/dashboard.md)
  - [Lexical Symbol Outlines](docs/content/guides/symbol-outlines.md)
  - [Adaptive Failure Learning](docs/content/guides/adaptive-learning.md)
- Client Guides:
  - [OpenAI Codex Setup](docs/content/clients/codex.md)
  - [Claude Code Integration](docs/content/clients/claude-code.md)
  - [OpenCode & Local Models](docs/content/clients/opencode.md)
- Managed Addons:
  - [Overview](docs/content/addons/overview.md) • [RTK](docs/content/addons/rtk.md) • [Serena](docs/content/addons/serena.md) • [Context7](docs/content/addons/context7.md) • [Codebase Memory](docs/content/addons/codebase-memory.md) • [MarkItDown](docs/content/addons/markitdown.md) • [Ponytail](docs/content/addons/ponytail.md)

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

<br/>

<p align="center">
  Developed with ❤️ by <b><a href="https://www.chitrankagnihotri.com">Chitrank Agnihotri</a></b>
</p>
