---
title: 'OpenCode'
seoTitle: 'Use Kedvio with OpenCode'
description: 'What Kedvio adds to OpenCode, how its output plugin works, and how to undo it.'
slug: 'clients/opencode'
---

OpenCode loads plugins, so Kedvio can shorten its command output directly. MCP servers and instructions work as in the other agents. Ponytail isn't available for it.

```sh
kedvio setup --client opencode
```

Pick your tools, then restart OpenCode. This doesn't add outlines or maps; [Let your agent use it](../getting-started/using-with-your-agent.md) does.

## Files Kedvio changes

| File                                   | What goes there                                                                       |
| :------------------------------------- | :------------------------------------------------------------------------------------ |
| `~/.config/opencode/opencode.json`     | MCP servers: Context7, Serena, Codebase Memory, and `kedvio` if you ran `mcp connect` |
| `~/.config/opencode/AGENTS.md`         | Short instructions for the tools you install, between Kedvio's start and end markers  |
| `~/.config/opencode/plugins/`          | The output plugin and RTK's plugin                                                    |
| `~/.config/opencode/skills/`           | The Context7 skill                                                                    |
| `~/.zshenv`, `~/.zprofile`, `~/.zshrc` | A `PATH` block, if you install RTK or MarkItDown                                      |

OpenCode has its own off switch for MCP servers, so `kedvio mcp disable` sets `enabled: false` there instead of removing the entry.

## Shorten command output

```sh
kedvio optimize enable --client opencode
kedvio optimize disable --client opencode
```

[Shorten command output](../guides/token-optimization.md) explains what the plugin changes and has a test you can run.

The plugin sees the output of every OpenCode tool, not only commands. A file or web page the agent read can be shortened too, and its original is then saved.

After updating Kedvio, run `kedvio doctor`. It reports a plugin written by an older version.

## Local models

A local model has less memory for context, and long inputs take longer to process. Outlining a file before reading it helps most here. Running the model locally doesn't make every tool offline: Context7 still sends lookups to its service.
