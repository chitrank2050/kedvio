---
title: 'OpenCode'
seoTitle: 'Use Kedvio with OpenCode'
description: 'What Kedvio adds to OpenCode, how its output plugin works, and how to undo it.'
slug: 'clients/opencode'
---

```sh
kedvio setup --client opencode
```

The wizard asks which tools you want and shows what it will install. Restart OpenCode when it's done. Ponytail isn't available for OpenCode.

## Files Kedvio changes

| File                                   | What goes there                                                             |
| :------------------------------------- | :-------------------------------------------------------------------------- |
| `~/.config/opencode/opencode.json`     | MCP servers: Context7, Serena and Codebase Memory                           |
| `~/.config/opencode/AGENTS.md`         | Marked instruction blocks                                                   |
| `~/.config/opencode/plugins/`          | The output plugin and RTK's plugin                                          |
| `~/.config/opencode/skills/`           | The Context7 skill                                                          |
| `~/.zshenv`, `~/.zprofile`, `~/.zshrc` | A `PATH` block, if you install RTK or MarkItDown. Missing files are created |

Your other settings and comments stay as they are. OpenCode has its own off switch for MCP servers, so `kedvio mcp disable` sets `enabled: false` there instead of removing the entry.

## Shorten command output

This is off until you enable it:

```sh
kedvio optimize enable --client opencode
kedvio optimize disable --client opencode
```

The plugin replaces repeated lines with a count and rewrites simple JSON tables in a shorter form. It saves the original first and tells the agent how to get it back with `kedvio expand`. If it can't handle a result, or shortening takes longer than 250 ms, the agent sees the full output. [Output optimization](../guides/token-optimization.md) has the details.

After updating Kedvio, run `kedvio doctor`. It reports a plugin written by an older version.

## Local models

A local model has less memory for context, and long inputs take longer to process. Outlining a file before reading it helps most here. Running the model locally doesn't make every tool offline: Context7 still sends lookups to its service.
