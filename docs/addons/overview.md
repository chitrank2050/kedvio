# Managing Addons & Context Economy

Kedvio treats heavy tool integrations as **Addons** that can be toggled on demand to keep your agent's context window lean.

## Why Dynamic Addons?

Every MCP server registered with an AI coding agent injects its JSON Schema into the system prompt. With 4 or 5 full MCP servers active:
- **Serena (generic)**: ~30 tools (~8,000 tokens)
- **Context7**: ~5 tools (~1,500 tokens)
- **Codebase Memory**: ~8 tools (~2,500 tokens)
- **Base agent tools**: ~15 tools (~4,000 tokens)

**Total initial overhead: ~16,000 tokens** before the model reads a single line of your code!

For cloud models (Claude 3.5 Sonnet), this increases per-turn API costs. For local models (Qwen 27B on Apple Silicon), it triggers premature auto-compaction and slowdowns.

---

## The `kedvio mcp` / `kedvio addon` Commands

Kedvio provides first-class CLI commands to inspect and toggle MCP servers across all clients without manual JSON or TOML editing:

### 1. Listing Configured Addons
```bash
kedvio mcp list
```
Outputs a matrix showing each tool, its status (`enabled` / `disabled`), and which clients have it registered:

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

### 2. Disabling an Addon
To disable an addon across all clients:
```bash
kedvio mcp disable serena
```

To disable for a specific client only:
```bash
kedvio mcp disable serena --client opencode
```

### 3. Enabling an Addon
To re-enable an addon when you need semantic navigation or library search:
```bash
kedvio mcp enable serena --client opencode
```

All changes preserve other client settings and are tracked in Kedvio's transactional state ledger.
