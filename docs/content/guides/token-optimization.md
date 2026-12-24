---
title: 'Output optimization'
seoTitle: 'Shorten command output for coding agents'
description: 'How Kedvio shortens command output, how to get the original back, and what it leaves alone.'
slug: 'guides/token-optimization'
---

A test run or a retry loop can print the same line hundreds of times, and the agent reads all of it. Kedvio can shorten that output before the agent sees it. It's off until you enable it for an agent:

```sh
kedvio optimize enable --client claude
kedvio optimize status
```

| Agent       | What enabling does                                                           |
| :---------- | :--------------------------------------------------------------------------- |
| Claude Code | Adds a hook that handles each Bash result                                    |
| OpenCode    | Adds a plugin that handles each command result                               |
| Codex       | Adds instructions to outline long files before reading. No output is changed |

The rest of this page is about Claude Code and OpenCode.

## What it changes

**Repeated lines.** Identical lines in a row become one line with a count, such as `Retrying… [repeated 42 times]`. Lines that differ at all, or that repeat in an alternating pattern, stay as they are.

**JSON tables.** A list of records with the same simple fields becomes a header and rows, a format called TOON. Nested values, mixed records and anything that wouldn't get shorter stay as JSON.

Nothing else is touched. Line numbers in shortened output no longer match the original.

## Get the original back

Kedvio saves the original before it replaces anything. If it can't save it, the agent gets the full output. The agent sees a note with an ID, and you can use the same one:

```sh
kedvio expand 7a9f1c2d
kedvio expand 7a9f1c2d --head 30
kedvio artifacts list
```

> [!WARNING]
> Originals are stored as they were printed, including any passwords or keys. They are readable only by your user account.

An original is deleted after 7 days, or sooner if all of them together pass 50 MB, oldest first. Kedvio checks when it saves a new one, at most once an hour. To change the limits, or delete what is already past them:

```sh
kedvio artifacts limits --days 14 --max-mb 100
kedvio artifacts prune
```

If an original holds a secret, delete all of them, however new. There is no command to delete just one:

```sh
kedvio artifacts prune --days 0
```

Turning optimization off keeps the saved originals and stops the automatic clean-up.

## Limits

- Output over 256 KB is left alone.
- The OpenCode plugin waits at most 250 ms for JSON to be rewritten, then uses the original.
- Agents change. The formats were last checked end to end with Claude Code 2.1.285 and OpenCode 1.18.34.

## Does it save money?

It makes some outputs smaller, and [recording](dashboard.md) shows by how much. Whether that lowers your bill depends on the rest of the conversation. See [What the numbers mean](../concepts/measurements.md).
