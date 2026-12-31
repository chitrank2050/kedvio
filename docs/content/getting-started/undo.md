---
title: 'Undo and uninstall'
seoTitle: 'Turn off, undo or uninstall Kedvio'
description: 'Turn off one feature, get old settings back, or remove Kedvio completely.'
slug: 'getting-started/undo'
---

Each thing you turn on has a command that turns it off. You don't have to uninstall Kedvio to stop using part of it.

## Undo one thing

| To stop                                 | Run                                                 |
| :-------------------------------------- | :-------------------------------------------------- |
| Shorter output, or Codex's instructions | `kedvio optimize disable --client claude`           |
| Kedvio's tools in an agent              | `kedvio mcp disconnect --client claude`             |
| Recording sizes                         | `kedvio metrics disable`                            |
| Recording MCP calls                     | `kedvio metrics tool-calls disable --client claude` |
| One MCP server, such as Serena          | `kedvio mcp disable serena --client claude`         |

Use `codex` or `opencode` for those agents, and start a new session afterwards. MCP calls are only recorded in Claude Code and Codex. In the app, press **Turn off** or **Disconnect** where you turned it on.

To remove one tool, such as RTK, see [Choose tools](../tools/overview.mdx#remove).

## Remove everything

Uninstalling also deletes Kedvio's copies of your old settings. If you may need one, [copy it out first](#get-old-settings-back).

See what would go:

```text
kedvio uninstall --dry-run
```

Then remove it:

```text
kedvio uninstall
```

It asks whether to go ahead, and whether to delete the program too. Then it removes the tools, their settings, and Kedvio's folder with your history and saved outputs. To keep the history, saved outputs and your Context7 key, add `--keep-cache`. Of the settings copies, that keeps only the ones in `management/`.

Some things stay:

- The Mac app. Quit it and move Kedvio to the Trash. The install line puts it in the `Applications` folder of your home folder. If you dragged it there yourself, it may be in the main one.
- Kedvio leaves an entry in your agent's settings if its command, arguments or environment were changed. It lists these entries so you can remove them.
- An edited OpenCode output plugin may go on shortening output, and saving the full originals, until you delete its file.
- RTK's own history in `~/Library/Application Support/rtk`, which includes the arguments of commands it ran.
- Copies of your files ending in `.kedvio-backup`. Kedvio lists them at the end.
- Files named `.kedvio-compact-recovery-*` next to your agent's settings, if you used `mcp compact`. They are full copies of your settings and can contain keys. Kedvio doesn't list them, so delete them yourself.
- Files next to Kedvio's own in its folder. Anything you put inside a tool's folder goes with the tool.

`CLAUDE.md` and `AGENTS.md` lose only Kedvio's block. The rest stays byte for byte, and if the file is a link, the link stays too. In your shell files, the marked block goes completely, with any lines you added inside it.

## If uninstall fails

When a settings file can't be read, for example, Kedvio removes what it can, says what's left and keeps its records. Fix the problem and run `kedvio uninstall` again. Tools you've installed yourself in the meantime are left alone, except Ponytail, which it may try to remove again.

If the message says a hook's record is damaged, it also says which hook to remove by hand first. For a damaged `mcp connect` record, Kedvio keeps the entry and names the file it's in.

## One-line uninstall

This deletes your history, saved outputs, Context7 key and the program, without asking. To keep the first three, run `kedvio uninstall --keep-cache` instead.

```sh
curl -fsSL \
https://github.com/chitrank2050/kedvio/raw/main/scripts/uninstall.sh \
  | sh
```

If the clean-up fails, the script stops before deleting the program. Fix the problem it shows, then run `kedvio uninstall --purge`.

If you already deleted the program, reinstall Kedvio and run `kedvio uninstall`. This removes references to Kedvio's tools from your agents' settings and shell profiles.

Versions 0.5.4 and older left `mcp connect` entries behind. If you uninstalled one of those, delete the `kedvio` entry from each agent's MCP settings.

## Get old settings back

The copies are in Kedvio's folder, sorted by what made the change:

- `~/.claude/settings.json`: `receipts/claude_code_backups/hook_*.json.bak`
- `~/.codex/hooks.json`: `receipts/codex_backups/hook_*.json.bak`
- The agent's MCP settings (`~/.claude.json`, `~/.codex/config.toml` or `~/.config/opencode/opencode.json`): the other `.json.bak` and `.toml.bak` files in `receipts/<agent>_backups/`, and `receipts/<agent>_editor_*.bak`
- The agent's `CLAUDE.md` or `AGENTS.md`: `receipts/<agent>_backups/context7_agents.md.bak`
- The file `kedvio optimize` changed (Claude Code's `settings.json`, Codex's `AGENTS.md` or OpenCode's output plugin): `management/backups/<id>-<agent>.backup`
- A file changed by setup in the Mac app: `management/backups/<id>-<number>.backup`. `<id>.json` beside it lists which copy came from which file.

Codex and OpenCode can also have an `AGENTS.md.kedvio-backup` next to their `AGENTS.md`. The next change of the same kind overwrites a `.bak` or `.kedvio-backup` file.

1. List the copies, newest first:

   ```sh
   cd ~/Library/Application\ Support/Kedvio
   find receipts management/backups \
     -name '*.bak' -o -name '*.backup' | xargs ls -lt
   ```

2. Quit the agent. Open the copy beside the current file and copy back the settings you're missing.
3. Run `kedvio doctor`, then start the agent.

Copy settings back rather than replacing the whole file. The old copy doesn't have what Kedvio added later, and `kedvio optimize` can stop with an error when its entry has vanished. `kedvio repair` puts missing entries back, except those from `kedvio mcp connect`.

If your settings had keys in them, so do these copies.
