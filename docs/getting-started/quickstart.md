# Quickstart

This walkthrough takes you from zero to running Kedvio with your coding agents.

## Installation

### Script installation

The easiest way on macOS Apple Silicon is the standalone installer:

```bash
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/install.sh | sh
```

The script verifies the archive checksum and places `kedvio` into `~/.local/bin`. Add it to your `PATH` if it isn't already there:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

### Building from source

If you prefer compiling locally:

```bash
git clone https://github.com/chitrank2050/kedvio.git
cd kedvio
cargo install --path .
```

---

## Initial setup

Run setup in your terminal:

```bash
kedvio setup
```

The interactive prompt detects installed agents (Claude Code, Codex, OpenCode) and lets you pick which ones to configure. It will:
1. Download catalog-pinned tools and runtimes.
2. Update your client config files while preserving comments and custom settings.
3. Add surgical read guidelines to your workspace `AGENTS.md`.

### Scripted setup

To run setup non-interactively in scripts or CI:

```bash
# Preview changes first
kedvio plan --client opencode

# Apply without interactive prompts
kedvio setup --client opencode --yes
```

---

## Checking your setup

Run doctor to verify that tools are intact and configurations match the catalog:

```bash
kedvio doctor
```

If a symlink broke or a configuration drifted, run repair to re-apply the pinned state:

```bash
kedvio repair
```

---

## Next steps

- [Managing addons](../addons/overview.md): Turn heavy MCP tools on or off to preserve context.
- [OpenCode and local models](../clients/opencode.md): Run smoothly with local models like Qwen 27B on Apple Silicon.
- [Claude Code](../clients/claude-code.md): Configure hooks and bash output folding.
