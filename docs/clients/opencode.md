# OpenCode & Local Model Guide

Kedvio provides first-class support for OpenCode CLI, with tailored optimizations for local LLMs running on Apple Silicon (e.g. Qwen 27B on oMLX / Ollama / LM Studio).

## The Challenge with Local Models

Local models running on unified memory architectures (like Apple Silicon M-series) have fixed context windows and strict token generation speeds:
- Injecting 50+ tool schemas floods the system prompt with 20,000+ tokens before the agent starts.
- Heavy tools cause premature auto-compaction loops and memory exhaustion.

Kedvio solves this with **Pruned Context Profiles** and **Dynamic Addon Management**.

---

## 1. Serena Tool Schema Pruning

When Kedvio configures OpenCode, it configures Serena with the specialized `--context claude-code` profile instead of the generic `--context agent` profile.

### Why this matters:
OpenCode already provides native built-in tools for:
- Reading files (`read`)
- Writing/creating files (`write`)
- Executing bash commands (`bash`)
- Finding files (`glob`)
- Pattern search (`grep`)

The standard Serena agent profile duplicates all of these with redundant tool schemas. Kedvio's profile prunes the duplicates, keeping only semantic LSP navigation tools (`find_symbol`, `get_definition`, `get_references`, `show_outline`).
- **Token reduction**: Frees ~3,500 tokens from the system prompt on every single turn.

---

## 2. Hardened Instructions (`AGENTS.md`)

Kedvio writes token-economy guidelines into OpenCode's instructions:
- **Surgical Reads**: For OpenCode's `read` tool, always pass `offset` and `limit` (e.g. `limit: 100`). Never read full files over 150 lines without limits.
- **Surgical Edits**: Targeted line-range replacements rather than full-file rewrites.
- **Concise Reasoning**: 1–2 bullet points before tool actions.
- **RTK CLI Optimization**: Prefix verbose commands with `rtk` (e.g. `rtk cargo test`, `rtk git status`).

---

## 3. Dynamic MCP Toggling

When working within tight context limits (e.g. 40k–65k tokens), disable heavy tools until needed:

```bash
# Disable Serena and Context7 for pure coding/refactoring
kedvio mcp disable serena --client opencode
kedvio mcp disable context7 --client opencode

# List active state
kedvio mcp list

# Re-enable Serena when deep LSP symbol search is needed
kedvio mcp enable serena --client opencode
```

---

## 4. Native Output Optimizer Plugin

OpenCode supports native JavaScript plugins in `~/.config/opencode/plugins/`. Kedvio provides an embedded repetition-folding plugin:

```bash
# Enable output folding plugin for OpenCode
kedvio optimize enable --client opencode
```

This installs `~/.config/opencode/plugins/kedvio-output-optimizer.js`, which intercepts lengthy tool outputs and collapses repeating lines, reducing context consumption by up to 90% during compiler and test runs.
