---
title: "Interactive Context Savings Dashboard"
description: "Interactive Context Savings Dashboard usage, behavior and limits for the Kedvio CLI."
slug: "guides/dashboard"
---

Kedvio features an interactive terminal dashboard (TUI) built with Rust and Ratatui that provides live monitoring of token reductions, dollar savings, and tool compression rates while its terminal process is running. Displayed costs are estimates; the dashboard does not cause provider savings.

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

1. **Live Stat Cards**: Displays total tokens saved, estimated dollar savings, aggregate compression percentage, and total tracked events.
2. **Dual-Engine Telemetry**: Combines local Kedvio metrics (lexical file outlines, TOON compacting) with external RTK command compression statistics.
3. **Tools Breakdown Table**: Inspects savings per tool (`outline`, `rtk`, `optimizer`) including command counts, input tokens, output tokens, and compression ratios.
4. **Recent Activity Feed**: Real-time log of recent optimization events with timestamps and byte deltas.

---

## Keyboard Navigation

| Key              | Action                                                                           |
| :--------------- | :------------------------------------------------------------------------------- |
| `q` or `Esc`     | Exit dashboard immediately (returns to the shell)                                |
| `Tab` or `1`-`3` | Switch between Overview, Tools Breakdown, and Live Activity tabs                 |
| `r` or `R`       | Force immediate metrics refresh from disk (flashes timestamp confirmation badge) |
| `x` or `Shift+R` | Reset all metrics and RTK stats? [y/N] (prompts with confirmation modal)         |
| `↑` / `↓`        | Scroll through table rows and event logs                                         |

---

## Customizing Cost Rates

By default, dollar savings are calculated at **$3.00 per 1M tokens** as a configurable estimate, not verified current provider pricing. You can specify a custom rate to reflect your model tier (e.g., Opus at $15/1M or local models at $0/1M):

```bash
# Calculate savings using $15.00 / 1M tokens
kedvio dashboard --cost-per-million 15.00
```
