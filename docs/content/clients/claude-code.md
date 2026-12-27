---
title: 'Claude Code'
seoTitle: 'Use Kedvio with Claude Code'
description: 'What Kedvio adds to Claude Code, how to shorten Bash output, and how to undo it.'
slug: 'clients/claude-code'
---

Claude Code is the agent Kedvio can do most with. It can run other programs before and after a command, which it calls hooks, so RTK, MarkItDown and Kedvio's own shortening all work without Claude having to remember them.

```sh
kedvio setup --client claude
```

The wizard asks which tools you want. Restart Claude Code when it's done. To have Claude outline files and map the repository, see [Let your agent use it](../getting-started/using-with-your-agent.md).

## Files Kedvio changes

| File                                   | What goes there                                                                       |
| :------------------------------------- | :------------------------------------------------------------------------------------ |
| `~/.claude.json`                       | MCP servers: Context7, Serena, Codebase Memory, and `kedvio` if you ran `mcp connect` |
| `~/.claude/settings.json`              | Hooks for RTK, MarkItDown, shortening and recording                                   |
| `~/.claude/CLAUDE.md`                  | Short instructions for the tools you install, between Kedvio's start and end markers  |
| `~/.claude/skills/`                    | The Context7 skill                                                                    |
| `~/.zshenv`, `~/.zprofile`, `~/.zshrc` | A `PATH` block, if you install RTK or MarkItDown                                      |

Ponytail is installed through Claude Code's own plugin system.

## Shorten Bash output

```sh
kedvio optimize enable --client claude
kedvio optimize disable --client claude
```

A hook then runs after each Bash command and folds repeated lines. It only sees Bash output, not file reads or MCP results. [Shorten command output](../guides/token-optimization.md) has a test you can run, and explains where the originals go.

## Record MCP calls

```sh
kedvio metrics enable
kedvio metrics tool-calls enable --client claude
```

Kedvio then records the server, tool, response size, duration and any failure for each MCP call. It doesn't record what you asked or what came back.
