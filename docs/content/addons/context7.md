---
title: "Context7 MCP Integration Guide"
description: "Context7 MCP Integration Guide usage, behavior and limits for the Kedvio CLI."
slug: "addons/context7"
---

Context7 is an open-source MCP server developed by Upstash (`@upstash/context7-mcp`) that provides real-time, version-specific library and API documentation directly to AI coding agents.

---

## Why Context7

LLMs frequently hallucinate APIs for fast-moving frameworks (e.g. Next.js App Router, Astro 5, Tailwind v4, Rust 2024 edition). Asking agents to browse public web pages or scrape HTML dumps thousands of useless navigation tokens into context.

Context7 solves this by querying structured, token-optimized documentation schemas on demand:

- **Up-to-date documentation:** Fetches official API signatures directly into the model's context.
- **Token efficiency:** Emits concise markdown snippets rather than full web pages, saving up to 80% of documentation retrieval tokens.
- **Explicit authentication:** Stdio runs locally, but documentation retrieval uses Context7's service. Anonymous availability and limits can vary; use a personal key when required. Local installation alone does not prove online access.

---

## Managed Installation

Kedvio installs Context7 into an isolated Node runtime sandbox (`<KEDVIO_ROOT>/tools/context7`; macOS defaults to Application Support/Kedvio):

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

### Claude Code (`~/.claude.json`)

```json
{
  "mcpServers": {
    "context7": {
      "command": "/path/to/kedvio/runtimes/node/bin/node",
      "args": ["--env-file-if-exists=/path/to/kedvio/credentials/context7.env", "/path/to/kedvio/tools/context7/current/node_modules/@upstash/context7-mcp/dist/index.js"]
    }
  }
}
```

### OpenAI Codex (`~/.codex/config.toml`)

```toml
[mcp_servers.context7]
command = "/path/to/kedvio/runtimes/node/bin/node"
args = ["--env-file-if-exists=/path/to/kedvio/credentials/context7.env", "/path/to/kedvio/tools/context7/current/node_modules/@upstash/context7-mcp/dist/index.js"]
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

## Client onboarding, authentication and verification

For Kedvio-managed Claude Code, Codex and OpenCode installations, setup installs a scoped Context7 instruction block and a client-specific skill:

| Client      | Global instructions            | Skill                                             |
| ----------- | ------------------------------ | ------------------------------------------------- |
| Claude Code | `~/.claude/CLAUDE.md`          | `~/.claude/skills/context7-mcp/SKILL.md`          |
| Codex       | `~/.codex/AGENTS.md`           | `~/.agents/skills/context7-mcp/SKILL.md`          |
| OpenCode    | `~/.config/opencode/AGENTS.md` | `~/.config/opencode/skills/context7-mcp/SKILL.md` |

Each client has its own ownership receipt, so removing one client's integration leaves the others intact. Existing upstream instructions/skills and customized MCP entries are preserved. This guidance is independent of RTK's managed block; uninstall removes only unchanged receipt-owned guidance. Re-running setup, enabling Context7, or repairing missing guidance is idempotent. Restart/reload the client if new skills or configuration are not yet visible.

```bash
# Substitute claude or opencode for codex in every command below.
kedvio setup --client codex
# Restore guidance for an existing registration without reinstalling packages
kedvio mcp enable context7 --client codex
# Check the actual configured process, initialization and required tool discovery
kedvio mcp check context7 --client codex
# Explicitly make fixed public Rust library and documentation requests
kedvio mcp check context7 --client codex --online
```

The offline doctor and setup summary cover local installation/configuration only. The MCP check spawns the configured process with a deadline and bounded output; it does not require npx and suppresses raw server diagnostics. Without --online, it does not call documentation tools or claim remote access succeeded. Online mode can consume a small amount of Context7 quota and requires network access. A successful probe is not proof that an already-running client has reloaded its configuration.

If authentication is needed, sign into [Context7](https://context7.com/dashboard) and create a key, then use the masked prompt:

```bash
kedvio mcp auth context7 --client codex
# Noninteractive alternative: pipe the key directly from your secret manager
# into `kedvio mcp auth context7 --client codex --api-key-stdin`.
```

Kedvio does not automate account creation or browser login. It stores the validated key in `<kedvio-root>/credentials/context7.env` (directory 0700, file 0600), separate from client configs/receipts. Managed Node 22.23.2 loads this optional file via --env-file-if-exists; no secret value appears in command arguments. Inherited CONTEXT7_API_KEY takes precedence under Node's dotenv rules. Credentials are plaintext on disk under OS permissions, not encrypted or an OAuth session. Treat the file as sensitive. Disabling MCP retains it; a successful full Kedvio uninstall removes its state root.

Authentication changes require a matching Kedvio-owned entry for the selected client. External/customized entries are left untouched, including configurations created by `npx ctx7 setup`. Their existing keys and authentication remain their owner's responsibility; the check command can still probe them. Do not delete working user configuration just to make it managed. Claude Code, Codex and OpenCode support the same guidance, authentication and verification commands. Client-specific tool permissions and loading the new skill remain the client's responsibility.

References: [Context7 Codex setup](https://context7.com/docs/clients/codex), [Codex skill discovery](https://developers.openai.com/codex/skills), [Node dotenv behavior](https://nodejs.org/docs/latest-v22.x/api/cli.html).

The private key file is shared by Kedvio-managed Context7 launchers. Rotating it affects every managed client using that file after restart; it does not change externally configured servers. Select the client explicitly with `--client claude`, `--client codex` or `--client opencode` for authentication and verification. OpenCode entries marked disabled must be enabled before a connectivity check.

Paths follow the existing adapters' default home locations. Custom client configuration directories are not covered by this change. Instruction/skill presence is a local check, not proof that the agent invoked Context7. The native locations are documented by [Claude Code](https://code.claude.com/docs/en/skills) and [OpenCode](https://opencode.ai/docs/skills).
