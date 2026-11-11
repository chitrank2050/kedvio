# Interactive Context Savings Dashboard

Kedvio features an interactive terminal dashboard (TUI) built with Rust and Ratatui that provides live monitoring of token reductions, dollar savings, and tool compression rates without background process overhead.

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
2. **Dual-Engine Telemetry**: Combines local Kedvio metrics (AST file outlines, TOON compacting) with external RTK command compression statistics.
3. **Tools Breakdown Table**: Inspects savings per tool (`outline`, `rtk`, `optimizer`) including command counts, input tokens, output tokens, and compression ratios.
4. **Recent Activity Feed**: Real-time log of recent optimization events with timestamps and byte deltas.

---

## Keyboard Navigation

| Key              | Action                                                                           |
| :--------------- | :------------------------------------------------------------------------------- |
| `q` or `Esc`     | Exit dashboard immediately (restores shell with 0 lingering RAM)                 |
| `Tab` or `1`-`3` | Switch between Overview, Tools Breakdown, and Live Activity tabs                 |
| `r` or `R`       | Force immediate metrics refresh from disk (flashes timestamp confirmation badge) |
| `x` or `Shift+R` | Reset all metrics and RTK stats? [y/N] (prompts with confirmation modal)         |
| `↑` / `↓`        | Scroll through table rows and event logs                                         |

---

## Customizing Cost Rates

By default, dollar savings are calculated at **$3.00 per 1M tokens** (standard input cost for Claude 3.5 Sonnet). You can specify a custom rate to reflect your model tier (e.g., Opus at $15/1M or local models at $0/1M):

```bash
# Calculate savings using $15.00 / 1M tokens
kedvio dashboard --cost-per-million 15.00
```
