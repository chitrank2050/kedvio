---
title: 'MCP commands'
seoTitle: 'Kedvio commands: MCP servers'
description: 'Connect an agent or editor, and switch MCP servers on or off.'
slug: 'reference/cli/mcp'
---

## mcp

`kedvio mcp` looks after MCP servers. `kedvio addon` is another name for it.

- `connect --client <CLIENT> --root <DIR>`: Let an agent or editor read a folder through Kedvio. Repeat `--root` for up to eight. See [Let your agent use it](../../getting-started/using-with-your-agent.md) and [Editors](../../agents/editors.md).
- `disconnect --client <CLIENT>`: Remove the connection.
- `check <kedvio|context7> --client <CLIENT>`: Start the server and list its tools. For Context7, `--online` also does one lookup.
- `auth context7 --client <CLIENT>`: Save a Context7 API key. `--api-key-stdin` reads it from a pipe. See [Context7](../../tools/context7.md#add-an-api-key).
- `list [--json]`: Show each server and whether it's on for each agent.
- `enable <TOOL> [--client <CLIENT>]`, `disable <TOOL> [--client <CLIENT>]`: Switch Context7, Serena or Codebase Memory on or off. It stays installed.

```text
kedvio mcp disable serena --client claude
```

## mcp compact

`kedvio mcp compact` shortens tool descriptions written into an agent's settings file. Most setups have none, because servers send their descriptions when they start, and Kedvio can't shorten those. Codex's file is never changed. This is an experiment, and whether it saves tokens hasn't been measured.

- `--client <CLIENT>`: Only this agent.
- `--aggressive`: Remove descriptions of tools as well as of their parameters.

`kedvio mcp uncompact` puts the old settings back. If you've edited the file since, it stops and keeps both versions for you to compare. Uncompact before switching to or from `--aggressive`. Files named `.kedvio-compact-recovery-*` are full copies of your settings, and you can delete them once the agent is closed.

## serve

`kedvio serve --mcp --root <DIR>` is the server that agents and editors start. See [MCP server](../../agents/mcp-server.md).
