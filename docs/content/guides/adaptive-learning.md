---
title: "Adaptive Failure Learning (`kedvio learn`)"
description: "Adaptive Failure Learning (`kedvio learn`) usage, behavior and limits for the Kedvio CLI."
slug: "guides/adaptive-learning"
---

`kedvio learn` analyzes your project's recent git commit history and terminal diagnostic failures to synthesize concise, actionable workspace guidelines, preventing agents from falling into repetitive token-wasting error loops.

---

## The Problem: Repetitive Error Loops

AI coding agents often make the same mistake repeatedly within a session:

- Re-running test suites without passing necessary environment flags.
- Forgetting project-specific import conventions or casing rules.
- Retrying failing commands using identical syntax.

---

## How Adaptive Learning Works

1. **Commit Message & Diff Mining:** Inspects the last 20 git commits to identify bugfix patterns (e.g. commits starting with `fix:`, `chore:`, or containing compiler error messages).
2. **Rule Synthesis:** Distills high-frequency failure resolutions into compact markdown bullets.
3. **Project Commands:** Names the lint, test and build commands of the nearest `Cargo.toml`, `Package.swift`, `package.json`, `pyproject.toml` or `go.mod`, up to the repository root. Without a recognised manifest the guidelines name no command.
4. **Managed Injection:** Appends synthesized rules to the managed block in `AGENTS.md` or `CLAUDE.md`.

---

## Usage Examples

```bash
# Analyze recent history and prompt for confirmation
kedvio learn

# Preview synthesized rules without writing to disk
kedvio learn --dry-run

# Analyze last 50 commits non-interactively
kedvio learn --commits 50 --yes

# Specify a custom target instruction file
kedvio learn --target ./rules/WORKSPACE.md
```
