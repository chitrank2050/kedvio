# Quickstart Guide

This guide walks you through setting up Kedvio to manage tools and context optimization for your AI coding agents.

## Installation

### Method 1: Standalone Script (Recommended)

Kedvio is distributed as a single native binary for macOS on Apple Silicon. Install it with:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

This verifies the release SHA-256 checksum and installs the binary to `~/.local/bin/kedvio`. Ensure `~/.local/bin` is in your shell `PATH`:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

### Method 2: From Source

If you have a Rust toolchain installed:

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo install --path .
```

---

## Initial Setup

Run the interactive setup wizard:

```bash
kedvio setup
```

Kedvio will:
1. Detect installed AI coding clients (`Claude Code`, `Codex`, `OpenCode`).
2. Download and verify tool packages (RTK, MarkItDown, Context7, Serena, Ponytail, Codebase Memory).
3. Write format-preserving client configuration files with automatic backups.
4. Install prompt hardening instructions (`AGENTS.md`) enforcing surgical reads and token discipline.

### Non-Interactive (Scripted) Setup

For CI pipelines or automated container environments:

```bash
# Preview actions without touching any files
kedvio plan --client opencode

# Execute setup with affirmative answers
kedvio setup --client opencode --yes
```

---

## Verifying Your Installation

Check the health of your environment, configurations, and installed tools:

```bash
kedvio doctor
```

If any configuration has drifted or file permissions were modified, repair them automatically:

```bash
kedvio repair
```

---

## Next Steps

- [Managing Addons](file:///Users/chitrank/dev/github-chitrank2050/kedvio/docs/addons/overview.md) — Learn how to enable and disable heavy MCP servers to protect your agent's context window.
- [OpenCode & Local Models](file:///Users/chitrank/dev/github-chitrank2050/kedvio/docs/clients/opencode.md) — Optimize OpenCode when running local Apple Silicon models like Qwen 27B on oMLX.
- [Claude Code Integration](file:///Users/chitrank/dev/github-chitrank2050/kedvio/docs/clients/claude-code.md) — Configure Claude Code hooks and output folding.
