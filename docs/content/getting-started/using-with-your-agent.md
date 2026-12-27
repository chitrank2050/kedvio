---
title: 'Let your agent use it'
seoTitle: 'Make Claude Code, Codex or OpenCode use Kedvio'
description: 'Two ways to have your agent outline files and map the repository, and how to check that it does.'
slug: 'getting-started/using-with-your-agent'
---

An agent won't use Kedvio just because it's installed. There are two ways, and you need only one. If you work in a few projects, give it Kedvio's tools; you have to name each folder. If you move between many projects, or don't want another MCP server, put two lines in its instructions file.

## Give it the tools

From the root of your project:

```sh
kedvio mcp connect --client claude --root "$PWD"
```

Use `codex` or `opencode` for those agents. For VS Code, Cursor and others, see [Connect an editor](../reference/mcp-clients.md).

The agent gets three tools, `kedvio_outline`, `kedvio_map` and `kedvio_pack`, through MCP, the protocol agents use to call other programs. They can read the folder you named and nothing else, and they can't change files. The tools show up in every project you open with that agent, but only work on that folder. To allow more folders, name all of them in one command, because each `connect` replaces the list before it:

```sh
kedvio mcp connect --client claude --root ~/code/api --root ~/code/web
```

Start a new session so the agent loads them.

## Or ask in its instructions

If you'd rather not add an MCP server, put this in the project's `CLAUDE.md` or `AGENTS.md`:

```markdown
Before reading a source file of more than 150 lines, run `kedvio outline <file>` and read only the lines you need.
In a part of the repository you don't know, run `kedvio map <folder>` first.
```

It costs a few dozen tokens per session instead of three tool descriptions, but the agent is free to ignore it. 150 lines is only a starting point, so change it if it doesn't suit your code.

For Codex, `kedvio optimize enable --client codex` adds a similar instruction for every project. RTK's instructions for Codex and OpenCode include one too, so you may already have it.

## Check that it does

First, that the server starts:

```sh
kedvio mcp check kedvio --client claude
```

That proves the server works, not that your agent calls it. For that, ask for something only the tool can answer quickly:

```text
Use Kedvio to outline the longest source file here and tell me what it does.
```

You should see a `kedvio_outline` call, or `kedvio outline` in a Bash command if you used the instructions. Then give it a normal task and watch whether it still does it unprompted. If it doesn't, say so more firmly in `CLAUDE.md`. Agents differ here, and so do their versions.

## Stop

```sh
kedvio mcp disconnect --client claude
```

Remove the lines from your instructions file by hand if you added them.
