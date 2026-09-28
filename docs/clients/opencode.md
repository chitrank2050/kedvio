# OpenCode & Local Models Guide

OpenCode paired with local models (such as Qwen 27B on Apple Silicon using oMLX, Ollama, or LM Studio) delivers fast, offline AI pair programming. However, unified memory bandwidth and context length heavily dictate turn latency.

When multiple full-featured MCP servers are registered, raw tool schemas alone can consume 15,000–25,000 tokens on every turn, triggering premature context compaction and severe generation slowdowns.

Kedvio optimizes OpenCode for local Apple Silicon inference through five targeted layers:

---

## 1. AST-Aware Symbol Outlines (`kedvio outline`)

Local models frequently fill their context buffer by reading entire multi-hundred line files just to locate a single method signature. 

Kedvio provides `kedvio outline <path>` to extract exact symbol line spans (`L<start>-L<end>`):

```bash
# Extract classes, functions, and signatures with line numbers
kedvio outline src/service.rs
```

Managed workspace instructions in `AGENTS.md` instruct OpenCode to run `kedvio outline` first, then call its native `read` tool with precise `offset` and `limit` parameters (e.g. `read(path="src/service.rs", offset=38, limit=25)`).

---

## 2. MCP Schema Minification (`kedvio mcp compact`)

Stripping redundant verbose docstrings and whitespace from tool schemas reclaims 5,000–10,000 tokens of prompt context:

```bash
# Minify schemas for OpenCode
kedvio mcp compact --client opencode
```

Tool names, parameter types, required fields, and enums remain 100% intact for tool calling compatibility.

---

## 3. Serena Tool Profile Pruning

By default, Serena registers over 30 tools, many of which duplicate OpenCode's native primitives (`read_file`, `list_dir`, `bash`). 

Kedvio configures Serena with the `--context claude-code` profile, pruning overlapping tools and retaining only code navigation capabilities (`find_symbol`, `get_definition`, `get_references`). This eliminates roughly 3,500 tokens of redundant schemas.

---

## 4. Native Output Folding Plugin

Build logs and test commands can flood terminal buffers. Kedvio provides an OpenCode plugin that folds consecutive identical lines into compact breadcrumbs:

```bash
# Install and enable the OpenCode plugin
kedvio optimize enable --client opencode

# Disable the plugin anytime
kedvio optimize disable --client opencode
```

This installs `~/.config/opencode/plugins/kedvio-output-optimizer.js`. When a command emits repetitive progress lines or identical warnings, the plugin collapses them into `[repeated N times]` and saves raw output to the local artifact store, retrievable via `kedvio expand <id>`.

---

## 5. Dynamic Addon Toggling

When performing targeted edits where semantic code intelligence or documentation lookups are unnecessary, disable heavy MCP servers to maximize generation speed:

```bash
# Disable heavy MCP servers for OpenCode
kedvio mcp disable serena --client opencode
kedvio mcp disable context7 --client opencode

# Check active tools
kedvio mcp list

# Re-enable Serena during cross-file refactoring
kedvio mcp enable serena --client opencode
```
