# Kedvio Strategic Roadmap

This document outlines the evolutionary roadmap for Kedvio, balancing zero-daemon minimalism with cutting-edge local context optimization. Implementation specifications and verification checklists are tracked in [PLAN.md](PLAN.md).

---

## 🚀 Pre-Public: V3 Context Optimization Powerhouse (Active Plan / v0.2.0 Baseline)

Before making the repository public, Kedvio is shipping **V3** (`v0.2.0`) to establish a technological advantage over proxy-based solutions on macOS Apple Silicon.

### The 8 Core Capabilities (Zero Daemons, Zero Proxy Latency, 100% Private):

1. **Reversible Breadcrumb Compression (CCR Without Proxy)**:
   - Claude Code `PostToolUse` and OpenCode hooks persist full tool output to `~/.local/state/kedvio/artifacts/<sha256>.log`.
   - Injects a compact factual breadcrumb: `[Kedvio: Folded X lines. Run 'kedvio expand <id>' to inspect full output]`.
   - Implements `kedvio expand <id>` command so models can recover raw data on demand.
   - 0 daemons; executed strictly within sub-5ms transient hooks.

2. **Deterministic Prompt Cache Alignment (Prefix Stabilization)**:
   - Stabilizes and canonicalizes client configuration files (`claude.json`, `opencode.json`, `config.toml`).
   - Alphabetically sorts MCP tool definitions and canonicalizes instruction block ordering in `AGENTS.md` and `CLAUDE.md`.
   - Guarantees byte-identical prompt prefixes to achieve 90%+ Anthropic and OpenAI KV prompt cache hit rates.

3. **MCP Tool Schema Minification & TOON Compacting**:
   - Prunes redundant docstrings and compacts JSON schemas for registered MCP tools at install/config time.
   - Trims 5,000–10,000 base tokens off every prompt without altering tool execution.
   - Converts uniform JSON query outputs to TOON (Token-Oriented Object Notation) single-header tables in transient hooks, slashing output tokens by 40–60%.

4. **Adaptive Failure Learning (`kedvio learn`)**:
   - On-demand CLI command that scans recent local git commit history and compiler error logs.
   - Derives targeted agent behavioral rules (e.g. surgical file reads, command prefixing) and interactively updates workspace guidelines.

5. **AST-Aware File Outline Mode (`kedvio outline`)**:
   - Generates compact symbol skeletons (classes, methods, signatures) without function bodies.
   - Injects guidance into `AGENTS.md` prompting agents to inspect outlines before reading large files.

6. **Interactive Terminal Dashboard (`kedvio dashboard`)**:
   - Live visual savings monitor built with `ratatui` (or `crossterm`) reading `metrics.jsonl`.
   - Real-time token counts, dollar savings, and hook latency percentiles.
   - 0 background servers; runs only while the terminal tab is open.

7. **Smart RTK Execution Wrapper & Fallback Safety**:
   - Intercepts unsupported commands (`node`, `sed`, `cat`, `python`, `awk`, `agent-browser`, `kedvio`) to bypass RTK with `exec "$@"`, permanently eliminating `error: unrecognized subcommand` failures.
   - Auto-routes package manager tool invocations (`pnpm exec vitest`) to RTK's native parsers.
   - Configures `passthrough_max_chars = 250` for high compression on short outputs (`git status`, `git diff`).

8. **Self-Healing Diagnostics & Automated Repair (`kedvio doctor` / `repair`)**:
   - Validates checksums against receipts, tracks symlink health, detects wrapper drift, and repairs configurations while strictly preserving user-modified keys.

---

## 🎨 Pre-Public: Visual Branding & Media

- [x] **Design Kedvio Brand Identity**:
  - Dark-mode optimized vector/SVG logo (`assets/logo.svg` and `assets/logo.png`) for minimal README header.
  - 1280x640 Open Graph preview image for GitHub social cards and link unfurling (`assets/social-card.png`).
- [ ] **Interactive Terminal Demo Recording (VHS)**:
  - Create reproducible tape script (`docs/demo.tape`) with Charm VHS.
  - Record `kedvio setup`, `kedvio doctor`, and `kedvio savings` / `kedvio dashboard`.
  - Render lightweight animated GIF/WebP (`assets/demo.gif`).

---

## 🛡️ Pre-Public: Release & Live-Acceptance Quality Checks

- [ ] **Competitor-Grade Changelog & Release Notes Overhaul (Immediate Priority)**:
  - Eliminate robotic 600-line raw commit dumps in release notes.
  - Redesign `cliff.toml` and release workflow to filter internal test/CI/chore noise and group features under customer-centric headings.
  - Deliver human-curated release notes matching Repomix and Astro (executive summary, hero highlights, code examples, benchmark table, and collapsible commit log).
  - Update GitHub release `v0.2.0` with curated release notes ([docs/release/v0.2.0-release-notes.md](docs/release/v0.2.0-release-notes.md)).
