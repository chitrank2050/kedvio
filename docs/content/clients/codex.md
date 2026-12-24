---
title: 'Codex'
seoTitle: 'Use Kedvio with Codex'
description: 'What Kedvio adds to Codex, why its optimizer is guidance, and how to approve the recording hook.'
slug: 'clients/codex'
---

```sh
kedvio setup --client codex
```

The wizard asks which tools you want and shows what it will install. Restart Codex when it's done.

## Files Kedvio changes

| File                                   | What goes there                                                             |
| :------------------------------------- | :-------------------------------------------------------------------------- |
| `~/.codex/config.toml`                 | MCP servers: Context7, Serena and Codebase Memory                           |
| `~/.codex/AGENTS.md`                   | Marked instruction blocks                                                   |
| `~/.codex/RTK.md`                      | How to use RTK                                                              |
| `~/.codex/hooks.json`                  | Only if you record MCP calls                                                |
| `~/.agents/skills/`                    | The Context7 skill                                                          |
| `~/.zshenv`, `~/.zprofile`, `~/.zshrc` | A `PATH` block, if you install RTK or MarkItDown. Missing files are created |

Your other settings and comments stay as they are. Ponytail is installed through Codex's own plugin system.

## Optimization is guidance

```sh
kedvio optimize enable --client codex
kedvio optimize disable --client codex
```

For Codex, this adds instructions. They ask it to look up symbols before reading source, and to outline files over 150 lines first. Codex can ignore them, and Kedvio doesn't shorten anything itself. To shorten command output in Codex, install [RTK](../addons/rtk.md). `kedvio optimize status` shows that the instructions are in place, not that they were followed.

## Record MCP calls

```sh
kedvio metrics enable
kedvio metrics tool-calls enable --client codex
```

Codex won't run a new hook until you approve it. Choose **Review hooks** in the Codex app's message box, or run `/hooks` in the Codex CLI. You need to approve it again if Kedvio rewrites the hook, for example after an upgrade moves the program.

`kedvio doctor` shows a note until Codex runs the hook. To find out, it starts `codex app-server` for a moment and asks. It skips the question if `CODEX_HOME` points somewhere else. Codex doesn't report how long a call took, so its records have no duration.
