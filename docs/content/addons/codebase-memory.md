---
title: 'Codebase Memory'
seoTitle: 'Codebase Memory and its background process'
description: 'Install Codebase Memory, understand the process it keeps running, and fix a stuck helper.'
slug: 'addons/codebase-memory'
---

Codebase Memory is an MCP server that builds an index of a repository, so your agent can ask how functions and types relate without searching file by file. That pays off in a large repository you return to every day. For a one-time overview, [`kedvio map`](../guides/module-maps.md) needs no index.

> [!WARNING]
> **It keeps running.** Codebase Memory starts its own background process, which stays after your agent closes. That's why the recommended preset leaves it out.

## Install

```sh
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
