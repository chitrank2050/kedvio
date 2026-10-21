# Managing Addons & Context Economy

Kedvio treats heavier tool integrations as optional, modular addons that you can enable, disable, and compact on demand to preserve context window bandwidth.

---

## The Context Window Problem

Every MCP server registered with an AI coding client injects full JSON schema definitions into the initial system prompt on every turn:

- **Serena (unpruned):** ~30 tools (~8,000 tokens)
- **Context7:** 5 tools (~1,500 tokens)
- **Codebase Memory:** 8 tools (~2,500 tokens)
- **Base client tools:** 15 tools (~4,000 tokens)

This easily inflates the baseline prompt footprint to **16,000–25,000 tokens** before your conversation even starts.

On cloud models like Claude 3.5 Sonnet, this rapidly accumulates API costs. On local models (e.g. Qwen 27B on Apple Silicon), it consumes precious unified memory bandwidth and forces premature auto-compaction.

---

## 1. Schema Minification (`kedvio mcp compact`)

Instead of completely disabling a tool you need, Kedvio can strip verbose description fluff and redundant JSON whitespace while preserving tool names, argument types, required fields, and enums:

```bash
# Minify schemas across all clients
kedvio mcp compact

# Minify schemas for a specific client
kedvio mcp compact --client claude

# Restore original uncompacted schemas from backup
kedvio mcp uncompact --client claude
```

This single command trims **5,000–10,000 base tokens** from your prompt while keeping agent tool execution 100% compatible.

---

## 2. Dynamic Tool Toggling

When doing focused tasks (e.g. writing unit tests or running builds) where documentation search or cross-file symbol indexing is not needed, turn them off to maximize turn speed:

### Listing Registered Addons

```bash
kedvio mcp list
```

Example output:

```text
Configured MCP Tools:
  • serena:
      - claude: enabled
      - opencode: disabled
  • context7:
      - claude: enabled
      - opencode: enabled
  • codebase-memory:
      - claude: enabled
      - opencode: disabled
```

### Disabling an Addon

```bash
# Disable for all clients
kedvio mcp disable serena

# Disable for a specific client
kedvio mcp disable serena --client opencode
```

### Re-Enabling an Addon

When you need semantic code navigation or documentation search:

```bash
kedvio mcp enable serena --client opencode
```

All modifications preserve existing user comments, indentation, and custom keys using format-preserving JSON and TOML engines.
