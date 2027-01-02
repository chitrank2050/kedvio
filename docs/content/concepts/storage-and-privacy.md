---
title: 'Storage and privacy'
seoTitle: 'What Kedvio stores and what it never records'
description: 'What stays on your Mac, what is never recorded, and what goes online.'
slug: 'concepts/storage-and-privacy'
---

Kedvio has no telemetry. What it stores stays in `~/Library/Application Support/Kedvio` on your Mac, readable only by your user account. [Files and folders](../reference/files-and-folders.md) lists each file.

Kedvio keeps records only for features you turn on, one at a time. In the app, they are in **Settings › Measurement**, **MCP servers** and **Optimizer**. The `focused` preset is the exception: it also turns on recording.

| Feature                                                         | What it keeps                             |
| :-------------------------------------------------------------- | :---------------------------------------- |
| [Recording](../guides/terminal-savings.md)                      | Sizes and names. No content               |
| [MCP call recording](../agents/claude-code.md#record-mcp-calls) | Server, tool, size, duration and failures |
| [Transcript reading](../agents/transcripts.md#turn-it-on)       | Token counts and times. No content        |
| [Shorter output](../guides/shorter-output.mdx)                  | **Full original outputs**, for a few days |

## Private content

These files can hold it:

- **Saved originals.** When Kedvio shortens an output, it keeps the original exactly as printed, passwords included. Originals are [deleted after a while](../guides/shorter-output.mdx#get-the-original-back), and `kedvio artifacts prune --days 0` deletes them all now. If you clean up in the Mac app instead, they move to `backups/`, which this command doesn't touch.
- **Copies of agent settings.** Kedvio makes one before adding or removing its entries. If your settings contain keys, so do the copies. [Get old settings back](../getting-started/undo.md#get-old-settings-back) lists where they are.
- **Converted documents.** MarkItDown's cache holds the text of files it converted.
- **Your Context7 key**, if you added one, as plain text in `credentials/context7.env`.

`kedvio uninstall` deletes all of these from Kedvio's folder. With `--keep-cache`, the saved originals, converted documents, Context7 key, records and the settings copies in `management/` stay. Outputs you removed in the Mac app are deleted either way.

Set `KEDVIO_ROOT` to a full path to use another folder. A relative path is refused, and an empty value counts as unset. If that folder also holds files Kedvio didn't create, uninstalling leaves them, and the folder, in place.

## Recording

For each event: the time, the agent, the tool or category, the size before and after, and whether it failed. For MCP calls, also the duration when the agent reports it. Reports include up to 10,000 events in total, including up to 3,000 MCP calls. Older events can drop out even if you never run `kedvio metrics prune`. The file can hold up to 1,000 more MCP calls before Kedvio drops the oldest.

It never keeps prompts, replies, source code, file paths, arguments, MCP responses or keys.

## Transcripts

Agents save each conversation in a file on your Mac. With your permission, for each agent separately, Kedvio reads the token counts from those files. For each reply it keeps the counts, the minute, the model's name and a code that stands in for the session. It also keeps the time and size of each compaction, which is when the agent summarises a long conversation.

So this data shows when you worked and for how long, but not what was said. [Transcript counts](../agents/transcripts.md) has the full list and the limits.

## The Mac app

The app has no telemetry. By itself it goes online only to look for its own updates. It shows what the `kedvio` command gives it, and reads these files itself:

| File                               | Why                                       | When                    |
| :--------------------------------- | :---------------------------------------- | :---------------------- |
| Kedvio's records, `metrics.jsonl`  | [Activity](../app/activity.mdx)           | Always                  |
| Claude Code's and Codex's settings | The compacting size on **Context window** | When you open that page |

It takes only the figures it shows. The app itself saves nothing but its preferences, such as the theme and the last folder you used.

## RTK's history

RTK keeps its own history of the commands it ran, including their arguments. Kedvio reads it only when you use `kedvio savings --include-rtk` or `--include-rtk-commands`, or open the dashboard or the app's **Activity** pages. It never shows arguments. [RTK's page](../tools/rtk.md#its-history-and-totals) shows how to clear it.

## Delete records

Turning a feature off keeps its old records. These delete them, after asking:

```text
kedvio metrics reset
kedvio metrics transcripts --client codex reset
kedvio metrics transcripts --client claude reset
```

The last two also withdraw permission to read that agent's transcripts.

## Sandboxed agents

If an agent's sandbox blocks writes to Kedvio's folder, records go to a private temporary folder first. The dashboard and reports include them, and opening the dashboard moves them into the main file. macOS may delete temporary files before that happens. RTK in Codex can keep a temporary history in the same way.

## Network use

- `setup` and `update` download tools, Python and Node. So does installing, updating or repairing a tool in the Mac app.
- `repair` uses it only to put Ponytail back, through the agent.
- The Mac app asks GitHub for a newer version when it opens and once a day. You can turn this off in **Settings › Updates**.
- `update --check` and `manage release` ask GitHub for the latest Kedvio release.
- `mcp check context7 --online` sends one fixed public question to Context7.
- Context7 sends each lookup to its own service. Other tools and your agents have their own network use, which Kedvio doesn't control.

## This website

This site and Kedvio's home page count visits with Cloudflare Web Analytics, which sets no cookies. Vercel hosts both sites and, like any web host, sees the IP address of each visitor. That is separate from the command and the app, which send no usage data.
