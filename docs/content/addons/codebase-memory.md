---
title: 'Codebase Memory'
seoTitle: 'Codebase Memory and its background process'
description: 'Install Codebase Memory, understand the process it keeps running, and fix a stuck helper.'
slug: 'addons/codebase-memory'
---

Codebase Memory is an MCP server that indexes a repository and answers questions about how its symbols relate.

> [!WARNING]
> It starts its own background process, which keeps running after your agent closes. Kedvio's other parts don't do this. The recommended preset leaves it out; the `full` and `focused` presets include it.

## Install

```sh
kedvio setup --tools codebase-memory --client codex --dry-run
kedvio setup --tools codebase-memory --client codex
```

## If it stops connecting

If the server says its helper "could not start within 30000 ms", a helper that crashed may have left a file behind that blocks the next one. `kedvio doctor` recognises this, and this command removes only that file:

```sh
kedvio repair --tool codebase-memory
```

Your indexes are kept.

## Switch it off

```sh
kedvio mcp disable codebase-memory --client codex
```

The agent stops using it. Its indexes stay on disk, and a background process that is already running may stay until you restart your Mac.

For a quick overview without an index, use [`kedvio map`](../guides/module-maps.md).
