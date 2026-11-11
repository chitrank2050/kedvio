# Kedvio Documentation

Welcome to the Kedvio documentation. Kedvio is a zero-daemon context optimization control plane for AI coding agents . It manages tools, registers transient hooks, and slashes prompt and tool output tokens for **Claude Code**, **OpenAI Codex**, and **OpenCode**.

> **New to Kedvio?** Start with the [Quickstart Guide](getting-started/quickstart.md) to install Kedvio and configure your first client in under 5 minutes.

---

## 1. Getting Started

- [Quickstart Guide](getting-started/quickstart.md) — 5-minute guide to install Kedvio, configure your agents, and run your first optimization.
- [Troubleshooting & Diagnostics](troubleshooting.md) — Diagnosing health issues, repairing drifted configs, and recovering stored artifacts.

---

## 2. Feature Guides

Step-by-step practical guides for Kedvio's core capabilities:

- [Context & Token Optimization](guides/token-optimization.md) — How proactive steering and reactive hooks cut prompt tokens by up to 95%.
- [Interactive TUI Dashboard](guides/dashboard.md) — Live context savings monitoring, keybindings, and custom pricing models.
- [Lexical Symbol Outlines](guides/symbol-outlines.md) — Declaration summaries and line ranges from a lexical scanner (`kedvio outline`).
- [Workspace Packing](guides/workspace-packing.md) — Original-format data, lexical source compaction, estimated budgets and targeted credential masking.
- [Module Maps](guides/module-maps.md) — Approximate static import dependencies ranked by file centrality.
- [Adaptive Failure Learning](guides/adaptive-learning.md) — Preventing repetitive error loops using git history pattern mining (`kedvio learn`).

---

## 3. Core Concepts

Deep-dive explanations of Kedvio's architecture and mental models:

- [Zero-Daemon Architecture](concepts/zero-daemon-architecture.md) — Why 0 background daemons, 0 MB resident RAM, and sub-5ms transient hooks outperform HTTP proxies.
- [Deterministic Prompt Cache Alignment](concepts/prompt-caching.md) — How byte-identical alphabetical sorting guarantees 90%+ prompt cache hit rates.
- [Storage Layout & Privacy Guarantees](concepts/storage-and-privacy.md) — Directory layout, zero-trust metrics, and offline data security.

---

## 4. Client Integration Guides

Configuration layouts, managed files, and tuning guides per client:

- [Claude Code Integration](clients/claude-code.md) — `PostToolUse` Bash optimizer, TOON array compacting, and `settings.json`.
- [OpenAI Codex Setup](clients/codex.md) — Proactive instruction steering, `~/.codex/RTK.md`, and format-preserving TOML editing.
- [OpenCode & Local Models](clients/opencode.md) — JavaScript output-folding plugin and local model tuning.

---

## 5. Managed Addons & Tools Catalog

Deep-dive reference manuals for every supported tool and plugin:

- [Addons & Context Economy](addons/overview.md) — Managing MCP tools and schema minification strategies (`kedvio mcp compact`).
- [RTK (Rust Token Killer)](addons/rtk.md) — Shell command output repetition folding and token reduction.
- [Serena Code Intelligence](addons/serena.md) — Deep semantic LSP navigation vs. lightweight symbol outlines.
- [Context7](addons/context7.md) — Real-time framework and library documentation retrieval via MCP.
- [Codebase Memory](addons/codebase-memory.md) — Index-backed graph retrieval for symbols and call sites.
- [MarkItDown](addons/markitdown.md) — Converting Office docs, PDFs, images, and audio into structured markdown.
- [Ponytail](addons/ponytail.md) — Structural syntax validation and style conformance plugin.

---

## 6. Command Directory

Quick jump to the technical specification in the [CLI Reference Manual](reference/cli.md):

| Category                    | Commands                                                                                                                                                                                                                                                                                                                                                                 |
| :-------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Agent Setup & Discovery** | [`kedvio setup`](reference/cli.md#kedvio-setup) • [`kedvio clients`](reference/cli.md#kedvio-clients) • [`kedvio tools`](reference/cli.md#kedvio-tools) • [`kedvio plan`](reference/cli.md#kedvio-plan)                                                                                                                                                                  |
| **Diagnostics & Health**    | [`kedvio doctor`](reference/cli.md#kedvio-doctor) • [`kedvio status`](reference/cli.md#kedvio-status) • [`kedvio repair`](reference/cli.md#kedvio-repair) • [`kedvio benchmark`](reference/cli.md#kedvio-benchmark)                                                                                                                                                      |
| **Optimization & Outlines** | [`kedvio optimize`](reference/cli.md#kedvio-optimize) • [`kedvio outline`](reference/cli.md#kedvio-outline-path) • [`kedvio learn`](reference/cli.md#kedvio-learn)                                                                                                                                                                                                       |
| **MCP Server Management**   | [`kedvio mcp list`](reference/cli.md#kedvio-mcp-alias-kedvio-addon) • [`kedvio mcp compact`](reference/cli.md#kedvio-mcp-alias-kedvio-addon) • [`kedvio mcp uncompact`](reference/cli.md#kedvio-mcp-alias-kedvio-addon) • [`kedvio mcp enable`](reference/cli.md#kedvio-mcp-alias-kedvio-addon) • [`kedvio mcp disable`](reference/cli.md#kedvio-mcp-alias-kedvio-addon) |
| **Telemetry & Metrics**     | [`kedvio dashboard`](reference/cli.md#kedvio-dashboard) • [`kedvio savings`](reference/cli.md#kedvio-savings) • [`kedvio metrics`](reference/cli.md#kedvio-metrics)                                                                                                                                                                                                      |
| **Output & Artifacts**      | [`kedvio expand`](reference/cli.md#kedvio-expand-id) • [`kedvio artifacts list`](reference/cli.md#kedvio-artifacts) • [`kedvio artifacts prune`](reference/cli.md#kedvio-artifacts)                                                                                                                                                                                      |
| **Maintenance & Lifecycle** | [`kedvio update`](reference/cli.md#kedvio-update) • [`kedvio rollback`](reference/cli.md#kedvio-rollback) • [`kedvio uninstall`](reference/cli.md#kedvio-uninstall)                                                                                                                                                                                                      |

---

## 7. Technical Reference

- [Scoped MCP client setup](reference/mcp-clients.md) — Explicit roots, safe configuration round trips and acceptance status.
- [Scoped stdio MCP server](reference/mcp-server.md) — Read-only workspace tools, explicit grants and bounded session lifecycle.
- [CLI Reference Manual](reference/cli.md) — Complete specification of all subcommands, options, and exit codes.
- [Directory Layout Reference](reference/directory-structure.md) — macOS Application Support filesystem paths and environment variables.
- [Architecture & Design Invariants](../../ARCHITECTURE.md) — System boundaries, design invariants, and module structure.
- [Security Model & Threat Boundaries](../../SECURITY.md) — Threat model, supply chain safeguards, and local data isolation.
