# Kedvio

[![CI](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml/badge.svg)](https://github.com/chitrank2050/kedvio/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Platform](https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-black.svg)]()
[![Architecture](https://img.shields.io/badge/runtime-0%20Daemons%20%7C%200%20MB%20RAM-success.svg)]()

> **Zero-overhead tool manager & context optimizer for AI coding agents.**  
> Install MCP servers, compress CLI tool outputs with RTK, and enforce surgical prompt economy across Claude Code, Codex, and OpenCode — without background daemons or network proxies.

---

## ⚡ Quickstart (30 Seconds)

Install the standalone Kedvio binary for macOS on Apple Silicon:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

Then configure your detected AI coding agents:

```bash
# 1. Select detected clients, then install and configure tools
kedvio setup

# 2. Verify configuration and component health
kedvio doctor
```

*(Ensure `~/.local/bin` is on your `PATH`. To build from source, see [Building from source](#building-from-source).)*

---

## 🧠 The Kedvio Mental Model: Lean Core vs Dynamic Addons

Local LLMs (e.g. Qwen 27B on Apple Silicon / oMLX) and frontier models alike suffer when system prompts are flooded with dozens of heavy tool schemas. Kedvio partitions tool management into an **ultra-lean core** and **dynamic, on-demand addons**:

```text
┌─────────────────────────────────────────────────────────────────────────┐
│                           KEDVIO LEAN CORE                              │
│  • Smart Instructions (AGENTS.md: surgical reads, token economy)        │
│  • RTK Output Optimizer (rewrites verbose CLI commands)                 │
│  • Shell Profile PATH & Local Privacy Ledger                            │
│  • Baseline prompt footprint: < 1,000 tokens  |  0 MB background daemon │
└────────────────────────────────────┬────────────────────────────────────┘
                                     │
                 ┌───────────────────┴───────────────────┐
                 ▼                                       ▼
    ┌─────────────────────────┐             ┌─────────────────────────┐
    │    DYNAMIC ADDONS       │             │   NATIVE HOOKS & PLUGINS│
    │  Enable/Disable on fly: │             │  Fail-open, sub-ms:     │
    │  • Serena (Code LSP)    │             │  • Bash repetition fold │
    │  • Context7 (Docs)      │             │  • MarkItDown converter │
    │  • Codebase Memory      │             │  • RTK CLI compressor   │
    └─────────────────────────┘             └─────────────────────────┘
```

Kedvio operates as a **control plane**: it writes format-preserving configurations and exits. When your agent runs, it talks directly to tools via native stdio. Kedvio is never resident in memory.

---

## 🥊 Why Kedvio?

| Feature | Kedvio | AI Gateways / Proxies (Headroom, LiteLLM) | Manual Config Editing |
| :--- | :--- | :--- | :--- |
| **Runtime Overhead** | **0 MB RAM** (exits after setup) | 100–500 MB resident memory | 0 MB |
| **Network Latency** | **0 ms** (direct stdio) | Added hop (10–50 ms) | 0 ms |
| **Failure Mode** | **Fail-open** native hooks | Agent hangs if proxy dies | Hard crash on JSON syntax error |
| **Context Protection** | **Dynamic toggles** (`kedvio mcp`) | Truncation heuristics | Manual JSON editing |
| **Audit & Reversibility** | **Full backups & rollback** | In-flight only | Git stash / manual recovery |
| **Privacy** | **Zero telemetry / local ledger** | Often requires remote API | Local |

---

## 🛠️ Command Cheatsheet

### 1. Agent Setup & Diagnostics
```bash
kedvio setup                 # Interactive wizard (auto-detects Claude, Codex, OpenCode)
kedvio setup --client opencode --yes # Non-interactive scripted setup
kedvio doctor                # Verify configs, tools, and check for drift
kedvio repair                # Automatically fix broken paths or drifted settings
kedvio status                # View installed tools and client integration states
kedvio clients               # List detected AI agents on your machine
kedvio plan                  # Preview pending changes without modifying files
```

### 2. Addon & Context Management
Toggle heavy MCP tools on the fly to prevent context window overflow:
```bash
kedvio mcp list              # Show configured MCP tools and status across clients
kedvio mcp disable serena    # Disable Serena across all clients to free ~3k tokens
kedvio mcp enable serena --client claude # Enable Serena specifically for Claude
```
*(Alias: `kedvio addon list`, `kedvio addon enable`, `kedvio addon disable`)*

### 3. Context & Token Savings
```bash
kedvio savings               # View local aggregate byte and token savings
kedvio savings --include-rtk # Query RTK's global CLI output reduction metrics
kedvio savings --json        # Machine-readable JSON for monitoring
kedvio benchmark             # Benchmark local hooks, ledger, and compression latency
kedvio metrics enable        # Opt into local aggregate savings accounting
kedvio metrics status        # Check local ledger event count and storage status
```

### 4. Lifecycle & Updates
```bash
kedvio update                # Update tools to pinned catalog versions
kedvio rollback              # Revert a tool to its previous version
kedvio uninstall             # Cleanly revert all Kedvio-managed configs
```

---

## 🤖 Supported Agents

- **Claude Code CLI**: Native hooks, PostToolUse bash output folding, format-preserving `~/.claude/settings.json` management.
- **OpenCode CLI**: Apple Silicon local model optimization (oMLX, Qwen 27B), native output plugin, tuned Serena context profiles.
- **Codex CLI**: Hardened `AGENTS.md` surgical-read instructions and RTK prefix rewriting.

---

## 🔒 Privacy & Architecture Principles

- **Zero Telemetry**: No cloud telemetry, no analytics, no accounts.
- **Local Aggregate Ledger**: Metrics recording is local, opt-in, fail-open, and aggregates byte counts only. Never records prompts, documents, or credentials.
- **Format-Preserving Edits**: Uses AST-aware JSON and TOML modifiers to respect user comments and manual customizations.
- **Atomic Rollbacks**: Every modification creates an automatic timestamped backup with receipt verification.

---

## 📚 Documentation

- [Getting Started & Quickstart](docs/getting-started/quickstart.md)
- [Client Integration Guides](docs/clients/)
  - [Claude Code Integration](docs/clients/claude-code.md)
  - [OpenCode & Local Models (Apple Silicon / oMLX)](docs/clients/opencode.md)
  - [Codex CLI Integration](docs/clients/codex.md)
- [Addon & Context Guide](docs/addons/overview.md)
- [Architecture Deep Dive](ARCHITECTURE.md)
- [Security Model & Guarantees](SECURITY.md)
- [Maintainer Release Runbook](docs/release/maintainer-runbook.md)
- [Machine-Readable Index (`llms.txt`)](llms.txt)

---

## 🏗️ Building from source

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

## 📄 License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
