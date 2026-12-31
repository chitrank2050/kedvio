---
title: 'Set up'
seoTitle: 'Kedvio commands: set up'
description: 'Install the tools, update them, go back, and uninstall.'
slug: 'reference/cli/set-up'
---

## setup

`kedvio setup` installs the tools you choose and connects them to the agents you choose. In a terminal it asks for both, lists the downloads with their sizes, and waits for you to confirm. Tools you installed earlier stay.

```text
kedvio setup
kedvio setup --tools context7,rtk --client claude --dry-run
```

- `--tools <ID,...>`: Tools to install, by the names in `kedvio tools --json`.
- `--preset <NAME>`: A ready-made choice instead of `--tools`. See below.
- `--client <CLIENT>`: Set up only this agent. Without it, Kedvio asks. With `--preset`, `--yes`, `--json` or `--dry-run` it doesn't ask, and covers every agent the tool supports.
- `--dry-run`: Show what would happen.
- `--yes`, `-y`: Don't ask. Needs `--tools` or `--preset`.
- `--json`: Print one JSON document. It doesn't imply `--yes`. With `full` or `focused` it only works together with `--dry-run`.
- `--compact`: Also run `mcp compact` for the chosen agents.

| Preset        | What it sets up                                                                                                              |
| :------------ | :--------------------------------------------------------------------------------------------------------------------------- |
| `recommended` | Every tool except Codebase Memory                                                                                            |
| `full`        | Every tool, including Codebase Memory and its background process                                                             |
| `focused`     | Every tool, with Codebase Memory as the only active MCP server. Also turns on recording and, for Codex, reading instructions |

If RTK or MarkItDown is already installed and its Claude Code hook has gone missing, choosing it again puts the hook back.

## tools

`kedvio tools` lists the tools Kedvio can install, with their versions. It works offline. `--json` adds which agents each one supports and which version you have.

## plan

`kedvio plan` shows what a preset would install. Nothing is changed.

- `--preset <recommended|full|focused>`: Default `recommended`.
- `--client <CLIENT>`: Only this agent.
- `--json`: Print JSON.

## update

`kedvio update [TOOL]` updates one tool, or all of them except Ponytail, to the versions your copy of Kedvio knows. Name Ponytail to update it.

```text
kedvio update serena
```

- `--check`, `-c`: Only look for a newer release of Kedvio itself.

It touches only the agents a tool is already set up for. A server you switched off stays off. If Kedvio can't tell which agents a tool belongs to, it stops and asks you to run `setup`.

## rollback

`kedvio rollback [TOOL]` switches a tool to another installed version. With exactly two installed versions, running the command again switches back. With more than two, Kedvio always selects the newest version other than the active one. If you leave out the name and more than one tool can go back, Kedvio lists them and changes nothing.

## uninstall

`kedvio uninstall` removes the tools, their settings and Kedvio's data. Kedvio leaves an entry if its command, arguments or environment were changed. [Undo and uninstall](../../getting-started/undo.md#remove-everything) lists what stays.

```text
kedvio uninstall --dry-run
```

- `--keep-cache`: Keep the cache, recorded sizes, transcript counts, saved outputs, your Context7 key and the settings copies in `management/`.
- `--purge`: Also delete the `kedvio` program.
- `--yes`, `-y`: Don't ask. Without `--purge`, the program stays.
- `--dry-run`: Show what would go.
