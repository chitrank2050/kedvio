---
title: 'Suggest rules'
seoTitle: 'Suggest agent guidelines from Git history'
description: 'Use kedvio learn to turn fixes in your Git history into short rules for your agent.'
slug: 'guides/adaptive-learning'
---

`kedvio learn` looks through your recent commit messages for fixes and reverts, and suggests a rule for each kind it finds. One matching commit is enough. After a revert, for example, it suggests:

```text
- **Incremental Progress**: Make surgical, incremental modifications and verify each step before advancing to avoid rollbacks.
```

You choose whether to add the rules to `AGENTS.md` or `CLAUDE.md`:

```sh
kedvio learn --dry-run
kedvio learn
```

`--dry-run` only prints the suggestions. Without it, Kedvio asks before writing.

## Where suggestions come from

Kedvio reads the subjects of your last 20 commits, or as many as you give with `--commits`. Fixes for lint, tests or builds, and reverts, each lead to one rule. If [shortening](token-optimization.md) has saved any originals, it also looks there for a few common errors, such as a missing Python or Node module.

It matches keywords and picks from ready-made sentences, so expect some that don't fit. No model is involved, and it doesn't read your code.

Where a rule names a command, Kedvio takes it from the nearest `Cargo.toml`, `Package.swift`, `package.json`, `pyproject.toml` or `go.mod`. If there isn't one, the rule names no command.

## Choose the file

Kedvio uses `AGENTS.md` if it exists, then `CLAUDE.md`, and otherwise creates `AGENTS.md`. If your agent reads only `CLAUDE.md`, add `--target CLAUDE.md`. Any other file works too:

```sh
kedvio learn --target docs/agents.md --dry-run
```

The file can be at most 1 MiB.

Rules go inside a block marked as Kedvio's. The rest of the file isn't changed.
