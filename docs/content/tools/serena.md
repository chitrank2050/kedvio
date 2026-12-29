---
title: 'Serena'
seoTitle: 'Set up Serena code navigation with Kedvio'
description: 'Find references and edit code by symbol, when an outline is not enough.'
slug: 'tools/serena'
---

[Serena](https://github.com/oraios/serena) is an MCP server that finds and edits code by symbol, using language servers. It can answer "who calls this function?", which a text search can only guess at.

## Set up Serena

```text
kedvio setup --tools serena --client claude
```

Serena starts with your agent and keeps running, along with its language servers, until the agent stops it. The first start in a project can be slow.

## Check that it works

```text
kedvio doctor
```

This checks that the server is installed and in your agent's settings. If your agent was already open, restart it, then ask it to use the server.

## Serena or an outline?

| You need                             | Use                                        |
| :----------------------------------- | :----------------------------------------- |
| What one file declares               | [`kedvio outline`](../guides/outlines.mdx) |
| Every use of a function, or a rename | Serena, if it supports the language        |
| Exactly what the code does           | Read those lines of the file               |

## Switch it off

```text
kedvio mcp disable serena --client claude
```

It stays installed, and `enable` brings it back.
