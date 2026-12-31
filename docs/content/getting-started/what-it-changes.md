---
title: 'What it changes'
navTitle: 'What it changes'
seoTitle: 'What Kedvio changes on your Mac'
description: 'Which command changes which files, and what keeps running afterwards.'
slug: 'getting-started/what-it-changes'
---

Installing Kedvio adds one program to `~/.local/bin`. After that, what changes depends on which commands you run:

| Command                     | What it changes                                                                 |
| :-------------------------- | :------------------------------------------------------------------------------ |
| `outline`, `map`            | Nothing. They print a result                                                    |
| `pack`                      | Writes the file you name with `--output`                                        |
| `plan`, `doctor`, `status`  | Nothing                                                                         |
| `mcp connect`               | Adds one server to that agent's or editor's MCP settings                        |
| `setup`                     | Downloads the tools you pick, and edits the settings of the agents you pick     |
| `optimize enable`           | Adds a hook to Claude Code, a plugin to OpenCode, or instructions to Codex      |
| `metrics enable`            | Starts a record of sizes in Kedvio's own folder                                 |
| `metrics tool-calls enable` | Adds a recording hook to Claude Code or Codex                                   |
| `mcp compact`               | Shortens tool descriptions in agent settings                                    |
| `repair`                    | Puts back missing entries and hooks, and deletes saved outputs past your limits |
| `learn`                     | Adds rules to `AGENTS.md` or `CLAUDE.md`, after asking                          |

Most commands also create Kedvio's own folder, `~/Library/Application Support/Kedvio`, the first time you run one. If recording is on, `outline` adds a record there with the size of the file and of its outline.

The pages for [Claude Code](../agents/claude-code.md), [Codex](../agents/codex.md) and [OpenCode](../agents/opencode.md) list the exact files. Kedvio copies a settings file before adding or removing its own entries, and leaves your entries and comments alone. On uninstall, Kedvio leaves an entry if its command, arguments or environment were changed.

There is one exception. `kedvio repair` can sort the MCP servers in a settings file by name, and it makes no copy for that. `kedvio repair --dry-run` shows it first, so save a copy yourself if the order matters to you.

## Your shell files

RTK and MarkItDown are programs you can run yourself, so installing either one adds a marked `PATH` block to `~/.zshenv`, `~/.zprofile` and `~/.zshrc`. Any of the three that you don't have is created.

## What keeps running

Kedvio's commands finish and exit. The output hook runs for a moment after each command your agent runs. An MCP server, including `kedvio serve`, lives as long as the session that started it.

Codebase Memory is the exception. It's a separate project that needs its own background process, and that process stays after your agent closes. It's only installed if you pick it, or use the `full` or `focused` preset.

The tools aren't sandboxed. Each has its own folder and its own Python or Node packages, but it can reach whatever the agent that started it can reach.

To take any of it back, see [Undo and uninstall](undo.md).
