---
title: 'What it changes, and how to undo it'
navTitle: 'What it changes'
seoTitle: 'What Kedvio changes on your Mac and how to undo it'
description: 'Which files Kedvio edits, what keeps running, how to restore old settings, and how to uninstall.'
slug: 'getting-started/what-it-changes'
---

Installing Kedvio adds one program to `~/.local/bin`. After that, what changes depends on which commands you run:

| Command                     | What it changes                                                                 |
| :-------------------------- | :------------------------------------------------------------------------------ |
| `outline`, `map`            | Nothing. They print a result                                                    |
| `pack`                      | Writes the file you name with `--output`                                        |
| `plan`, `doctor`, `status`  | Nothing                                                                         |
| `mcp connect`               | Adds one server to that agent's or editor's MCP settings                        |
| `setup`                     | Downloads the tools you pick, and edits the settings of the agents you pick     |
| `optimize enable`           | Adds a hook to Claude Code, a plugin to OpenCode, or instructions to Codex      |
| `metrics enable`            | Starts a record of sizes in Kedvio's own folder                                 |
| `metrics tool-calls enable` | Adds a recording hook to Claude Code or Codex                                   |
| `mcp compact`               | Shortens tool descriptions in agent settings                                    |
| `repair`                    | Puts back missing entries and hooks, and deletes saved outputs past your limits |
| `learn`                     | Adds rules to `AGENTS.md` or `CLAUDE.md`, after asking                          |

The pages for [Claude Code](../clients/claude-code.md), [Codex](../clients/codex.md) and [OpenCode](../clients/opencode.md) list the exact files. Kedvio copies a settings file before adding or removing its own entries, and leaves your entries and comments alone. If you change something it added, it treats that as yours from then on.

There is one exception. `kedvio repair` can sort the MCP servers in a settings file by name, and it makes no copy for that. `kedvio repair --dry-run` shows it first, so save a copy yourself if the order matters to you.

## Your shell files

RTK and MarkItDown are programs you can run yourself, so installing either one adds a marked `PATH` block to `~/.zshenv`, `~/.zprofile` and `~/.zshrc`. Any of the three that you don't have is created.

## What keeps running

Kedvio's commands finish and exit. The output hook runs for a moment after each command your agent runs. An MCP server, including `kedvio serve`, lives as long as the session that started it.

Codebase Memory is the exception. It's a separate project that needs its own background process, and that process stays after your agent closes. It's only installed if you pick it, or use the `full` or `focused` preset.

The tools aren't sandboxed. Each has its own folder and its own Python or Node packages, but it can reach whatever the agent that started it can reach.

## Uninstall

```sh
kedvio uninstall --dry-run
kedvio uninstall
```

The first lists what would go. The second asks whether to go ahead, and whether to delete the program too. Then it removes the tools, their settings, and Kedvio's folder with your history and saved outputs. To keep the history, saved outputs and your Context7 key, add `--keep-cache`.

This also deletes the copies of your old settings. If you may need one, [copy it out](#get-old-settings-back) first. `--keep-cache` keeps only those in `management/`.

Some things stay:

- Anything Kedvio added that you've edited, moved or copied. It names each one so you can remove it. An edited OpenCode output plugin goes on shortening output, and saving the full originals, until you delete its file.
- RTK's own history in `~/Library/Application Support/rtk`, which includes the arguments of commands it ran.
- Copies of your files ending in `.kedvio-backup`. Kedvio lists them at the end.
- Files named `.kedvio-compact-recovery-*` next to your agent's settings, if you used `mcp compact`. They are full copies of your settings and can contain keys. Kedvio doesn't list them, so delete them yourself.
- Files in Kedvio's folder that Kedvio didn't create.

`CLAUDE.md` and `AGENTS.md` lose only Kedvio's block. The rest stays byte for byte, and if the file is a link, the link stays too.

### If it can't finish

When a settings file can't be read, for example, Kedvio removes what it can, says what's left and keeps its records. Fix the problem and run `kedvio uninstall` again. Tools you've installed yourself in the meantime are left alone, except Ponytail, which it may try to remove again.

If the message says a hook's record is damaged, it also says which hook to remove by hand first. For a damaged `mcp connect` record, Kedvio keeps the entry and names the file it's in.

### Without questions

```sh
curl -fsSL https://raw.githubusercontent.com/chitrank2050/kedvio/main/scripts/uninstall.sh | sh
```

If the clean-up fails, the script stops before deleting the program. Fix the problem it shows, then run `kedvio uninstall --purge`.

If you already deleted the program, install it again and uninstall properly. Deleting Kedvio's folder by hand leaves your agents pointing at tools that are gone.

Versions 0.5.4 and older left `mcp connect` entries behind. If you uninstalled one of those, delete the `kedvio` entry from each agent's MCP settings.

## Get old settings back

The copies are in Kedvio's folder, sorted by what made the change:

| Copy                                                                               | What it holds                                                                                                      |
| :--------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------- |
| `receipts/claude_code_backups/hook_*.json.bak`                                     | `~/.claude/settings.json`                                                                                          |
| `receipts/codex_backups/hook_*.json.bak`                                           | `~/.codex/hooks.json`                                                                                              |
| Other `.json.bak` and `.toml.bak` files there, and `receipts/<agent>_editor_*.bak` | The agent's MCP settings: `~/.claude.json`, `~/.codex/config.toml` or `~/.config/opencode/opencode.json`           |
| `receipts/<agent>_backups/context7_agents.md.bak`                                  | The agent's `CLAUDE.md` or `AGENTS.md`                                                                             |
| `management/backups/<id>-<agent>.backup`                                           | The file `kedvio optimize` changed: Claude Code's `settings.json`, Codex's `AGENTS.md` or OpenCode's output plugin |
| `management/backups/<id>-<number>.backup`                                          | A file changed by setup in the Mac app. `<id>.json` beside it lists which copy came from which file                |

Codex and OpenCode can also have an `AGENTS.md.kedvio-backup` next to their `AGENTS.md`. The next change of the same kind overwrites a `.bak` or `.kedvio-backup` file.

1. List the copies, newest first:

   ```sh
   cd ~/Library/Application\ Support/Kedvio
   find receipts management/backups -name '*.bak' -o -name '*.backup' | xargs ls -lt
   ```

2. Quit the agent. Open the copy beside the current file and copy back the settings you're missing.
3. Run `kedvio doctor`, then start the agent.

Copy settings back rather than replacing the whole file. The old copy doesn't have what Kedvio added later, and `kedvio optimize` can stop with an error when its entry has vanished. `kedvio repair` puts missing entries back, except those from `kedvio mcp connect`.

If your settings had keys in them, so do these copies.
