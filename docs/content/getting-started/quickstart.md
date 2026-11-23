---
title: "Quickstart Walkthrough"
description: "Quickstart Walkthrough usage, behavior and limits for the Kedvio CLI."
slug: "getting-started/quickstart"
---

This walkthrough takes you from zero to running Kedvio with your AI coding agents on macOS Apple Silicon.

---

## 1. Installation

### Install the latest release

Run this on Apple Silicon:

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

The installer resolves the latest stable release, verifies its checksum, and installs to `$HOME/.local/bin`. For a reproducible install, set `KEDVIO_VERSION` to the release tag when invoking the script.

Run `kedvio --version` after installation. If the command is not found, add `$HOME/.local/bin` to your `PATH`.

### Compiling from Source

If you prefer building from source using Rust:

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo install --path . --locked
```

---

> [!NOTE]
> These docs track the source branch. If your installed release does not recognize an option, check `kedvio <command> --help` and consult the docs at your release tag.

## 2. Optional Integrations & Agent Configuration

Core workspace tools are available immediately after installation. They require no tool-server setup:

```bash
kedvio outline src/main.rs
kedvio pack . --format json --max-tokens 12000
kedvio map . --focus src/main.rs --max-tokens 500
```

Run setup in your terminal:

```bash
kedvio setup
```

The setup wizard asks which tools and agents (Claude Code, OpenAI Codex CLI, OpenCode) you want. Choices start unchecked. Codebase Memory is separately selected and labeled as starting a detached local daemon; it is not part of the recommended bundle. It then:

1. Downloads only selected catalog-pinned tools and their required runtimes into isolated directories.
2. Formats client configuration files (`~/.claude/settings.json`, `~/.config/opencode/opencode.json`, `~/.codex/config.toml`) while retaining custom user settings and comments.
3. Maintains supported managed instruction blocks while preserving user-authored content outside them.

### Choose a preset

Preview a preset, then apply the same selection:

```bash
kedvio plan --preset recommended
kedvio setup --preset recommended
```

- **Recommended** installs the standard bundle and excludes Codebase Memory.
- **Full** enables every compatible catalogue tool, including Codebase Memory and its third-party detached daemon.
- **Conservative** installs the catalogue, leaves Codebase Memory as the only active catalogue MCP server, enables Codex steering when targeted, and turns on local aggregate metrics.

Presets target Claude Code, Codex and OpenCode by default. Add `--client opencode` to both commands to target OpenCode only. Transcript ingestion requires separate consent. See the [setup reference](../reference/cli.md#kedvio-setup) for flags and configuration details.

For automation, use `--yes` with a preset or explicit tool list. Add `--dry-run` to preview an exact tool selection:

```bash
kedvio setup --tools context7,rtk --client opencode --dry-run --json
kedvio setup --tools context7,rtk --client opencode --yes --json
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
