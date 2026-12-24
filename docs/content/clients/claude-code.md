---
title: 'Claude Code'
seoTitle: 'Use Kedvio with Claude Code'
description: 'What Kedvio adds to Claude Code, how to shorten Bash output, and how to undo it.'
slug: 'clients/claude-code'
---

```sh
kedvio setup --client claude
```

The wizard asks which tools you want and shows what it will install. Restart Claude Code when it's done.

## Files Kedvio changes

| File                                   | What goes there                                                             |
| :------------------------------------- | :-------------------------------------------------------------------------- |
| `~/.claude.json`                       | MCP servers: Context7, Serena and Codebase Memory                           |
| `~/.claude/settings.json`              | Hooks for RTK, MarkItDown, output optimization and recording                |
| `~/.claude/CLAUDE.md`                  | Marked instruction blocks                                                   |
| `~/.claude/skills/`                    | The Context7 skill                                                          |
| `~/.zshenv`, `~/.zprofile`, `~/.zshrc` | A `PATH` block, if you install RTK or MarkItDown. Missing files are created |

Your other settings and comments stay as they are. Ponytail is installed through Claude Code's own plugin system.

## Shorten Bash output

This is off until you enable it, whatever tools you installed:

```sh
kedvio optimize enable --client claude
kedvio optimize disable --client claude
```

A hook then runs after each Bash command. It replaces repeated lines with a count and rewrites simple JSON tables in a shorter form. When it changes something, it saves the original and adds a note that tells Claude how to get it back:

```text
[Kedvio: Folded 142 lines (saved 18.0 KB). Retrieve full output with 'kedvio expand 7a9f1c2d' or inspect …]
```

The hook only sees Bash output, not file reads or MCP results. Saved originals can contain anything a command printed, including secrets. [Output optimization](../guides/token-optimization.md) explains what is changed and how long originals are kept.

## Record MCP calls

```sh
kedvio metrics enable
kedvio metrics tool-calls enable --client claude
```

Kedvio then records the server, tool, response size, duration and any failure for each MCP call. It doesn't record what you asked or what came back.
