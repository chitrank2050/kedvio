---
title: 'Shorten command output'
seoTitle: 'Shorten command output for coding agents'
description: 'Fold repeated lines before your agent reads them, and get the original back when you need it.'
slug: 'guides/token-optimization'
---

A test run or a retry loop can print the same line hundreds of times, and the agent reads all of it. Kedvio can fold those lines first:

```sh
kedvio optimize enable --client claude
```

Use `opencode` for OpenCode. Codex has no way to change a command's output, so there `enable` only adds [instructions](../clients/codex.md#reading-instructions), and the rest of this page doesn't apply.

## Check that it works

Start a new session and ask your agent to run this:

```sh
for i in $(seq 40); do echo "Retrying connection"; done; echo "Connected"
```

It should get this instead of 41 lines:

```text
Retrying connection [repeated 40 times]
Connected

[Kedvio: Folded 39 lines (saved 0.7 KB). Retrieve full output with 'kedvio expand 847817e1437e' or inspect …]
```

`kedvio artifacts list` now shows one saved output. If it doesn't, run `kedvio doctor`.

## What it changes

Two things only:

- **Identical lines in a row** become one line with a count. Lines that differ at all stay, and so do lines that repeat in turn, like A B A B.
- **A JSON list of similar, simple records** becomes a header and rows, in a format called TOON. Anything nested or mixed stays as JSON, and so does a list that wouldn't get shorter.

Line numbers in the shortened output no longer match the original. Output over 256 KB is passed on as it is.

This makes some outputs much smaller and most outputs no smaller at all. [Record the sizes](dashboard.md) for a week to see which kind you have. For shorter `git` and test output in general, look at [RTK](../addons/rtk.md).

## Get the original back

Kedvio saves the original before it changes anything. If it can't, the agent gets the full output. The note has the ID, and your agent can use it too. If the note would cost more than the shortening saves, it is left out, and `kedvio artifacts list` has the ID.

```sh
kedvio expand 847817e1437e
kedvio expand 847817e1437e --head 30
```

Originals are deleted after 7 days, or oldest first once they pass 50 MB. To keep them longer:

```sh
kedvio artifacts limits --days 14 --max-mb 100
```

Kedvio cleans up when it saves a new original. While this feature is off, old ones stay until you run `kedvio artifacts prune` or `kedvio repair`.

> [!WARNING]
> **Originals can contain secrets.** They are stored exactly as printed, readable only by your user account. If one holds a key, `kedvio artifacts prune --days 0` deletes all of them. You can't delete just one.

## Turn it off

```sh
kedvio optimize disable --client claude
```

The saved originals stay until you prune them.

## Does it slow commands down?

The hook runs after every Bash command. In Kedvio's release tests, 95% of runs have to finish within 10 ms when there is nothing to fold, and within 50 ms when an original is saved. The first run can be slower. In OpenCode, Kedvio waits at most 250 ms to rewrite JSON, then passes on the original.

## Versions

This depends on how each agent hands over its output, and that changes. It was last tested from start to finish with Claude Code 2.1.285 and OpenCode 1.18.34.
