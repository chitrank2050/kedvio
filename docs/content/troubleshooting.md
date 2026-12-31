---
title: 'Troubleshooting'
seoTitle: 'Fix common Kedvio problems'
description: 'Find out what is wrong with a Kedvio setup and fix it.'
slug: 'troubleshooting'
---

In the app, open **Diagnostics**. It checks your agents and tools without changing anything, and shows what a repair would change before you run it.

In the terminal, start with `doctor`. It only looks, too. For each problem it finds, it gives the command that fixes it or says that it needs a manual fix:

```text
kedvio doctor
```

If it suggests a repair, look at what would change first:

```text
kedvio repair --dry-run
```

Then run it:

```text
kedvio repair
```

`repair` leaves entries you changed yourself alone. **Issues** in the report need a fix. **Advisories** (`ℹ`) are things Kedvio couldn't confirm or that you changed, and don't need a repair.

## Command not found

Kedvio installs into `~/.local/bin`. If your terminal can't find `kedvio`, add that folder to your `PATH`. In `~/.zshrc` or `~/.bash_profile`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

In fish, run `fish_add_path ~/.local/bin`. Then open a new terminal window.

The app also looks in `~/.cargo/bin`, `/opt/homebrew/bin` and `/usr/local/bin`. If it can't find the command, it opens setup, where **Continue** installs the copy that came with the app. If setup says the command isn't in this build, run the [install line](getting-started/install.mdx#the-command) and press **Check again**.

## Agent never uses it

Installing Kedvio doesn't tell your agent about it. [Let your agent use it](getting-started/using-with-your-agent.md) does. If you've done that:

1. Start a new session, and approve the server if the agent asks.
2. Run `kedvio mcp check kedvio --client claude`, with your agent's name. If it fails, connect again.
3. Check that you're in the folder you connected. The tools can't read any other.
4. Ask for it by name: "Use Kedvio to outline the longest source file here."

If that works but the agent doesn't do it by itself, add [the short instruction](getting-started/using-with-your-agent.md#or-add-instructions) as well.

## New tool is missing

1. Quit the agent completely and open it again. Agents read their settings when they start.
2. Run `kedvio status`. It shows whether each server is on, off or missing for each agent.
3. If a server is off, turn it on with `kedvio mcp enable <tool> --client <agent>`.
4. Run `kedvio doctor` for anything listed as missing.

For Ponytail, check the agent's own plugin list too.

If `CLAUDE_CONFIG_DIR` or `CODEX_HOME` points your agent to another folder, Kedvio uses that folder too. Set the variable to a full path before you run `kedvio setup`. Kedvio remembers the folder, so the Mac app finds it without the variable.

If you set or change the variable later, Kedvio stays with the folder it was set up in, and `kedvio setup` and `kedvio doctor` warn you. To move it, run `kedvio uninstall --keep-cache`, then `kedvio setup`.

## Agent isn't detected

`kedvio clients` lists all three agents. `version unknown` means Kedvio couldn't run that agent's command. Check that the command, `claude`, `codex` or `opencode`, runs in the same terminal.

## Overview is empty

Check these in order:

1. **Record savings** is on in **Settings › Measurement**.
2. At least one agent is on in **Optimizer**, or has RTK in **Tools**.
3. You started a new session in the agent after turning it on.
4. The agent ran a command with repeated output, or one that RTK shortens.

Outlines count too, whether they come from `kedvio outline` or the agent's MCP tools. For the MCP tools, start a new session after turning on recording or updating Kedvio.

Many commands have nothing to remove. In **Events**, turn off **Hide zero savings** to see whether yours was recorded at all.

## Nothing is recorded

- `kedvio metrics status` shows whether recording is on. It's off until you enable it.
- For MCP calls, `kedvio metrics tool-calls status` also shows whether Codex is waiting for you to approve the hook. To approve it, run `/hooks` in Codex, or choose **Review hooks** in the message box of the Codex app.
- For RTK and MarkItDown in Claude Code, check [their hooks](#hook-is-missing).

## Hook is missing

`kedvio doctor` lists an RTK, MarkItDown or output hook that is gone from Claude Code's settings. To put it back:

```text
kedvio repair
```

`kedvio setup` also puts back the RTK and MarkItDown hooks when you choose those tools. Neither command changes a hook you edited.

If you deleted the RTK or MarkItDown hook on purpose, `kedvio update` leaves it out. `doctor` still lists it, and `repair` or `setup` would add it again. To stop shortening output, use `kedvio optimize disable --client claude`. It also works if the hook is already gone.

If you edited the output hook, OpenCode plugin or Codex instructions, `doctor` lists it under Advisories and leaves it alone, and `optimize disable` stops with an error. Delete the edited part yourself, then run `disable` again.

The RTK and MarkItDown hooks need `jq`, and do nothing without it. `doctor` tells you when it can't find `jq`. Claude Code may look in different folders than your terminal, so this is an advisory. Check with `command -v jq`.

## Already running

`kedvio is already running` means that another Kedvio command is changing something. Let it finish, then try again. macOS releases the lock when that process ends, even if it crashed, so there is no lock file to delete.

## Saved output is gone

`kedvio artifacts list` shows the originals that are still there. Older ones have been cleaned up. [Shorter output](guides/shorter-output.mdx#get-the-original-back) shows how to keep them longer.

## Damaged records

A damaged line loses only that one record. Reports skip it and say so. If a crash or power cut leaves half a line at the end, the next recording removes it. To rewrite the file without other damaged lines:

```text
kedvio repair --tool metrics
```

The original is kept beside it as `metrics.corrupt.<time>`. Delete that copy yourself when you no longer need it.

## Settings went wrong

Kedvio copies a settings file before adding or removing its entries. [Get old settings back](getting-started/undo.md#get-old-settings-back) shows where the copies are and how to use them.

## Versions don't match

If the app says **Update Kedvio or the CLI**, the app and the command don't understand each other's data. Run the [install line](getting-started/install.mdx#the-command) again to get the latest command. If that doesn't help, [update the app](getting-started/install.mdx#update).

## Terminal looks broken

If the dashboard was killed instead of closed with `q`, run `reset`.

## Report a problem

[Open an issue](https://github.com/chitrank2050/kedvio/issues) with the output of `kedvio --version` and `kedvio doctor`. For the app, use [its own issues page](https://github.com/chitrank2050/kedvio-app/issues) and the versions from **Settings › About**. Remove anything private first, from screenshots too. Report security problems [privately](https://github.com/chitrank2050/kedvio/security/advisories/new).
