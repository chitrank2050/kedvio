---
title: 'MCP server'
seoTitle: 'Kedvio MCP server reference'
description: 'The tools, access rules and limits of kedvio serve.'
slug: 'agents/mcp-server'
---

`kedvio serve --mcp --root /absolute/workspace` lets an agent or editor read the folders you name. You don't normally run it yourself. The agent starts it, talks to it over stdin and stdout, and it exits when the session ends. Running it in a terminal gives an error, because it needs a pipe or socket. It opens no network port.

To set it up, use [`kedvio mcp connect`](../getting-started/using-with-your-agent.md).

## Tools

| Tool             | Arguments                                       | What it returns                                   |
| :--------------- | :---------------------------------------------- | :------------------------------------------------ |
| `kedvio_outline` | `path`, optional `root`                         | The [outline](../guides/outlines.mdx) of one file |
| `kedvio_map`     | optional `root`, `path`, `max_tokens`           | A [map](../guides/maps.mdx) of a folder           |
| `kedvio_pack`    | optional `root`, `path`, `max_tokens`, `format` | A [pack](../guides/packs.mdx) of a folder         |
| `kedvio_expand`  | `artifact_id`                                   | One saved original, if you allowed it             |

`root` is a number: 0 is the first folder you named, 1 the second. `format` is `xml`, `markdown` or `json`.

`kedvio_expand` exists only if you start the server with `--artifact-id` and the full 64-character ID, up to 64 times. Allowing a folder doesn't allow saved originals.

## What it can read

Up to eight folders, and only those. The agent can't add one, and a path can't lead out of them. Symbolic links and files with more than one hard link are refused. Maps and packs leave out ignored files, [as they do in the terminal](../reference/pack-rules.md#included-files). Ignore files above the folder the agent asks for count too, up to the folder you allowed. `.git` is always refused. An outline doesn't check: if the agent names an ignored file in the folder, it gets the outline.

Keys and passwords that Kedvio recognises are masked, and the agent can't turn that off. It can miss one.

## Limits

These are lower than for the commands, so that a call finishes within its ten seconds.

| Limit                     | Pack    | Map                             |
| :------------------------ | :------ | :------------------------------ |
| Files                     | 256     | 2,048 source files              |
| Size of one file          | 256 KiB | 1 MiB, larger ones are left out |
| Total read                | 4 MiB   | 16 MiB                          |
| Files and folders visited | 4,096   | 20,000                          |

`kedvio_outline` reads files up to 256 KiB. Packs and maps go 32 folders deep, and `max_tokens` can be at most 16,000. Past a limit, the agent gets an error that asks for a smaller folder, never part of an answer.

The server handles one tool call at a time and answers others with a "busy" error. It uses protocol version 2025-11-25. The [maintainer notes](https://github.com/chitrank2050/kedvio/blob/main/docs/development/mcp-server.md) have the rest of the contract.
