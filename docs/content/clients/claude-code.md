---
title: "Claude Code Integration Guide"
description: "Claude Code Integration Guide usage, behavior and limits for the Kedvio CLI."
slug: "clients/claude-code"
---

Kedvio integrates with the Claude Code CLI to provide zero-daemon context optimization, transient `PostToolUse` hooks, TOON tabular output compacting, and reversible breadcrumbs.

---

## 1. Managed Configurations

When you configure Claude Code (`kedvio setup --client claude`), Kedvio updates:

- `~/.claude.json`: supported user MCP registrations.
- `~/.claude/settings.json`: supported hooks and settings. Client adapters preserve unrelated configuration content.
- Workspace `AGENTS.md` & `CLAUDE.md`: Injects token-economy rules (e.g. outline-first inspection, surgical reads) with deterministic block sequencing.

---

## 2. Transient Output Optimization & TOON Compacting

Claude Code supports native `PostToolUse` hooks. Kedvio provides an opt-in, transient Bash optimizer that intercepts noisy tool outputs before they reach the model:

```bash
# Enable transient output optimizer for Claude Code
kedvio optimize enable --client claude

# Disable optimizer anytime
kedvio optimize disable
```

### What the Optimizer Hook Does

1. **Repetition Folding:** Collapses identical consecutive lines (e.g. build logs, progress bars, test runs) into concise indicators (`[repeated N times]`).
2. **TOON Tabular Compacting:** Transforms supported homogeneous flat scalar JSON tables from Bash output when the result is smaller. Nested, heterogeneous or otherwise unsupported data remains unchanged; this is not general MCP interception.
3. **Reversible Breadcrumbs:** Whenever an output is folded or compacted, the full raw output is preserved in the local artifact store (`<Kedvio root>/artifacts/<sha256>.log`). The agent receives a factual breadcrumb:

   ```text
   [Kedvio: Folded 142 lines (saved 18 KB). Retrieve full output with 'kedvio expand 7a9f1c2d']
   ```

4. **Bounded Input:** Malformed, unsupported or oversized payloads produce no replacement. The payload cap is 256 KiB. This does not establish a sub-5ms execution guarantee; artifact persistence and startup add latency.

---

## 3. Reversing & Inspecting Stored Artifacts

When an agent needs the complete, uncompressed output, it invokes `kedvio expand <id>`:

```bash
# Expand full original output to stdout
kedvio expand 7a9f1c2d

# Read only first 30 lines
kedvio expand 7a9f1c2d --head 30

# List stored artifacts or prune old logs
kedvio artifacts list
kedvio artifacts prune --days 7 --max-mb 50
```

---

## 4. MCP Schema Minification

Kedvio can compact explicitly embedded JSON/JSONC tool metadata. Normal dynamic registrations remain unchanged; this does not rewrite schemas discovered from a running MCP server or prove prompt-token savings:

```bash
# Minify schemas for Claude Code
kedvio mcp compact --client claude

# Reclaim context by disabling heavy tools when not in use
kedvio mcp disable serena --client claude

# Re-enable Serena for cross-file symbol refactoring
kedvio mcp enable serena --client claude
```
