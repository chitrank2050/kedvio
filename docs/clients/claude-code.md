# Claude Code Integration Guide

Kedvio integrates with the Claude Code CLI to provide zero-daemon context optimization, transient `PostToolUse` hooks, TOON tabular output compacting, and reversible breadcrumbs.

---

## 1. Managed Configurations

When you configure Claude Code (`kedvio setup --client claude`), Kedvio updates:

- `~/.claude/settings.json`: Formats MCP server entries, registers RTK and MarkItDown hook scripts, and manages tool enablement states. Existing custom configurations and comments are preserved.
- Workspace `AGENTS.md` & `CLAUDE.md`: Injects token-economy rules (e.g. outline-first inspection, surgical reads) with deterministic block sequencing.

---

## 2. Transient Output Optimization & TOON Compacting

Claude Code supports native `PostToolUse` hooks. Kedvio provides an opt-in, transient Bash optimizer that intercepts noisy tool outputs before they reach the model:

```bash
# Enable transient output optimizer for Claude Code
kedvio optimize enable --client claude

# Disable optimizer anytime
kedvio optimize disable --client claude
```

### What the Optimizer Hook Does:

1. **Repetition Folding:** Collapses identical consecutive lines (e.g. build logs, progress bars, test runs) into concise indicators (`[repeated N times]`).
2. **TOON Tabular Compacting:** Transforms uniform JSON arrays emitted by CLI or MCP queries into compact single-header TOON (Token-Oriented Object Notation) tables, slashing output tokens by 40–60%.
3. **Reversible Breadcrumbs:** Whenever an output is folded or compacted, the full raw output is preserved in the local artifact store (`~/.local/state/kedvio/artifacts/<sha256>.log`). The agent receives a factual breadcrumb:
   ```text
   [Kedvio: Folded 142 lines (saved 18 KB). Retrieve full output with 'kedvio expand 7a9f1c2d']
   ```
4. **Sub-5ms Fail-Open Guarantee:** If the hook encounters any error, timeout, or payload exceeding 256 KiB, it immediately exits 0 and passes the original output through unmodified. Claude Code never hangs.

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

Every registered MCP server inflates Claude's system prompt. Kedvio can minify tool schemas by stripping redundant descriptions and whitespace:

```bash
# Minify schemas for Claude Code
kedvio mcp compact --client claude

# Reclaim context by disabling heavy tools when not in use
kedvio mcp disable serena --client claude

# Re-enable Serena for cross-file symbol refactoring
kedvio mcp enable serena --client claude
```
