---
title: 'Where the money goes'
seoTitle: 'See what Claude Code and Codex sessions cost'
description: 'Split what your agents cost into replies, saving, re-reading and rebuilding.'
slug: 'guides/bill-check'
---

`kedvio bill` estimates what your Claude Code and Codex sessions cost, and what that money paid for. It works offline, from token counts Kedvio has already read.

## Before you start

Let Kedvio [read token counts](../agents/transcripts.md#turn-it-on) for each agent, then run the `refresh` command shown there. OpenCode isn't supported.

## Run it

```text
kedvio bill --client claude --since 2026-12-01T00:00:00Z
```

This example uses invented numbers:

```text
Where the money went: an estimate at list prices of 2027-01-02.
It isn't your invoice, and a subscription doesn't charge per token.

Claude Code
  $20.00 for 640 replies in 9 sessions, 2026-12-01 to 2026-12-31 (UTC)

  Re-reading the conversation        40%  $8.00
  Saving new content to the cache    25%  $5.00
  Rebuilding the cache               15%  $3.00
  Writing replies                    20%  $4.00
  Input outside the cache             0%  $0.00

  Cache rebuilt after a long pause: 4 times, $2.10
  Cache rebuilt after compacting: 2 times, $0.90
  Sessions start with about 40,000 tokens (middle of 9). Re-reading that start cost $1.60.
```

## What each line means, and what helps

| Line                            | What you pay for                                       | What can lower it                                                                  |
| :------------------------------ | :----------------------------------------------------- | :--------------------------------------------------------------------------------- |
| Re-reading the conversation     | The agent sends everything again with each step        | Fewer steps, shorter sessions, compacting earlier                                  |
| Saving new content to the cache | Files, command output and messages seen the first time | Shorter output, reading parts of files                                             |
| Rebuilding the cache            | Paying again for content that had been in the cache    | A new session for each new task, above all after a long pause                      |
| Writing replies                 | Everything the model writes, its thinking included     | Asking for less code and shorter answers                                           |
| Sessions start with             | Instructions, tools and skills loaded before you type  | Turning off servers and skills you don't use; `/context` in Claude Code lists them |

These are places to look. Kedvio can't promise that a change saves money, because the agent may take more steps in return.

With `--json`, `days` lists priced replies and their cost by UTC day, oldest first, skipping empty days.

The `long` figure shows how many main replies had prompts over 200,000 tokens and what they cost, already included in the total.

## How close it is

Kedvio uses each model's published price, so discounts, taxes and other fees aren't included. It leaves out models it has no price for, and says how many replies that was.

Claude Code records how long each part of the cache lasts, which changes the price. Kedvio didn't keep that before this command existed. Replies read by an older version use the lower price, and the report says how many there are. To price them fully, [reset and turn reading on again](../agents/transcripts.md#stop-or-start-over) with `--history existing`.

Codex doesn't always record what it saved to the cache, and never records its faster, more expensive modes. Its real cost can be higher.

For a long history, Kedvio keeps details for the newest 15,000 to 20,000 replies only, so older ones aren't in the bill.
