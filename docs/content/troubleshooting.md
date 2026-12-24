---
title: 'Troubleshooting'
seoTitle: 'Fix common Kedvio problems'
description: 'Find out what is wrong with a Kedvio setup and fix it.'
slug: 'troubleshooting'
---

Start with `doctor`. It only looks, and it lists the command that fixes each problem it finds:

```sh
kedvio doctor
kedvio repair --dry-run
kedvio repair
```

`repair` leaves settings you changed yourself alone. **Issues** in the report need a fix. **Advisories** (`ℹ`) are things Kedvio couldn't confirm, and don't need a repair.

## Command not found

Kedvio installs into `~/.local/bin`. If your terminal can't find `kedvio`, add that folder to your `PATH`. In `~/.zshrc` or `~/.bash_profile`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

In fish, run `fish_add_path ~/.local/bin`. Then open a new terminal window.

## The agent doesn't show a new tool

1. Quit the agent completely and open it again. Agents read their settings when they start.
2. Run `kedvio status`. It shows whether each server is on, off or missing for each agent.
3. If a server is off, turn it on with `kedvio mcp enable <tool> --client <agent>`.
4. Run `kedvio doctor` for anything listed as missing.

For Ponytail, check the agent's own plugin list too.

## An agent isn't detected

`kedvio clients` lists the agents Kedvio can find and their versions. Check that the agent's command, `claude`, `codex` or `opencode`, runs in the same terminal.

## Nothing is being recorded

- `kedvio metrics status` shows whether recording is on. It's off until you enable it.
- For MCP calls, `kedvio metrics tool-calls status` also shows whether Codex is waiting for you to approve the hook.
- The Claude Code hooks for RTK and MarkItDown need `jq`. Without it they do nothing. Check with `command -v jq`.

## `kedvio is already running`

Another Kedvio command is changing something. Let it finish, then try again. macOS releases the lock when that process ends, even if it crashed, so there is no lock file to delete.

## A saved output can't be found

`kedvio artifacts list` shows the originals that are still there. Kedvio deletes them after 7 days, or sooner when they take up more than 50 MB. [Output optimization](guides/token-optimization.md#get-the-original-back) shows how to keep them longer.

## The recorded sizes are damaged

A damaged line loses only that one record. Reports skip it and say so. To rewrite the file without it:

```sh
kedvio repair --tool metrics
```

The original is kept beside it as `metrics.corrupt.<time>`. Delete that copy yourself when you no longer need it.

## Get an agent's settings back

Kedvio copies a settings file before changing it. The copies are in the `backups` folder, named after the file and the time:

```sh
ls -t ~/Library/Application\ Support/Kedvio/backups/
```

Quit the agent, copy the one you want over the current file, then run `kedvio doctor`. Backups can contain keys that were in your settings, so keep them private.

## The terminal looks broken after the dashboard

If the dashboard was killed instead of closed with `q`, run `reset`.

## Uninstall

```sh
kedvio uninstall --dry-run
kedvio uninstall
```

This removes the tools, the settings Kedvio added and Kedvio's files, including history and saved outputs. It asks first, then asks whether to delete the `kedvio` program too. Files Kedvio didn't create stay in its folder. Add `--keep-cache` to keep the cache, history, saved outputs and your Context7 key.

To remove everything, program included, without being asked:

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | sh
```

If the clean-up fails, the script stops and leaves the program installed. Fix the problem it shows, then run `kedvio uninstall --purge`.

If you've already deleted the program, install it again and then uninstall. Deleting its folder by hand would leave your agents pointing at tools that are gone.

## Report a problem

[Open an issue](https://github.com/chitrank2050/kedvio/issues) with the output of `kedvio --version` and `kedvio doctor`. Read the output first and remove anything private. Report security problems [privately](https://github.com/chitrank2050/kedvio/security/advisories/new).
