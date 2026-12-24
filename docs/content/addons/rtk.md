---
title: 'RTK'
seoTitle: 'Shorten command output with RTK'
description: 'How Kedvio connects RTK to each agent, what filtering can hide, and where RTK keeps its history.'
slug: 'addons/rtk'
---

[RTK](https://github.com/rtk-ai/rtk) runs a command for the agent and prints a shorter version of its output. A passing test run becomes a count, for example.

## Install

```sh
kedvio setup --tools rtk --client claude
```

How it's used depends on the agent:

- **Claude Code:** a hook rewrites supported commands before they run, so `cargo test` becomes `rtk cargo test`. Other commands are left alone. The hook needs `jq`; without it, commands run as usual.
- **Codex and OpenCode:** instructions ask the agent to add `rtk` itself. For OpenCode, Kedvio also adds RTK's own plugin when that wouldn't replace a file you have.

Installing RTK also adds a marked block to `~/.zshenv`, `~/.zprofile` and `~/.zshrc`, so your shell can find it. Kedvio creates any of these files you don't have.

## What it can hide

RTK decides what to leave out before Kedvio sees the result, so `kedvio expand` can't bring it back. When you need exact lines, locations or spacing, run the command without `rtk`.

RTK and Kedvio's [output optimization](../guides/token-optimization.md) can both be on. Output that RTK already shortened usually has little left to remove.

## Its history and totals

RTK keeps its own history of commands on your Mac, separate from Kedvio's records. Kedvio reads it only when you ask:

```sh
kedvio savings --include-rtk
kedvio savings --include-rtk-commands
```

The first shows RTK's own totals. The second lists commands by name, such as `cargo test`, without their arguments. It marks commands that RTK leaves out of its totals because their output was very large. `kedvio dashboard` shows the totals too.

To clear both histories, use `kedvio metrics reset --all`. Uninstalling Kedvio leaves RTK's history, including command arguments, in `~/Library/Application Support/rtk`.
