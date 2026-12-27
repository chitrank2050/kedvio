---
title: 'Troubleshooting'
seoTitle: 'Fix common Kedvio problems'
description: 'Find out what is wrong with a Kedvio setup and fix it.'
slug: 'troubleshooting'
---

Start with `doctor`. It only looks. For each problem it finds, it gives the command that fixes it or says that it needs a manual fix:

```sh
kedvio doctor
kedvio repair --dry-run
kedvio repair
```

`repair` leaves entries you changed yourself alone. **Issues** in the report need a fix. **Advisories** (`ℹ`) are things Kedvio couldn't confirm or that you changed, and don't need a repair.

## Command not found

Kedvio installs into `~/.local/bin`. If your terminal can't find `kedvio`, add that folder to your `PATH`. In `~/.zshrc` or `~/.bash_profile`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

In fish, run `fish_add_path ~/.local/bin`. Then open a new terminal window.

## The agent never uses Kedvio

Installing Kedvio doesn't tell your agent about it. [Let your agent use it](getting-started/using-with-your-agent.md) does.

## The agent doesn't show a new tool

1. Quit the agent completely and open it again. Agents read their settings when they start.
2. Run `kedvio status`. It shows whether each server is on, off or missing for each agent.
3. If a server is off, turn it on with `kedvio mcp enable <tool> --client <agent>`.
4. Run `kedvio doctor` for anything listed as missing.

For Ponytail, check the agent's own plugin list too.

Kedvio writes to `~/.claude` and `~/.codex`, even if `CLAUDE_CONFIG_DIR` or `CODEX_HOME` points your agent to another folder. Only Ponytail follows those, because the agent installs it.

## An agent isn't detected

`kedvio clients` lists all three agents. `version unknown` means Kedvio couldn't run that agent's command. Check that the command, `claude`, `codex` or `opencode`, runs in the same terminal.

## Nothing is being recorded

- `kedvio metrics status` shows whether recording is on. It's off until you enable it.
- For MCP calls, `kedvio metrics tool-calls status` also shows whether Codex is waiting for you to approve the hook.
- For RTK and MarkItDown in Claude Code, check [their hooks](#a-claude-code-hook-is-missing-or-does-nothing).

## A Claude Code hook is missing or does nothing

`kedvio doctor` lists an RTK, MarkItDown or output hook that is gone from Claude Code's settings. To put it back:

```sh
kedvio repair
```

`kedvio setup` also puts back the RTK and MarkItDown hooks when you choose those tools. Neither command changes a hook you edited.

If you deleted the RTK or MarkItDown hook on purpose, `kedvio update` leaves it out. `doctor` still lists it, and `repair` or `setup` would add it again. To stop shortening output, use `kedvio optimize disable --client claude`. It also works if the hook is already gone.

If you edited the output hook, OpenCode plugin or Codex instructions, `doctor` lists it under Advisories and leaves it alone, and `optimize disable` stops with an error. Delete the edited part yourself, then run `disable` again.

The RTK and MarkItDown hooks need `jq`, and do nothing without it. `doctor` tells you when it can't find `jq`. Claude Code may look in different folders than your terminal, so this is an advisory. Check with `command -v jq`.

## `kedvio is already running`

Another Kedvio command is changing something. Let it finish, then try again. macOS releases the lock when that process ends, even if it crashed, so there is no lock file to delete.

## A saved output can't be found

`kedvio artifacts list` shows the originals that are still there. Older ones have been cleaned up. [Shorten command output](guides/token-optimization.md#get-the-original-back) shows how to keep them longer.

## The recorded sizes are damaged

A damaged line loses only that one record. Reports skip it and say so. To rewrite the file without it:

```sh
kedvio repair --tool metrics
```

The original is kept beside it as `metrics.corrupt.<time>`. Delete that copy yourself when you no longer need it.

## Settings went wrong after a change

Kedvio copies a settings file before adding or removing its entries. [Get old settings back](getting-started/what-it-changes.md#get-old-settings-back) shows where the copies are and how to use them.

## The terminal looks broken after the dashboard

If the dashboard was killed instead of closed with `q`, run `reset`.

## Report a problem

[Open an issue](https://github.com/chitrank2050/kedvio/issues) with the output of `kedvio --version` and `kedvio doctor`. Read the output first and remove anything private. Report security problems [privately](https://github.com/chitrank2050/kedvio/security/advisories/new).
