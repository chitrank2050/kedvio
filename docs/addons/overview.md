# Managing addons

Kedvio treats heavier tool integrations as optional addons that you can enable or disable anytime to keep your context window lean.

## Why manage addons dynamically

Every MCP server you connect to an agent injects JSON schema definitions into the system prompt. If you register four or five full servers:

- Serena (unpruned): roughly 30 tools (~8,000 tokens)
- Context7: 5 tools (~1,500 tokens)
- Codebase Memory: 8 tools (~2,500 tokens)
- Base client tools: 15 tools (~4,000 tokens)

That puts total baseline overhead at around 16,000 tokens before you have typed a single prompt.

On cloud models like Claude 3.5 Sonnet, that increases per-turn API costs. On local models like Qwen 27B running on Apple Silicon, it leaves very little room for your actual code and triggers early context compaction.

---

## Addon commands

You can inspect and toggle MCP servers without editing JSON or TOML files manually:

### Listing addons

```bash
kedvio mcp list
```

This prints a quick overview of which tools are active for each client:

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

### Disabling an addon

To disable an addon for all clients:

```bash
kedvio mcp disable serena
```

To disable it only for a specific client:

```bash
kedvio mcp disable serena --client opencode
```

### Enabling an addon

When you need semantic code navigation or documentation search again:

```bash
kedvio mcp enable serena --client opencode
```

All changes preserve your other client settings and are tracked in Kedvio's state ledger for clean rollbacks.
