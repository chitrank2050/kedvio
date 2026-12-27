---
title: 'Packs'
seoTitle: 'Pack a folder into one document'
description: 'Put several files into one document that fits a size you set, with common keys and passwords masked.'
slug: 'guides/workspace-packing'
---

A pack is a folder in one document. Use it when an agent, or a chat window, needs several whole files at once.

```sh
kedvio pack src/state --max-tokens 12000 --output context.xml
```

Attach `context.xml` to a chat, or tell your agent to read it. An agent [connected to Kedvio](../getting-started/using-with-your-agent.md) can make a pack itself.

Name a folder, because a whole repository rarely fits. If the result is bigger than your limit, Kedvio replaces source files with their [outlines](symbol-outlines.md) until it fits. When even that isn't enough, it stops. `src/commands`, a larger folder, gives this with the same limit:

```text
Error packing workspace: Token budget exceeded: estimated 30644 tokens exceeds maximum limit of 12000
```

Nothing is written in that case. Pick a smaller folder, choose files as shown below, or raise the limit.

## Read it before you share it

Kedvio masks the keys and passwords it recognises. **It can miss one**, and it doesn't look for personal data such as names or addresses.

To see what a pack would contain, without the contents:

```sh
kedvio pack src/state --max-tokens 12000 --explain
```

This prints JSON with each file, its size and its `mode`: `full`, `outline` or `skipped`. Check the mode when a file matters to you, because an outline has no function bodies.

## Choose files

By pattern, written as in `.gitignore`. You can repeat both options, and `--exclude` wins:

```sh
kedvio pack . --include 'src/**/*.rs' --exclude '*test*' --max-tokens 32000
```

Or only what you've changed since a commit, which is handy for a review:

```sh
kedvio pack . --changed-since HEAD --max-tokens 32000
```

This includes staged changes, but not new files that Git doesn't track yet. Run it from the root of the repository.

Kedvio decides what to outline by size, not by what your task needs. If one file has to be complete, include only that file and its neighbours.

## Leave files out for good

Kedvio follows `.gitignore`, and skips `node_modules`, `target`, `dist`, `build` and `.venv`. For anything else you never want in a pack or a map, add a `.kedvioignore` with the same syntax.

[Pack rules](../reference/pack-rules.md) has the formats, the order in which files are outlined, and exactly what is masked.
