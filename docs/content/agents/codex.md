---
title: 'Codex'
seoTitle: 'Use Kedvio with Codex'
description: 'What Kedvio adds to Codex, and how to approve the recording hook.'
slug: 'agents/codex'
---

Codex doesn't let another program change a command's output, so in Codex most of Kedvio works through instructions in `AGENTS.md`. Codex can ignore them.

```text
kedvio setup --client codex
```

The wizard asks which tools you want. Restart Codex when it's done. To give it Kedvio's outlines and maps as tools, see [Let your agent use it](../getting-started/using-with-your-agent.md).

## Files Kedvio changes

| File                                   | What goes there                                                                       |
| :------------------------------------- | :------------------------------------------------------------------------------------ |
| `~/.codex/config.toml`                 | MCP servers: Context7, Serena, Codebase Memory, and `kedvio` if you ran `mcp connect` |
| `~/.codex/AGENTS.md`                   | Short instructions for the tools you install, between Kedvio's start and end markers  |
| `~/.codex/RTK.md`                      | How to use RTK                                                                        |
| `~/.codex/hooks.json`                  | Only if you record MCP calls                                                          |
| `~/.agents/skills/`                    | The Context7 skill                                                                    |
| `~/.zshenv`, `~/.zprofile`, `~/.zshrc` | A `PATH` block, if you install RTK or MarkItDown                                      |

Ponytail is installed through Codex's own plugin system.

## Reading instructions

```text
kedvio optimize enable --client codex
```

In the other agents this command shortens output. In Codex it adds instructions to look up symbols before reading source, and to outline files of more than 150 lines first. To shorten command output in Codex, install [RTK](../tools/rtk.md).

To take the instructions out again:

```text
kedvio optimize disable --client codex
```

## Record MCP calls

```text
kedvio metrics enable
kedvio metrics tool-calls enable --client codex
```

Codex won't run a new hook until you approve it. Choose **Review hooks** in the Codex app's message box, or run `/hooks` in the Codex CLI. You need to approve it again if Kedvio rewrites the hook, for example after an upgrade moves the program.

`kedvio doctor` shows a note until Codex runs the hook. To find out, it starts `codex app-server` for a moment and asks. It skips the question if `CODEX_HOME` points somewhere else. Codex doesn't report how long a call took, so its records have no duration.
