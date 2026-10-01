# Quickstart Walkthrough

This walkthrough takes you from zero to running Kedvio with your AI coding agents on macOS Apple Silicon.

---

## 1. Installation

### Standalone Script (Recommended)

Install the precompiled Apple Silicon binary directly:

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

1. Downloads catalog-pinned tools into isolated sandbox directories.
2. Formats client configuration files (`~/.claude/settings.json`, `~/.config/opencode/opencode.json`, `~/.codex/config.toml`) while retaining custom user settings and comments.
3. Injects token-economy guidelines and deterministic ordering into your workspace `AGENTS.md`.

### Non-Interactive / CI Setup

To run setup non-interactively in automation or container pipelines:

```bash
# Preview actions without modifying disk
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

If any symlink or configuration key drifts, run repair to restore canonical alignment:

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

Strip redundant JSON schema descriptions to reclaim 5,000–10,000 base prompt tokens:

```bash
kedvio mcp compact
```

### Monitor Live Token Savings

Launch the interactive terminal dashboard to monitor context reductions and cost savings in real time:

```bash
kedvio dashboard
```

Press `q` or `Esc` to return to your shell. Kedvio exits with 0 lingering background daemons and 0 resident memory.

---

## Next Steps

- [CLI Reference Manual](../reference/cli.md): Full reference for all 19 subcommands.
- [Claude Code Integration](../clients/claude-code.md): Configure transient hooks, TOON compacting, and reversible breadcrumbs.
- [OpenCode & Local Models](../clients/opencode.md): Optimize Qwen 27B on Apple Silicon using outline reads.
- [Managing Addons](../addons/overview.md): Toggle heavy tools dynamically.
