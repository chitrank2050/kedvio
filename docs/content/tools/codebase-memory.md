---
title: 'Codebase Memory'
seoTitle: 'Codebase Memory and its background process'
description: 'Install Codebase Memory, and know what it keeps running.'
slug: 'tools/codebase-memory'
---

Codebase Memory is an MCP server that builds an index of a repository, so your agent can ask how functions and types relate without searching file by file. That pays off in a large repository you return to every day. For a one-time overview, [`kedvio map`](../guides/maps.mdx) needs no index.

> [!WARNING]
> **It keeps running.** Codebase Memory starts its own background process, which stays after your agent closes. That's why the recommended preset leaves it out.

## Set it up

```text
kedvio setup --tools codebase-memory --client claude
```

## Check that it works

```text
kedvio doctor
```

This checks that the server is installed and in your agent's settings. If your agent was already open, restart it, then ask it to use the server.

## If it stops connecting

If the server says its helper "could not start within 30000 ms", a helper that crashed may have left a file behind that blocks the next one. `kedvio doctor` recognises this, and this command removes only that file:

```text
kedvio repair --tool codebase-memory
```

Your indexes are kept.

## Switch it off

```text
kedvio mcp disable codebase-memory --client claude
```

The agent stops using it. Its indexes stay on disk, and a background process that is already running may stay until you restart your Mac.
