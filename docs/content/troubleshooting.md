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

Kedvio copies a settings file before changing it. Where the copy is depends on what made the change:

| Copy in Kedvio's folder                                                            | What it holds                                                                                                  |
| :--------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------- |
| `receipts/claude_code_backups/hook_*.json.bak`                                     | `~/.claude/settings.json`                                                                                      |
| `receipts/codex_backups/hook_*.json.bak`                                           | `~/.codex/hooks.json`                                                                                          |
| Other `.json.bak` and `.toml.bak` files there, and `receipts/<agent>_editor_*.bak` | The agent's MCP settings: `~/.claude.json`, `~/.codex/config.toml` or `~/.config/opencode/opencode.json`       |
| `receipts/<agent>_backups/context7_agents.md.bak`                                  | The agent's `CLAUDE.md` or `AGENTS.md`                                                                         |
| `management/backups/<id>-<agent>.backup`                                           | The file the optimizer changed: Claude Code's `settings.json`, Codex's `AGENTS.md` or OpenCode's output plugin |
| `management/backups/<id>-<number>.backup`                                          | A file changed by setup in the Mac app. `<id>.json` beside it lists which copy came from which file            |

Codex and OpenCode can also have `AGENTS.md.kedvio-backup` next to their `AGENTS.md`. A `.bak` or `.kedvio-backup` file is replaced at the next change of the same kind.

1. List the copies, newest first:

   ```sh
   cd ~/Library/Application\ Support/Kedvio
   find receipts management/backups -name '*.bak' -o -name '*.backup' | xargs ls -lt
   ```

2. Quit the agent. Open the copy and the current file, and copy back the settings you're missing. Leave Kedvio's own entries in the current file as they are.
3. Run `kedvio doctor`, then start the agent.

> [!CAUTION]
> Don't replace the whole file if you can avoid it. That removes entries Kedvio added after the copy was made, and `kedvio optimize` and `kedvio uninstall` can then stop with an error because the file no longer matches Kedvio's records.

Copies can contain keys that were in your settings, so keep them private.

## The terminal looks broken after the dashboard

If the dashboard was killed instead of closed with `q`, run `reset`.

## Uninstall

If you used `kedvio mcp connect`, disconnect each agent and editor first, because uninstalling doesn't:

```sh
kedvio mcp disconnect --client claude
```

Then uninstall:

```sh
kedvio uninstall --dry-run
kedvio uninstall
```

If you uninstalled without disconnecting, delete the `kedvio` entry from the MCP settings of each agent or editor by hand. Installing Kedvio again doesn't help, because `disconnect` no longer recognizes the entry.

Uninstalling removes the tools, their settings and Kedvio's files, including history and saved outputs. It asks first, then asks whether to delete the `kedvio` program too. Files Kedvio didn't create stay in its folder. Add `--keep-cache` to keep the cache, history, saved outputs, your Context7 key and some copies of agent settings.

Two things stay either way: RTK's own history, which includes the arguments of the commands it ran, in `~/Library/Application Support/rtk`, and any `AGENTS.md.kedvio-backup` files. Delete them yourself if you don't want them.

To uninstall and delete the program without being asked:

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | sh
```

If the clean-up fails, the script stops and leaves the program installed. Fix the problem it shows, then run `kedvio uninstall --purge`.

If you've already deleted the program, install it again and then uninstall. Deleting its folder by hand would leave your agents pointing at tools that are gone.

## Report a problem

[Open an issue](https://github.com/chitrank2050/kedvio/issues) with the output of `kedvio --version` and `kedvio doctor`. Read the output first and remove anything private. Report security problems [privately](https://github.com/chitrank2050/kedvio/security/advisories/new).
