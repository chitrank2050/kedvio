---
title: 'Kedvio'
navTitle: 'Introduction'
seoTitle: 'Control what coding agents read'
description: 'Give Claude Code, Codex and OpenCode less to read, manage their tools, and see what was measured.'
---

Kedvio is a command-line tool for people who use Claude Code, Codex or OpenCode on a Mac with Apple Silicon. It gives agents smaller things to read, installs and connects the tools they use, and can count what passed through them.

Start with the [quickstart](getting-started/quickstart.md). The first commands there only read files, so you can try them before connecting anything.

## Choose a task

| I want to                                | Read                                                |
| :--------------------------------------- | :-------------------------------------------------- |
| Read the shape of a long file            | [Outlines](guides/symbol-outlines.md)               |
| Find the important files in a repository | [Maps](guides/module-maps.md)                       |
| Give an agent several files at once      | [Packs](guides/workspace-packing.md)                |
| Shorten repetitive command output        | [Output optimization](guides/token-optimization.md) |
| Install or switch off a tool             | [Managed tools](addons/overview.md)                 |
| See recorded sizes                       | [Dashboard](guides/dashboard.md)                    |
| Fix a broken setup                       | [Troubleshooting](troubleshooting.md)               |

## What each agent supports

| Agent                                 | Shorter command output                          | Managed tools       |
| :------------------------------------ | :---------------------------------------------- | :------------------ |
| [Claude Code](clients/claude-code.md) | A hook rewrites Bash output after it runs       | All six             |
| [OpenCode](clients/opencode.md)       | A plugin rewrites command output after it runs  | All except Ponytail |
| [Codex](clients/codex.md)             | Instructions ask the agent to use shorter forms | All six             |

Editors such as VS Code and Cursor can use Kedvio's own read-only tools through [MCP](reference/mcp-clients.md).

## What Kedvio doesn't do

It doesn't run in the background or sit between your agent and its provider. One optional third-party tool, [Codebase Memory](addons/codebase-memory.md), does start its own background process.

It also doesn't promise a smaller bill. It reports the sizes it saw, and [What the numbers mean](concepts/measurements.md) explains why that isn't the same thing.
