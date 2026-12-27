---
title: 'Choose tools'
seoTitle: 'Choose, install and update agent tools with Kedvio'
description: 'Six tools Kedvio can install, who each one is for, and how to switch, update or remove them.'
slug: 'addons/overview'
---

Kedvio can install six tools made by other people. Start with one, use it for a week, and add another only if you miss something. Every MCP server adds tools that your agent has to be told about, so one you never use still costs you something.

| Tool                                  | Install it if                                                           | Skip it if                                                         |
| :------------------------------------ | :---------------------------------------------------------------------- | :----------------------------------------------------------------- |
| [RTK](rtk.md)                         | Your agent runs tests, builds and `git` all day, and the output is long | You need every line of that output                                 |
| [Context7](context7.md)               | You use libraries that changed after your model was trained             | You work offline, or can't send lookups to an outside service      |
| [Serena](serena.md)                   | You often ask who calls a function, or rename things across files       | Your project is small enough for text search                       |
| [MarkItDown](markitdown.md)           | Your agent reads PDF, Word, Excel or PowerPoint files                   | It only reads code                                                 |
| [Ponytail](ponytail.md)               | Your agent writes more code than you asked for                          | You use OpenCode, which it doesn't support                         |
| [Codebase Memory](codebase-memory.md) | You work in one large repository and ask how its parts relate           | You don't want a process that keeps running after the agent closes |

Kedvio downloads a fixed version of each, checks it, and connects it to the agents you pick. `kedvio tools` lists those versions.

## Install

```sh
kedvio setup --tools rtk --client claude
```

Separate several tools with commas. Without `--client`, Kedvio asks which agents to set up. With `--yes` it doesn't ask, and sets up every agent the tool supports. Add `--dry-run` to see what it would do.

Restart the agent afterwards.

## Switch a server off and on

```sh
kedvio mcp disable serena --client opencode
kedvio mcp enable serena --client opencode
```

This is for the three MCP servers: Context7, Serena and Codebase Memory. A server you switch off stays installed, and updates and repairs leave it off. `kedvio mcp list` shows what's on where.

## Update, or go back

```sh
kedvio update serena
kedvio rollback serena
```

`kedvio update` alone updates all of them except Ponytail, which you have to name. The versions come with Kedvio, so a newer Serena reaches you with a newer Kedvio. `kedvio update --check` looks for one.

## Remove

`kedvio uninstall` removes all tools at once, along with Kedvio's data. There is no command to remove just one yet. You can switch an MCP server off. To stop RTK or MarkItDown in Claude Code, delete its hook from `~/.claude/settings.json`. `kedvio update` then leaves the hook out, but `repair` and `setup` would put it back.
