---
title: 'Recording and dashboard'
seoTitle: 'Record sizes and read the Kedvio dashboard'
description: 'Turn on local recording, open the terminal dashboard, and get the same figures as text or JSON.'
slug: 'guides/dashboard'
---

Kedvio records nothing until you turn it on:

```sh
kedvio metrics enable
kedvio metrics status
```

From then on it notes the size of each result it handled, before and after. The records stay on your Mac and hold no content. [Storage and privacy](../concepts/storage-and-privacy.md) lists every field.

## Open the dashboard

```sh
kedvio dashboard
```

It shows estimated tokens saved, their list price, a breakdown by tool and recent events. If RTK is installed, its totals appear too. If you let Kedvio read [transcripts](../reference/transcripts.md), so does prompt-cache use.

| Key                                 | Action                                       |
| :---------------------------------- | :------------------------------------------- |
| `Tab` or `1` to `3`                 | Switch between Overview, Tools and Activity  |
| `↑` `↓`, `j` `k` or the mouse wheel | Scroll                                       |
| `f`                                 | Show one tool at a time in Tools or Activity |
| `r`                                 | Read the files again now                     |
| `x` or `Shift+R`                    | Delete Kedvio's records, after asking        |
| `q` or `Esc`                        | Close                                        |

Overview always shows the total, whatever the filter. RTK reports totals only, so its commands don't appear one by one in Activity.

## Get the figures as text

```sh
kedvio savings
kedvio savings --client claude --since 2026-12-01T00:00:00Z
kedvio savings --json
```

Add `--include-rtk` for RTK's totals. The [reference](../reference/cli.md#kedvio-savings) has every filter.

## Change the price

Prices use $3 per million input tokens. Set your own rate, or 0 for a local model:

```sh
kedvio dashboard --cost-per-million 15
```

This is a list price for the estimated tokens, not a measured saving. See [What the numbers mean](../concepts/measurements.md).

## If an agent runs in a sandbox

Some agents block writes to Kedvio's folder. Kedvio then keeps the records in a private temporary folder and moves them over the next time you open the dashboard. macOS can clear temporary files, so records you never opened may be lost.
