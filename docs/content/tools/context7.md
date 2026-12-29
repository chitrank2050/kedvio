---
title: 'Context7'
seoTitle: 'Set up Context7 with Kedvio'
description: 'Give agents current library documentation from Context7.'
slug: 'tools/context7'
---

[Context7](https://context7.com) is an MCP server from Upstash that looks up library documentation and examples. It helps when a library has changed since your agent's model was trained.

The server runs on your Mac, but each lookup goes to Context7's service. Some use works without an account; Context7 sets the limits.

## Set up Context7

```text
kedvio setup --tools context7 --client claude
```

Use `codex` or `opencode` for another agent. Kedvio installs the server with its own copy of Node, and gives each agent a short instruction block and a skill that explain when to use it. The block goes in the agent's own instructions file. The skill goes here:

| Agent       | Skill folder                              |
| :---------- | :---------------------------------------- |
| Claude Code | `~/.claude/skills/context7-mcp/`          |
| Codex       | `~/.agents/skills/context7-mcp/`          |
| OpenCode    | `~/.config/opencode/skills/context7-mcp/` |

Kedvio leaves an existing Context7 setup alone, including one made by `npx ctx7 setup`. Uninstalling removes the block and skill only if you haven't changed them.

## Check that it works

```text
kedvio mcp check context7 --client claude
```

This starts the server and lists its tools without looking anything up. Adding `--online` also sends a fixed public question about Rust, which uses a little of your Context7 quota. Neither shows that an agent you already have open has reloaded its settings.

## Add an API key

Create a key in the [Context7 dashboard](https://context7.com/dashboard), then paste it at the hidden prompt:

```text
kedvio mcp auth context7 --client claude
```

Name the agent you use. The key is shared, so you only do this once. Without `--client`, `auth` and `check` assume Codex. In a script, pipe the key in with `--api-key-stdin`.

The key is stored as plain text in `credentials/context7.env` in Kedvio's folder, readable only by you. It never appears in agent settings or command arguments. All agents that use Kedvio's Context7 share this file, so restart them after changing the key. If `CONTEXT7_API_KEY` is set in the environment, that value wins.

Switching Context7 off keeps the key. `kedvio uninstall` deletes it, unless you add `--keep-cache`.

## Switch it off

```text
kedvio mcp disable context7 --client claude
```

Without `--client`, this changes every agent. `enable` brings it back.
