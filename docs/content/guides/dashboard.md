---
title: "Interactive Context Savings Dashboard"
description: "Interactive Context Savings Dashboard usage, behavior and limits for the Kedvio CLI."
slug: "guides/dashboard"
---

Kedvio features an interactive terminal dashboard (TUI) built with Rust and Ratatui that shows recorded byte reductions, estimated token reductions with their list price, and tool compression rates while its terminal process is running. Displayed costs are estimates; the dashboard does not cause provider savings.

---

## Launching the Dashboard

```bash
# Launch interactive dashboard
kedvio dashboard

# Or run savings in watch mode
kedvio savings --watch
```

---

## Key Features

1. **Live Stat Cards**: Displays estimated tokens saved, the list price of those tokens, aggregate compression percentage, and total tracked events.
2. **Installed tools**: `kedvio dashboard` shows local Kedvio aggregates and a bounded summary from the installed RTK tool; no raw command history or shared `/tmp` database is imported.
3. **Tools Breakdown Table**: Inspects savings per tool (`outline`, `rtk`, `optimizer`) including event counts, estimated input/output tokens, and compression ratios.
4. **Recent Activity Feed**: Recent recorded events with timestamps and byte deltas, including commands that saved zero bytes.

---

## Keyboard Navigation

| Key                                  | Action                                                                           |
| :----------------------------------- | :------------------------------------------------------------------------------- |
| `q` or `Esc`                         | Exit dashboard immediately (returns to the shell)                                |
| `Tab` or `1`-`3`                     | Switch between Overview, Tools Breakdown, and Live Activity tabs                 |
| `r`                                  | Force immediate metrics refresh from disk (flashes timestamp confirmation badge) |
| `f`                                  | Cycle the tool filter in Tools Breakdown or Live Activity.                       |
| `x` or `Shift+R`                     | Reset local Kedvio metrics? [y/N] (external RTK statistics are retained)         |
| `↑` / `↓`, `j` / `k`, or mouse wheel | Scroll within Tools Breakdown or Live Activity                                   |

---

## Verify recording in a restricted session

Run `kedvio metrics status` in the session where you use Kedvio. On macOS, `kedvio dashboard` saves staged aggregate events and RTK totals when it has write access. In a regular terminal, `kedvio savings --include-rtk` also saves both, and `kedvio metrics status` saves Kedvio events. Newly staged activity can be lost if macOS purges it before one of these commands saves it.

The tool filter cycles back to All. Overview always shows overall totals. RTK supplies aggregate command counts, so individual RTK calls do not appear in Activity.

## Customizing Cost Rates

By default, that price is calculated at **$3.00 per 1M tokens** as a configurable estimate, not verified current provider pricing. You can specify a custom rate to reflect your model tier (e.g., Opus at $15/1M or local models at $0/1M):

```bash
# Price tokens at $15.00 per million
kedvio dashboard --cost-per-million 15.00
```
