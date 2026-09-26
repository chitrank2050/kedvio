# Claude Code Client Guide

Kedvio integrates with Claude Code CLI by configuring native tools, prompt hardening rules, and optional output folding hooks.

## Managed Configurations

When running `kedvio setup --client claude`, Kedvio manages:
- **`~/.claude/settings.json`**:
  - Registers MCP tools (`serena`, `context7`, `codebase-memory`).
  - Attaches `PreToolUse` hook for MarkItDown document conversion.
  - Registers RTK output optimization rewriting.
- **`AGENTS.md` (or instructions block)**:
  - Injects token economy rules: surgical file reads, targeted diff replacements, and concise reasoning.

## Output Optimization (PostToolUse Hook)

Claude Code supports native `PostToolUse` Bash hooks to fold consecutive repetitive output lines (e.g. lengthy test suites, compiler warnings, or build logs).

### Enabling Optimizer
```bash
kedvio optimize enable --client claude
```

### How it Works
1. When a Bash tool emits stdout, Kedvio's native hook checks if repeated lines can be compressed.
2. Consecutive identical lines are replaced with `[repeated N times]`.
3. If output does not compress or exceeds the 256 KiB safety threshold, it fails open without alteration.
4. Latency impact is sub-millisecond (< 0.1 ms in-process).

### Disabling Optimizer
```bash
kedvio optimize disable --client claude
```

## Managing Claude Addons

To keep Claude's prompt lean, disable heavy MCPs when not actively performing semantic code navigation:

```bash
# Check Claude MCP status
kedvio mcp list

# Disable Serena to free ~3k tokens of LSP tool schemas
kedvio mcp disable serena --client claude

# Re-enable Serena when performing cross-file symbol refactoring
kedvio mcp enable serena --client claude
```
