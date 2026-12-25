---
title: 'Storage and privacy'
seoTitle: 'What Kedvio stores and what it never records'
description: 'What Kedvio keeps on your Mac, what it never records, and when it uses the network.'
slug: 'concepts/storage-and-privacy'
---

Kedvio has no telemetry. What it stores stays in `~/Library/Application Support/Kedvio` on your Mac, readable only by your user account. [Files and folders](../reference/directory-structure.md) lists each file.

Four things are off until you turn them on, each separately. The one exception is the `focused` preset, which turns on recording and, if you set up Codex, the optimizer's instructions for it.

| Feature             | Turn it on with                                                     | What it keeps                             |
| :------------------ | :------------------------------------------------------------------ | :---------------------------------------- |
| Recording           | `kedvio metrics enable`                                             | Sizes and names. No content               |
| MCP call recording  | `kedvio metrics tool-calls enable --client claude`                  | Server, tool, size, duration and failures |
| Transcript reading  | [Naming the folder to read](../reference/transcripts.md#turn-it-on) | Token counts and times. No content        |
| Output optimization | `kedvio optimize enable --client claude`                            | **Full original outputs**, for a few days |

## Files that can hold private content

- **Saved originals.** When the optimizer shortens an output, it keeps the original exactly as printed. That can include source code, personal data or passwords. An original is deleted after 7 days, or sooner once they pass 50 MB in total. Clean-up runs when a new original is saved, so nothing is deleted while optimization is off. If one holds a secret, `kedvio artifacts prune --days 0` deletes every original now; you can't pick just one. Cleaning up in the Mac app moves them to `backups/` instead, and this command doesn't delete those.
- **Copies of agent settings.** Kedvio makes one before changing a file. If your settings contain keys, so do the copies. [Troubleshooting](../troubleshooting.md#get-an-agents-settings-back) lists where they are.
- **Converted documents.** MarkItDown's cache holds the text of files it converted.
- **Your Context7 key**, if you added one, as plain text in `credentials/context7.env`.

`kedvio uninstall` deletes all of these from Kedvio's folder. With `--keep-cache`, the saved originals, converted documents, Context7 key, records and the settings copies in `management/` stay.

Set `KEDVIO_ROOT` to a full path to use another folder. A relative path is refused, and an empty value counts as unset. If that folder also holds files Kedvio didn't create, uninstalling leaves them, and the folder, in place.

## What recording keeps

For each event: the time, the agent, the tool or category, the size before and after, and whether it failed. For MCP calls, also the duration when the agent reports it. Kedvio keeps at most 3,000 MCP calls, and drops the oldest first.

It never keeps prompts, replies, source code, file paths, command arguments, MCP arguments or responses, environment variables or keys.

## What transcript reading keeps

Agents save each conversation in a file on your Mac. With your permission, for each agent separately, Kedvio reads the token counts from those files. For each reply it keeps the counts, the minute, the model family and a stand-in for the session that can't be traced back to the file. It keeps the same for each time a conversation was compacted.

So this data shows when you worked and for how long, but not what was said. [Transcripts](../reference/transcripts.md) has the full list and the limits.

## RTK's history

RTK keeps its own history of the commands it ran, including their arguments. Kedvio reads it only when you use `kedvio savings --include-rtk` or `--include-rtk-commands`, or open the dashboard, and never shows arguments. `kedvio metrics reset --all` clears RTK's totals along with Kedvio's records. Uninstalling Kedvio leaves RTK's history in `~/Library/Application Support/rtk`.

## Temporary records from sandboxed agents

If an agent's sandbox blocks writes to Kedvio's folder, records go to a private temporary folder first. The dashboard and reports include them, and opening the dashboard moves them into the main file. macOS may delete temporary files before that happens. RTK in Codex can keep a temporary history in the same way.

## When the network is used

- `setup` and `update` download tools, Python and Node. So does installing, updating or repairing a tool in the Mac app.
- `repair` uses it only to put Ponytail back, through the agent.
- `update --check` and `manage release` ask GitHub for the latest Kedvio release.
- `mcp check context7 --online` sends one fixed public question to Context7.
- Context7 sends each lookup to its own service. Other tools and your agents have their own network use, which Kedvio doesn't control.
