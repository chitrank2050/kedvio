---
title: 'Sizes and tokens'
seoTitle: 'Kedvio commands: sizes and tokens'
description: 'Record sizes, read them, and watch them live.'
slug: 'reference/cli/sizes'
---

## metrics

`kedvio metrics` turns recording on and off, and deletes records.

- `enable`, `disable`, `status`: Turn the recording of sizes on or off, or check it.
- `prune --before <TIME> [--yes]`: Delete records from before a time such as `2026-12-01T00:00:00Z`.
- `reset [--yes] [--all]`: Delete all records. `--all` also clears RTK's totals.
- `tool-calls enable --client <claude|codex>`: Record the server, tool, size and failures of MCP calls. Needs `metrics enable`. Codex also asks you to [approve the hook](../../agents/codex.md#record-mcp-calls).
- `tool-calls disable [--client <claude|codex>]`, `tool-calls status [--json]`: Stop recording MCP calls, or see whether it's on.
- `transcripts`: Read token counts from transcripts. See [Transcript counts](../../agents/transcripts.md).

## bill

`kedvio bill` estimates what your agents cost, from [transcripts](../../agents/transcripts.md) it has already read. See [Where the money goes](../../guides/bill-check.md).

- `--client <claude|codex>`: Only this agent.
- `--since <TIME>`: Only replies from this time on, such as `2026-12-01T00:00:00Z`.
- `--json`: Print JSON.

## savings

`kedvio savings` reports the recorded sizes. See [Savings in the terminal](../../guides/terminal-savings.md).

```text
kedvio savings --client claude --since 2026-12-01T00:00:00Z
```

- `--client`, `--source`, `--tool`, `--category`: Count only matching records. A category is a kind of command, such as `cargo` or `git`.
- `--since <TIME>`, `--until <TIME>`: Limit the period.
- `--include-rtk`: Add RTK's own totals.
- `--include-rtk-commands`: List the commands RTK handled, by name only. Those it leaves out of its totals because they were very large are marked.
- `--cost-per-million <USD>`: Price per million input tokens. Default 3.
- `--cache`: Show prompt-cache use from [transcripts](../../agents/transcripts.md#see-the-results) instead. `--cache-root` refreshes the counts first, and `--cache-pricing` uses your own prices.
- `--watch`, `-w`: Open the dashboard. It can't be combined with `--json` or the filters.
- `--json`: Print JSON. `ledger_skipped_lines` appears if damaged records were left out.

In JSON, `rtk_summary.daily_incomplete` appears only when the daily figures do not cover the full totals.

With `--include-rtk-commands`, `rtk_commands` includes these fields.

- `partial` is true if Kedvio could not read an existing database.
- `truncated` is true if Kedvio limited the list or stopped scanning. If `scan_truncated` is true, `total_commands` is a lower bound and the ranking covers only the commands scanned.
- `commands[].duration_ms` is the recorded duration in milliseconds, or `null` if RTK did not record it.

## dashboard

`kedvio dashboard` shows the recorded sizes in a live view. See [its keys](../../guides/terminal-savings.md#watch-it-live).

- `--interval-ms <MS>`: How often it refreshes. The default is 1,000 ms. Values below 100 ms use 100 ms.
- `--cost-per-million <USD>`: Default 3.
