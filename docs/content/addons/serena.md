---
title: "Serena and lexical outlines"
description: "Serena and lexical outlines usage, behavior and limits for the Kedvio CLI."
slug: "addons/serena"
---

Kedvio can configure Serena as a managed stdio MCP integration. Serena's semantic tools and language servers have their own startup, memory and compatibility requirements.

## Choose the appropriate tool

| Task                                              | Appropriate starting point                         |
| ------------------------------------------------- | -------------------------------------------------- |
| Inspect declarations in one supported source file | `kedvio outline <path>`; lexical and approximate   |
| Find references or perform semantic navigation    | Serena, when its project/language support is ready |
| Need exact implementation details                 | Read the relevant source slice after discovery     |

There is no universal startup-time or memory comparison. `outline` exits after work; an active semantic MCP session and its language servers can remain running for that session.

## Inspect configuration

```bash
kedvio mcp list
kedvio mcp disable serena
kedvio mcp enable serena
```

Configured, installed and actually available in a client session are different states. Tool names and profile behavior depend on the managed version; check discovery rather than assume a fixed number of tools or saved tokens. Configuration compaction does not prune schemas served dynamically by Serena.
