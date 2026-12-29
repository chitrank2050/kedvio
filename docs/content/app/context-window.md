---
title: 'Context window'
seoTitle: 'See how full your agent sessions get'
description: 'See how large your sessions grow, and pick a size to compact them at.'
slug: 'app/context-window'
---

An agent sends the whole conversation again with every reply, so a long session costs more than a short one. When it gets too long, the agent summarises it. That's called compacting.

This page shows how large your sessions grew, how much came from the prompt cache, and when they were compacted.

## Allow it first

The figures come from the transcripts that Claude Code and Codex keep on your Mac. Press **Allow** beside an agent, or use **Settings › Measurement**. Kedvio keeps token counts and times, never what was written. [Storage and privacy](../concepts/storage-and-privacy.md#transcripts) has the details.

OpenCode isn't supported.

## The suggested size

Kedvio replays your past sessions and works out at which size compacting would have used the fewest tokens. It needs at least one session with three replies.

To try the suggestion, copy the setting from the page and add it to your agent yourself. Kedvio doesn't change it for you. It's worked out from what you did before, so go back if your agent starts forgetting things you still need.
