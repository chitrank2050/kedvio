---
title: 'Command output'
seoTitle: 'Kedvio commands: command output'
description: 'Shorten command output, and get the original back.'
slug: 'reference/cli/output'
---

## optimize

`kedvio optimize` shortens command output for Claude Code and OpenCode, and adds reading instructions for Codex. See [Shorter output](../../guides/shorter-output.mdx).

- `enable --client <CLIENT>`: Turn it on for one agent.
- `disable [--client <CLIENT>]`: Turn it off for one agent, or for all. Saved outputs stay.
- `status`: Show what is set up for each agent.

## expand

`kedvio expand <ID>` prints the original of a shortened output.

```text
kedvio expand 847817e1437e --head 25
```

- `--head <N>`, `--tail <N>`: Only the first or last lines.
- `--find <TEXT>`: Only the lines that contain this text, ignoring case, with two lines around each. It can't be combined with the other options.
- `--meta`: The agent, time and size instead of the text.

`--find` shows the first 50 matching lines and says how many more there are. Lines over 500 characters are cut, with a `…` at each cut.

## artifacts

`kedvio artifacts` looks after saved outputs.

- `list [--json]`: List the saved outputs.
- `limits [--days <1-90>] [--max-mb <10-500>]`: Show or change how long they're kept. Default 7 days and 50 MB.
- `prune [--days <N>] [--max-mb <MB>]`: Delete old ones now. `--days 0` deletes all of them.
