---
title: 'What the numbers mean'
seoTitle: 'What Kedvio measures and what it cannot'
description: 'The difference between recorded sizes, estimated tokens, prompt-cache counts and prices.'
slug: 'concepts/measurements'
---

Kedvio reports four kinds of number. They come from different places and shouldn't be added together.

| Number                 | Where it comes from                                                                 | How sure it is        |
| :--------------------- | :---------------------------------------------------------------------------------- | :-------------------- |
| Bytes before and after | Counted by Kedvio when a tool shortened something                                   | Measured              |
| Tokens saved           | Bytes removed, divided by four                                                      | Estimate              |
| RTK's totals           | Reported by RTK about its own commands                                              | RTK's estimate        |
| Prompt-cache tokens    | Written by Claude Code or Codex in its own transcripts, if you let Kedvio read them | Reported by the agent |

Prices are the estimated tokens multiplied by a rate, $3 per million unless you change it with `--cost-per-million`. That is a list price for input, so don't read it as money off your bill.

## Why less output isn't the same as a lower bill

Command output is one part of what an agent sends to its model. The rest is your instructions, the conversation so far, files it read and its own replies. Several things can cancel a saving out:

- Most of a long conversation is read from the prompt cache, at a lower price than new input.
- If a shortened result hides something the agent needed, it runs another command to find it.
- Replies cost more per token than input, and Kedvio doesn't change them.

To learn whether your own work costs less, compare the usage your provider reports over similar tasks, with and without Kedvio.

## Prompt caching

With [transcript reading](../reference/transcripts.md) on, `kedvio savings --cache` shows the share of input that was read from cache, separately for each agent. Your agent and its provider decide what gets cached, so a high share isn't Kedvio's doing.
