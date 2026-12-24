---
title: 'Serena'
seoTitle: 'Set up Serena code navigation with Kedvio'
description: 'Find references and edit code by symbol with Serena, and when an outline is enough.'
slug: 'addons/serena'
---

[Serena](https://github.com/oraios/serena) is an MCP server that finds and edits code by symbol, using language servers. It can answer "who calls this function?", which a text search can only guess at.

## Install

```sh
kedvio setup --tools serena --client claude
```

Serena starts with your agent and keeps running, along with its language servers, until the agent stops it. The first start in a project can be slow.

## Serena or an outline?

| You need                             | Use                                              |
| :----------------------------------- | :----------------------------------------------- |
| What one file declares               | [`kedvio outline`](../guides/symbol-outlines.md) |
| Every use of a function, or a rename | Serena, if it supports the language              |
| Exactly what the code does           | Read those lines of the file                     |

## Switch it off

```sh
kedvio mcp disable serena --client claude
kedvio mcp enable serena --client claude
```
