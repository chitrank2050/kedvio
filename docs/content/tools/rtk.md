---
title: 'RTK'
seoTitle: 'Shorten command output with RTK'
description: 'How Kedvio connects RTK to each agent, and what filtering can hide.'
slug: 'tools/rtk'
---

[RTK](https://github.com/rtk-ai/rtk) runs a command for the agent and prints a shorter version of its output. When tests pass, for example, the agent sees how many passed instead of a line for each one.

## Set up RTK

```text
kedvio setup --tools rtk --client claude
```

In Claude Code, a hook rewrites supported commands before they run, so `cargo test` becomes `rtk cargo test`. Other commands are left alone. The hook needs `jq`; without it, commands run as usual.

Codex and OpenCode get instructions to add `rtk` themselves. The same instructions tell them to outline files of more than 150 lines before reading them, and to avoid broad searches. For OpenCode, Kedvio also adds RTK's own plugin when that wouldn't replace a file you have.

It also goes on your shell's `PATH`, through a marked block in [your shell files](../getting-started/what-it-changes.md#your-shell-files).

## What it can hide

RTK decides what to leave out before Kedvio sees the result, so `kedvio expand` can't bring it back. When you need exact lines, locations or spacing, run `rtk proxy <command>`. In Claude Code, leaving out `rtk` isn't enough, because the hook adds it.

RTK and Kedvio's [own shortening](../guides/shorter-output.mdx) can both be on. Output that RTK already shortened usually has little left to remove.

## Its history and totals

RTK keeps its own history of commands on your Mac, separate from Kedvio's records. Kedvio reads it when you ask for it:

```text
kedvio savings --include-rtk
kedvio savings --include-rtk-commands
```

The first shows RTK's own totals. The second lists commands by name, such as `cargo test`, without their arguments. It marks commands that RTK leaves out of its totals because their output was very large. `kedvio dashboard` and the app's **Activity** pages show the totals too.

To clear Kedvio's records and RTK's totals, use `kedvio metrics reset --all`. RTK's history also holds the arguments of your commands. To be sure those are gone, delete `~/Library/Application Support/rtk`. If you record sizes and use Codex in a sandbox, also delete the `kedvio-rtk` folder in the one that `getconf DARWIN_USER_TEMP_DIR` prints. Uninstalling Kedvio deletes neither.

## Remove it

In the app, open the tool's row in **Tools** and choose **Remove**. In the terminal, [delete its hook](overview.mdx#remove).
