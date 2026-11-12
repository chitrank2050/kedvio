---
title: "Quickstart Walkthrough"
description: "Quickstart Walkthrough usage, behavior and limits for the Kedvio CLI."
slug: "getting-started/quickstart"
---

This walkthrough takes you from zero to running Kedvio with your AI coding agents on macOS Apple Silicon.

---

## 1. Installation

### Release installer

Public distribution remains on hold. For an authorized checkout or an accessible GitHub release, use the maintained installer; private assets require authentication. This command is not a promise that anonymous installation is available:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

The script verifies SHA-256 archive checksums and installs `kedvio` to `~/.local/bin`. Add this directory to your `$PATH` if it isn't already there:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

### Compiling from Source

If you prefer building from source using Rust:

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo install --path .
```

---

## 2. Initial Setup & Agent Configuration

Run setup in your terminal:

```bash
kedvio setup
```

The setup wizard detects installed agents (Claude Code, OpenAI Codex CLI, OpenCode) and prompts you to configure them:

1. Downloads catalog-pinned tools into isolated installation directories.
2. Formats client configuration files (`~/.claude/settings.json`, `~/.config/opencode/opencode.json`, `~/.codex/config.toml`) while retaining custom user settings and comments.
3. Maintains supported managed instruction blocks while preserving user-authored content outside them.

### Non-Interactive / CI Setup

To run setup non-interactively in automation or container pipelines:

```bash
# Preview setup without changing client configuration
kedvio plan --client opencode

# Apply setup non-interactively
kedvio setup --client opencode --yes
```

---

## 3. Verify System Health

Run doctor to verify that tool binaries, symlinks, and format-preserving configs match catalog checksums:

```bash
kedvio doctor
```

Review any findings before repairing supported owned state:

```bash
kedvio repair --yes
```

---

## 4. First Optimizations

### Inspect Code Skeletons Without Blowing Context

Before letting an agent read large files, inspect their symbol signatures and line ranges:

```bash
kedvio outline src/main.rs
```

Agents use these emitted line ranges (e.g. `L025-L048`) to make surgical reads instead of filling the prompt buffer.

### Minify MCP Tool Schemas

Compact explicitly embedded tool metadata in supported configuration files. Dynamic registrations may have no embedded metadata and remain unchanged; configuration-byte reduction is not prompt-token savings:

```bash
kedvio mcp compact
```

### Inspect Local Measurements

Launch the interactive terminal dashboard to inspect recorded byte reductions and separately consented cache observations. These measurements do not establish provider-billed savings:

```bash
kedvio dashboard
```

Press `q` or `Esc` to return to your shell. The dashboard process exits; separately launched MCP sessions and managed tools have independent lifetimes.

---

## Next Steps

- [CLI Reference Manual](../reference/cli.md): Commands, flags and limitations.
- [Claude Code Integration](../clients/claude-code.md): Configure transient hooks, TOON compacting, and reversible breadcrumbs.
- [OpenCode & Local Models](../clients/opencode.md): Optimize Qwen 27B on Apple Silicon using outline reads.
- [Managing Addons](../addons/overview.md): Toggle heavy tools dynamically.
