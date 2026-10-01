# Context7 MCP Integration Guide

Context7 is an open-source MCP server developed by Upstash (`@upstash/context7-mcp`) that provides real-time, version-specific library and API documentation directly to AI coding agents.

---

## Why Context7

LLMs frequently hallucinate APIs for fast-moving frameworks (e.g. Next.js App Router, Astro 5, Tailwind v4, Rust 2024 edition). Asking agents to browse public web pages or scrape HTML dumps thousands of useless navigation tokens into context.

Context7 solves this by querying structured, token-optimized documentation schemas on demand:
- **Up-to-date documentation:** Fetches official API signatures directly into the model's context.
- **Token efficiency:** Emits concise markdown snippets rather than full web pages, saving up to 80% of documentation retrieval tokens.
- **Zero API keys required:** Runs locally as an MCP stdio server managed by Kedvio.

---

## Managed Installation

Kedvio installs Context7 into an isolated Node runtime sandbox (`~/.kedvio/tools/context7` or macOS Application Support):

```bash
# Check status across clients
kedvio mcp list

# Enable Context7 for a specific client
kedvio mcp enable context7 --client codex
kedvio mcp enable context7 --client claude
kedvio mcp enable context7 --client opencode

# Enable for all detected clients
kedvio mcp enable context7
```

---

## Schema Minification

By default, MCP tool definitions can add 3,000+ tokens of parameter descriptions to your agent's system prompt. Kedvio can minify Context7's tool declarations:

```bash
# Minify Context7 schemas to conserve base prompt tokens
kedvio mcp compact

# Aggressive minification (strips verbose descriptions, keeps types)
kedvio mcp compact --aggressive
```

---

## Client Configuration

Kedvio registers Context7 as a stdio server in each client's native configuration:

### Claude Code (`~/.claude/settings.json`)
```json
{
  "mcpServers": {
    "context7": {
      "command": "/path/to/kedvio/runtimes/node/bin/node",
      "args": ["/path/to/kedvio/tools/context7/node_modules/@upstash/context7-mcp/dist/index.js"]
    }
  }
}
```

### OpenAI Codex (`~/.codex/config.toml`)
```toml
[mcp_servers.context7]
command = "/path/to/kedvio/runtimes/node/bin/node"
args = ["/path/to/kedvio/tools/context7/node_modules/@upstash/context7-mcp/dist/index.js"]
```

---

## Disabling & Toggling

When you are working offline or do not need external library docs, disable Context7 to free prompt tokens:

```bash
# Disable Context7
kedvio mcp disable context7

# Re-enable when starting a new framework task
kedvio mcp enable context7
```
