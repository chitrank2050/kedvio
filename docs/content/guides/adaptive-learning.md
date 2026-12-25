---
title: 'Suggest project guidelines'
seoTitle: 'Suggest agent guidelines from Git history'
description: 'Use kedvio learn to turn repeated fixes in your Git history into short rules for your agent.'
slug: 'guides/adaptive-learning'
---

`kedvio learn` looks for mistakes that keep coming back and suggests a short rule for each one. You choose whether to add them to `AGENTS.md` or `CLAUDE.md`.

```sh
kedvio learn --dry-run
kedvio learn
```

`--dry-run` only prints the suggestions. Without it, Kedvio asks before writing.

## Where suggestions come from

- **Commit subjects.** It reads the last 20, or the number you give with `--commits`. Fixes for lint, tests or builds, and reverts, each lead to one rule.
- **Saved command output.** If [output optimization](token-optimization.md) has saved originals, it looks there for a few common errors, such as a missing Python or Node module.

The matching is by keyword. It doesn't read your code or your commits' contents, and it doesn't use a model. The rules are ready-made sentences, so read them and drop any that don't fit.

Where a rule names a command, Kedvio takes it from the nearest `Cargo.toml`, `Package.swift`, `package.json`, `pyproject.toml` or `go.mod`. If there isn't one, the rule names no command.

## Choose the file

Kedvio uses `AGENTS.md` if it exists, then `CLAUDE.md`, and otherwise creates `AGENTS.md`. To use another file:

```sh
kedvio learn --target docs/agents.md --dry-run
```

The file can be at most 1 MiB.

Rules go inside a block marked as Kedvio's. The rest of the file isn't changed.
