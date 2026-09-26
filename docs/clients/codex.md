# Codex CLI Client Guide

Kedvio configures OpenAI Codex CLI with format-preserving configuration files and hardened prompt instructions.

## Managed Configurations

When running `kedvio setup --client codex`:
- **`~/.codex/config.toml`**:
  - Registers MCP servers (`serena`, `context7`, `codebase-memory`).
  - Formats stdio arguments with absolute paths.
- **`AGENTS.md` Instructions**:
  - Injects Kedvio token-economy directives and surgical tool execution guidelines.

## Dynamic Addon Control

To toggle Codex MCP servers:

```bash
# Disable Codebase Memory for Codex
kedvio mcp disable codebase-memory --client codex

# Re-enable when needed
kedvio mcp enable codebase-memory --client codex
```

## Prompt Hardening

Codex reads project instructions from `AGENTS.md` in the current workspace. Kedvio manages a dedicated block inside `AGENTS.md`:

```markdown
<!-- BEGIN KEDVIO MANAGED -->
When running verbose CLI commands such as cargo test, cargo clippy,
git status, or pytest, prefix them with rtk when the local installation
supports it (for example, rtk cargo test).
<!-- END KEDVIO MANAGED -->
```

Kedvio guarantees that your custom rules outside this block are never overwritten.
