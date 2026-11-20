---
title: "Interactive Context Savings Dashboard"
description: "Interactive Context Savings Dashboard usage, behavior and limits for the Kedvio CLI."
slug: "guides/dashboard"
---

Kedvio features an interactive terminal dashboard (TUI) built with Rust and Ratatui that shows recorded byte reductions, estimated token/cost reductions, and tool compression rates while its terminal process is running. Displayed costs are estimates; the dashboard does not cause provider savings.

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

1. **Live Stat Cards**: Displays estimated tokens saved, estimated dollar savings, aggregate compression percentage, and total tracked events.
2. **Separate RTK Opt-In**: The default dashboard reads local Kedvio aggregates. `kedvio savings --watch --include-rtk` additionally requests a bounded aggregate RTK summary; no raw command history or shared `/tmp` database is imported.
3. **Tools Breakdown Table**: Inspects savings per tool (`outline`, `rtk`, `optimizer`) including event counts, estimated input/output tokens, and compression ratios.
4. **Recent Activity Feed**: Recent recorded events with timestamps and byte deltas, including commands that saved zero bytes.

---

## Keyboard Navigation

| Key                                  | Action                                                                           |
| :----------------------------------- | :------------------------------------------------------------------------------- |
| `q` or `Esc`                         | Exit dashboard immediately (returns to the shell)                                |
| `Tab` or `1`-`3`                     | Switch between Overview, Tools Breakdown, and Live Activity tabs                 |
| `r`                                  | Force immediate metrics refresh from disk (flashes timestamp confirmation badge) |
| `x` or `Shift+R`                     | Reset local Kedvio metrics? [y/N] (external RTK statistics are retained)         |
| `↑` / `↓`, `j` / `k`, or mouse wheel | Scroll within Tools Breakdown or Live Activity                                   |

---

## Verify recording in a restricted session

Run `kedvio metrics status` in the same environment that will run Kedvio commands. If access to the normal state directory is denied, use an explicit private, writable state directory for a smoke test. Set `KEDVIO_ROOT` to the same directory for the test session and its dashboard, enable recording there, then compare the stored event count before and after an outline. This creates a separate ledger; it does not import or merge data into your normal dashboard.

For RTK, `kedvio savings --include-rtk` reads RTK’s separate aggregate summary. A registered MCP server or plugin does not by itself create a Kedvio metrics event.

## Customizing Cost Rates

By default, dollar savings are calculated at **$3.00 per 1M tokens** as a configurable estimate, not verified current provider pricing. You can specify a custom rate to reflect your model tier (e.g., Opus at $15/1M or local models at $0/1M):

```bash
# Calculate savings using $15.00 / 1M tokens
kedvio dashboard --cost-per-million 15.00
```
