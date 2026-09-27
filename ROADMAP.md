# Kedvio Strategic Roadmap

This document outlines the evolutionary roadmap for Kedvio, balancing zero-daemon minimalism with cutting-edge local context optimization.

---

## 🚀 Pre-Public: V3 Context Optimization Powerhouse (Active Plan)

Before making the repository public, Kedvio is shipping **V3** to establish an unbeatable technological advantage over proxy-based solutions (Headroom / ExtraHeadroom) on macOS Apple Silicon.

### The 6 Core Capabilities (Zero Daemons, Zero Proxy Latency, 100% Private):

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

---

## 🎨 Pre-Public: Visual Branding & Media

- [ ] **Design Kedvio Brand Identity**:
  - Dark-mode optimized vector/SVG logo combining Apple Silicon and AI control plane motifs.
  - High-resolution SVG banner (`assets/banner.svg` or `assets/banner.png`) for `README.md` header.
- [ ] **Social Preview Image (Open Graph)**:
  - 1280x640 preview image for GitHub social cards and link unfurling (`assets/social-card.png`).
- [ ] **Interactive Terminal Demo Recording (VHS)**:
  - Create reproducible tape script (`docs/demo.tape`) with Charm VHS.
  - Record `kedvio setup`, `kedvio doctor`, and `kedvio savings` / `kedvio dashboard`.
  - Render lightweight animated GIF/WebP (`assets/demo.gif`).

---

## 📦 Post-Public: Distribution, Cross-Platform & Ecosystem

- [ ] **Cross-Platform Support (Linux)**:
  - Enable Linux (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`) release builds in CI.
  - Expand client adapter path resolution for Linux standard desktop/CLI environments.
- [ ] **Homebrew Tap & Formula**:
  - Create `homebrew-kedvio` tap or submit to homebrew-core once repository meets maturity criteria.
  - Automate formula updates in GitHub Actions release workflow.
- [ ] **Cargo Ecosystem Distribution**:
  - Publish crate to [crates.io](https://crates.io) (`cargo publish`).
  - Support `cargo binstall kedvio` for fast binary installation without local compilation.
- [ ] **Optional Menu-Bar Companion (`kedvio-bar`)**:
  - Decoupled native macOS Swift menu-bar app reading `metrics.jsonl` for users who desire an ambient GUI.
