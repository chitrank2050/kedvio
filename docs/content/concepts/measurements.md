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

Prices are the estimated tokens multiplied by a rate, $3 per million unless you change it with `--cost-per-million`. That is a list price for input, not money off your bill.

## Why less output isn't the same as a lower bill

Command output is one part of what an agent sends to its model. The rest is your instructions, the conversation so far, files it read and its own replies. Several things can cancel a saving out:

- Most of a long conversation is read from the prompt cache, at a lower price than new input.
- If a shortened result hides something the agent needed, it runs another command to find it.
- Replies cost more per token than input, and Kedvio doesn't change them.

So treat a recorded reduction as a fact about that output. To learn whether your own work costs less, compare the usage your provider reports over similar tasks.

## Prompt caching

Your agent decides how to build a request, and the provider decides what is cached, for how long and at what price. Kedvio doesn't guarantee a cache-hit rate.

With [transcript reading](../reference/transcripts.md) on, `kedvio savings --cache` shows the share of input that was read from cache, separately for each agent. It describes what the agent reported. It doesn't show that Kedvio caused it.

`kedvio mcp compact` makes some configuration files smaller. Those bytes aren't counted as savings, because a smaller file doesn't mean the agent sends less to its model.

## Speed

If you enable the output hook, it runs after every Bash command, so it has a speed limit in its release tests. On a warm Mac with fixed inputs, 95% of runs must finish within 10 ms when there is nothing to change and 50 ms when it has to save the original. Other machines and first runs can be slower.

The [test records](https://github.com/chitrank2050/kedvio/blob/main/docs/evaluations/cli-gap-closure/acceptance.md) list the versions, inputs and results.
