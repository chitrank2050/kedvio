---
title: 'Managed tools'
seoTitle: 'Install and manage agent tools with Kedvio'
description: 'The tools Kedvio can install, how to choose one, and how to switch, update or remove it.'
slug: 'addons/overview'
---

Kedvio can install six tools made by other people. It downloads a fixed version of each, checks it, and connects it to the agents you pick. `kedvio tools` lists the versions your copy of Kedvio installs.

| Tool                                  | What it does                                                          | How agents use it                |
| :------------------------------------ | :-------------------------------------------------------------------- | :------------------------------- |
| [RTK](rtk.md)                         | Shortens the output of commands such as `cargo test` and `git status` | Hook or instructions             |
| [Context7](context7.md)               | Looks up library documentation online                                 | MCP server                       |
| [Serena](serena.md)                   | Finds and edits code by symbol                                        | MCP server                       |
| [MarkItDown](markitdown.md)           | Turns PDF and Office files into Markdown                              | Hook or instructions             |
| [Ponytail](ponytail.md)               | Asks the agent to write less code                                     | Plugin, Claude Code and Codex    |
| [Codebase Memory](codebase-memory.md) | Indexes symbols and how they relate                                   | MCP server, with its own process |

Install only what you'll use. Each MCP server adds tools that your agent has to be told about.

## Install one

```sh
kedvio setup --tools context7 --client codex --dry-run
kedvio setup --tools context7 --client codex
```

Separate several tools with commas. Leave out `--client` and Kedvio asks which agents to set up. With `--yes` it doesn't ask, and sets up every agent the tool supports. Kedvio keeps tools you installed earlier.

## Turn a server on or off

```sh
kedvio mcp list
kedvio mcp disable serena --client opencode
kedvio mcp enable serena --client opencode
```

This works for the MCP servers: Context7, Serena and Codebase Memory. A server you switch off stays installed, and `doctor`, `repair` and `update` leave it off. Restart the agent to see the change.

## Update or go back

```sh
kedvio update
kedvio update serena
kedvio rollback serena
```

Tool versions come with Kedvio itself, so `update` installs the versions your Kedvio knows about. To see whether there is a newer Kedvio, run `kedvio update --check`.

## Remove everything

`kedvio uninstall --dry-run` lists what would go. `kedvio uninstall` removes every tool and its settings. [Uninstall](../troubleshooting.md#uninstall) lists what stays. There is no command to uninstall a single tool, apart from the [reviewed operations](../reference/management.md) the Mac app uses.

## Compact embedded tool descriptions

Some agent configuration files contain full MCP tool descriptions. `kedvio mcp compact` can remove the wording and keep the types:

```sh
kedvio mcp compact --client claude
kedvio mcp uncompact --client claude
```

Most setups have nothing to compact, because servers send their descriptions when they start. Kedvio can't shorten those. Codex's TOML file is never changed. `uncompact` restores the original, unless you edited the file in between; then it stops and keeps both copies. Leftover `.kedvio-compact-recovery-*` files contain your full settings, so keep them private.
