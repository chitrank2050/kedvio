---
title: 'Savings in the terminal'
seoTitle: 'Record sizes and read the Kedvio dashboard'
description: 'Record how much was shortened, and read it in the terminal or as JSON.'
slug: 'guides/terminal-savings'
---

To find out whether any of this makes a difference for you, turn on recording and work as usual for a few days:

```text
kedvio metrics enable
```

Reports include up to 10,000 events in total, including up to 3,000 MCP calls. Older events can drop out even if you never run `kedvio metrics prune`.

The app shows the same records in [Activity](../app/activity.mdx).

Kedvio then notes how large each output was before and after it was shortened. It does the same for files you or your agent outline, with `kedvio outline` or through MCP. It records sizes and names on your Mac, never the content. [Storage and privacy](../concepts/storage-and-privacy.md#recording) lists the fields.

## Read the results

```text
kedvio savings
```

This is the report after the 41-line example from [Shorter output](shorter-output.mdx#check-that-it-works):

```text
Kedvio savings report
  Metrics file: available
  Events: 1
  Recorded input bytes (excluding RTK): 810
  Recorded output bytes (excluding RTK): 325
  Savings ratio: 59.9%
  Estimated tokens saved: 121
  List price of those tokens: $0.0004 …
```

The 325 bytes include the note Kedvio adds, so the saving is a little smaller than the 0.7 KB in the note itself. The ratio covers only outputs that Kedvio shortened, which may be a small part of what your agent read. [What the numbers mean](../concepts/measurements.md) explains how far to trust each line.

You can narrow it down, or get JSON for a script:

```text
kedvio savings --client claude --since 2026-12-01T00:00:00Z
kedvio savings --include-rtk
kedvio savings --json
```

RTK keeps its own totals, so this report leaves them out unless you ask. The live dashboard and the app include them.

## Watch it live

```text
kedvio dashboard
```

| Key                        | Action                                       |
| :------------------------- | :------------------------------------------- |
| `Tab`, or `1` to `3`       | Switch between Overview, Tools and Activity  |
| Arrows, `j` `k`, or scroll | Move up and down                             |
| `f`                        | Show one tool at a time in Tools or Activity |
| `r`                        | Read the files again now                     |
| `x` or `Shift+R`           | Delete Kedvio's records, after asking        |
| `q` or `Esc`               | Close                                        |

If you let Kedvio read [transcripts](../agents/transcripts.md), the dashboard also shows how much of the agents' input came from the prompt cache.

Prices use $3 per million input tokens. Set your model's rate with `--cost-per-million 15`, or 0 for a local model.

## Sandboxed agents

Some agents can't write to Kedvio's folder. The records then go to a private temporary folder, and move over when you next open the dashboard. macOS clears temporary files now and then, so open it before that happens.
