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

`repair` leaves settings you changed yourself alone. **Issues** in the report need a fix. **Advisories** (`ℹ`) are things Kedvio couldn't confirm or that you changed, and don't need a repair.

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

Kedvio writes to `~/.claude` and `~/.codex`, even if `CLAUDE_CONFIG_DIR` or `CODEX_HOME` points your agent to another folder. Only Ponytail follows those, because the agent installs it.

## An agent isn't detected

`kedvio clients` lists the agents Kedvio can find and their versions. Check that the agent's command, `claude`, `codex` or `opencode`, runs in the same terminal.

## Nothing is being recorded

- `kedvio metrics status` shows whether recording is on. It's off until you enable it.
- For MCP calls, `kedvio metrics tool-calls status` also shows whether Codex is waiting for you to approve the hook.
- For RTK and MarkItDown in Claude Code, check [their hooks](#a-claude-code-hook-is-missing-or-does-nothing).

## A Claude Code hook is missing or does nothing

`kedvio doctor` lists an RTK, MarkItDown or output optimization hook that is gone from Claude Code's settings. To put it back:

```sh
kedvio repair
```

`kedvio setup` also puts back the RTK and MarkItDown hooks when you choose those tools. Neither command changes a hook you edited.

If you deleted the RTK or MarkItDown hook on purpose, `kedvio update` leaves it out. `doctor` still lists it, and `repair` or `setup` would add it again. To turn off output optimization, use `kedvio optimize disable --client claude`. It also works if the hook is already gone.

If you edited the optimizer's hook, OpenCode plugin or Codex instructions, `doctor` lists it under Advisories and leaves it alone, and `optimize disable` stops with an error. Delete the edited part yourself, then run `disable` again.

The RTK and MarkItDown hooks need `jq`, and do nothing without it. `doctor` tells you when it can't find `jq`. Claude Code may look in different folders than your terminal, so this is an advisory. Check with `command -v jq`.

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
> Don't replace the whole file if you can avoid it. That removes entries Kedvio added after the copy was made, and `kedvio optimize` can then stop with an error. `kedvio repair` puts missing entries back, except those from `kedvio mcp connect`.

Copies can contain keys that were in your settings, so keep them private.

## The terminal looks broken after the dashboard

If the dashboard was killed instead of closed with `q`, run `reset`.

## Uninstall

```sh
kedvio uninstall --dry-run
kedvio uninstall
```

Uninstalling removes the tools, their settings, entries added by `kedvio mcp connect`, and Kedvio's files, including history and saved outputs. It asks first, then asks whether to delete the `kedvio` program too. Files Kedvio didn't create stay in its folder. Add `--keep-cache` to keep the cache, history, saved outputs, your Context7 key and some copies of agent settings.

Anything Kedvio added that you've since edited stays, and Kedvio names it so you can remove it yourself. That includes hooks you moved or copied. An edited OpenCode output plugin keeps shortening output, and saving originals, until you delete its file.

Removing Kedvio's block from `CLAUDE.md` or `AGENTS.md` leaves the rest of the file exactly as it was. If the file is a link, Kedvio edits the linked file and keeps the link. It doesn't touch a file that has no Kedvio block.

Two things stay either way. Delete them yourself if you don't want them:

- RTK's own history, in `~/Library/Application Support/rtk`. It includes the arguments of the commands it ran.
- Copies of your files ending in `.kedvio-backup`. Kedvio lists them when it finishes.

If something can't be removed, for example because a settings file isn't valid, Kedvio removes what it can, names the rest and keeps its records. Fix the problem and run `kedvio uninstall` again. It leaves alone what you've installed yourself since, with one exception: if the agent refused to remove Ponytail the first time and you then reinstalled it, Kedvio tries to remove it again.

If one of Kedvio's hook records is damaged, the message says which hook to remove by hand first. If the record of an `mcp connect` entry is damaged, Kedvio says so, keeps the entry and names its file.

Kedvio 0.5.4 and earlier left `mcp connect` entries behind. If you uninstalled one of those, delete the `kedvio` entry from each agent's or editor's MCP settings by hand.

To uninstall and delete the program without being asked:

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | sh
```

If the clean-up fails, the script stops and leaves the program installed. Fix the problem it shows, then run `kedvio uninstall --purge`.

If you've already deleted the program, install it again and then uninstall. Deleting its folder by hand would leave your agents pointing at tools that are gone.

## Report a problem

[Open an issue](https://github.com/chitrank2050/kedvio/issues) with the output of `kedvio --version` and `kedvio doctor`. Read the output first and remove anything private. Report security problems [privately](https://github.com/chitrank2050/kedvio/security/advisories/new).
