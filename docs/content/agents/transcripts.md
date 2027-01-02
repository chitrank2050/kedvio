---
title: 'Transcript counts'
seoTitle: 'Read token counts from agent transcripts'
description: 'Count tokens from Claude Code and Codex transcripts, cache included.'
slug: 'agents/transcripts'
---

Claude Code and Codex save each conversation in a file on your Mac, with the token counts their provider reported. If you allow it, Kedvio reads those counts and leaves the conversation alone. OpenCode isn't supported.

## Turn it on

You name the folder and allow each agent separately:

```text
kedvio metrics transcripts --client claude enable \
  --root ~/.claude/projects --history existing
kedvio metrics transcripts --client codex enable \
  --root ~/.codex/sessions --history existing
```

`--history existing` includes the conversations you already have. Use `--history new` to count only from now on.

Kedvio doesn't watch the folder. To read what's new, run `refresh` with the same `--root`:

```text
kedvio metrics transcripts --client claude refresh \
  --root ~/.claude/projects --all
```

`--all` keeps going until everything is read, which can take a while the first time. Without it, a refresh reads at most four files, starting with those that have something new. The report shows a backlog. When that reaches 0, Kedvio has read everything it can. Files that are too large or can't be read aren't in the backlog.

All the commands on this page use Codex if you leave out `--client`.

## See the results

How much of the input came from the prompt cache, for each agent:

```text
kedvio savings --cache
```

The share is cached input divided by all input, for the replies where the agent reported both. It's what the agent wrote down, and it doesn't show that Kedvio caused it.

The context size of every reply, and each time a conversation was compacted:

```text
kedvio metrics transcripts --client claude timeline \
  --since 2026-12-01T00:00:00Z
```

What it all cost, by what the money paid for:

```text
kedvio bill
```

[Where the money goes](../guides/bill-check.md) explains each line.

## What it keeps

For each reply: the counts, the minute, the model's name, the size of the context window if the agent reports it, whether a subagent wrote it, whether it was the session's first, and a code that stands in for the session. For Claude Code, also whether it used fast mode and how much it saved to the cache for an hour. The code doesn't contain the file's name or path. A model name Kedvio doesn't know is stored as `other`, in case it says something about you. Kedvio also keeps the time and size of each compaction, which is when the agent summarises a long conversation, and how many records each agent version wrote.

Together these show when you worked and for how long. They never include what was said.

These commands don't store the folder's path, which is why `refresh` asks for it again. The Mac app does store it, so that it can refresh by itself.

## How complete it is

Treat the counts as "at least this much". Kedvio skips records it doesn't recognise and never guesses a missing number. A file that was rewritten after Kedvio read it is set aside, and the counts from before are kept. The refresh report says how many records were rejected or skipped.

A reply copied into another file, for example when you resume or fork a session, is counted once.

When an agent update changes the format, `kedvio doctor` tells you, once it has seen at least 20 records from the new version and a tenth or more didn't fit.

For a long history, replies beyond the newest 15,000 to 20,000 are folded into the totals. They still count, but no longer appear in the timeline.

## Stop, or start over

```text
kedvio metrics transcripts --client claude disable
```

This stops reading and keeps the counts. If you turn it on again, Kedvio also reads what was written in between; to leave that out, reset and then enable with `--history new`.

Reset deletes the counts and permission. It asks for confirmation unless you pass `--yes`. Noninteractive use requires `--yes`.

```text
kedvio metrics transcripts --client claude reset --yes
```

Neither touches the agent's own files. You also need a `reset` to change the folder or the history choice, and after going back to Kedvio 0.5.12 or older.

## Prices for cached input

To estimate what caching was worth, write down the prices you want to assume:

```json title="pricing.json"
{
  "provider": "example-provider",
  "model": "explicitly-assumed-model",
  "currency": "USD",
  "effective_date": "2026-10-22",
  "scope": "all_selected_observations",
  "ordinary_input_usd_per_million": "3",
  "cache_read_usd_per_million": "0.3",
  "cache_write_usd_per_million": "3.75",
  "cache_write_assumption": "Every write lasts 5 minutes",
  "assume_missing_cache_writes_zero": false
}
```

```text
kedvio savings --cache --client claude \
  --cache-pricing pricing.json
```

The numbers above are examples, not current prices. One set of prices applies to everything counted for that agent, so the estimate is off if you used several models. Codex doesn't always report cache writes, and then there is no estimate unless you set `assume_missing_cache_writes_zero` to `true`.

The exact rules and limits are in the [maintainer notes](https://github.com/chitrank2050/kedvio/blob/main/docs/development/transcripts.md).

For totals across all agents, see [Savings in the terminal](../guides/terminal-savings.md).
