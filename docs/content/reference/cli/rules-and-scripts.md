---
title: 'Rules and scripts'
seoTitle: 'Kedvio commands: rules and scripts'
description: 'Suggest rules for an agent, and run Kedvio from a program.'
slug: 'reference/cli/rules-and-scripts'
---

## learn

`kedvio learn` suggests rules for `AGENTS.md` or `CLAUDE.md` from recent commit subjects and saved outputs. See [Suggested rules](../../guides/suggested-rules.mdx).

- `--commits <N>`: How many commits to read. Default 20.
- `--target <PATH>`: The file to add rules to, at most 1 MiB.
- `--dry-run`: Only print the rules.
- `--yes`, `-y`: Add them without asking.

## manage

`kedvio manage` is a versioned JSON interface for programs, used by the Mac app. A program makes a plan, shows it to you, and applies it by its ID. The [maintainer notes](https://github.com/chitrank2050/kedvio/blob/main/docs/development/management-interface.md) describe it.

## licenses

`kedvio licenses` prints Kedvio's license and those of the libraries built into it. It is long, so `kedvio licenses | less` helps.

## benchmark

`kedvio benchmark` measures how fast Kedvio's own hooks and commands run on your Mac. It works offline with made-up data.