- [ ] **Clean macOS Apple Silicon Live Acceptance Verification**:
  - Execute full acceptance procedure on clean macOS 14+ Apple Silicon machine with Claude Code and Codex per [docs/release/live-acceptance.md](docs/release/live-acceptance.md).
  - Verify managed runtimes (Python, Node), real MCP responses (Context7, Serena, Codebase Memory), and clean uninstallation.
- [ ] **Automated Release Workflow & Recovery Verification**:
  - Validate `.github/workflows/release.yml` candidate packaging and recovery procedures per [docs/release/maintainer-runbook.md](docs/release/maintainer-runbook.md).
  - Ensure SHA-256 digest creation and byte-for-byte artifact immutability.
- [ ] **Security, License & Secret Scans**:
  - Gitleaks validation (`.gitleaks.toml`) across git commit history.
  - Cargo deny check (`deny.toml`) for license compliance and duplicate dependency auditing.

---

## 📦 Pre-Public & Launch: Distribution, Cross-Platform & Ecosystem

- [ ] **Cross-Platform Support (Linux)**:
  - Enable Linux (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`) release builds in CI.
  - Expand client adapter path resolution for Linux standard desktop/CLI environments.
- [ ] **Homebrew Tap & Formula**:
  - Maintain `Formula/kedvio.rb` and create `homebrew-kedvio` tap or submit to homebrew-core once repository meets maturity criteria.
  - Automate formula updates in GitHub Actions release workflow.
- [ ] **Cargo Ecosystem Distribution**:
  - Verify `cargo publish --dry-run` and publish crate to [crates.io](https://crates.io).
  - Support `cargo binstall kedvio` for fast binary installation without local compilation.
- [ ] **Optional Menu-Bar Companion (`kedvio-bar`)**:
  - Decoupled native macOS Swift menu-bar app reading `metrics.jsonl` for users who desire an ambient GUI.

---

## 🌟 Post-Public: V4 Workspace Intelligence & Protocol Platform (`v0.3.0` – `v0.5.0`)

V4 closes the competitive gaps with Repomix, Extra Headroom, RTK, and Aider, establishing Kedvio as the comprehensive zero-daemon context platform.

### Phase 4.1: Workspace Context Intelligence (`v0.3.0`)
- [ ] **Whole-Workspace Context Bundler (`kedvio pack`)**:
  - Native Rust alternative to Repomix with tiered compaction.
  - Core files in full source; secondary files reduced to AST skeletons (`kedvio outline`); JSON/CSV fixtures converted to TOON tables.
  - Hard token budget enforcement (`--max-tokens 32000`).
  - Automated Secret & PII redactor (Gitleaks pattern scanning).
  - Formats: `--format xml`, `--format markdown`, `--format json`.
- [ ] **Global Cross-File Symbol Dependency Graph (`kedvio map`)**:
  - Cross-file symbol extraction across workspace files.
  - In-memory graph builder with PageRank power-iteration ranking.
  - Compact 500-token architectural skeleton for injection into `AGENTS.md` or system prompts.

### Phase 4.2: KV Cache Telemetry & Headless MCP Server (`v0.4.0`)
- [ ] **Non-Invasive Prompt Cache Telemetry**:
  - Local transcript parser for Claude Code (`~/.claude/projects/`) and Codex session logs.
  - Extracts `cache_read_input_tokens`, `cache_creation_input_tokens`, and standard tokens.
  - Dedicated **Prompt Cache Efficiency** gauge and dollar savings calculation in `kedvio dashboard` and `kedvio savings --cache`.
- [ ] **Headless Stdio MCP Server (`kedvio serve --mcp`)**:
  - Standard JSON-RPC 2.0 MCP server over `stdio`.
  - Exposes `kedvio_outline`, `kedvio_pack`, `kedvio_expand`, and `kedvio_map`.
  - Zero-proxy integration with Cursor (`~/.cursor/mcp.json`), Windsurf, VS Code, and Claude Desktop.

### Phase 4.3: Ambient Companion & Distribution Ecosystem (`v0.5.0`)
- [ ] **Native macOS Menu-Bar Companion (`apps/kedvio-bar/`)**:
  - Decoupled native Swift/SwiftUI menu bar application reading `~/.local/state/kedvio/metrics.jsonl` via `FSEventStream`.
- [ ] **CI Token Budget Action (`actions/kedvio-action/`)**:
  - Pre-packaged GitHub Action to enforce PR context budgets.
