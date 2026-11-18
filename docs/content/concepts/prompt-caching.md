---
title: "Prompt caching and measurement"
description: "Prompt caching and measurement usage, behavior and limits for the Kedvio CLI."
slug: "concepts/prompt-caching"
---

Kedvio does not guarantee a provider cache-hit rate. A client decides how it assembles requests, and a provider decides cache eligibility, matching, expiry and pricing. Local configuration byte counts cannot establish how many prompt tokens a provider caches or bills.

## What Kedvio controls

Managed instruction blocks and configuration adapters preserve user-owned content and make repeated owned operations predictable. They do not globally sort every configuration key, stabilize an entire conversation prefix or force a provider cache hit.

`kedvio mcp compact` handles explicitly embedded tool metadata in supported JSON/JSONC configurations. Ordinary dynamic MCP registrations and Codex TOML are unchanged: server-discovered schemas are not rewritten merely because a registration file becomes smaller. Compaction bytes are excluded from output-savings aggregates.

## Inspect configuration safely

```bash
kedvio doctor
kedvio plan --client codex
```

Review findings before applying changes. Repair reconciles supported owned configuration; it is not a cache optimizer or a promise to reorder user keys.

## Read cache reports

[Transcript reporting](../reference/transcripts.md) requires separate consent and supports only qualified client layouts. Reports distinguish cache-read, cache-write and other token categories, covered clients and unknown attribution. They describe reported usage, not a controlled experiment proving that Kedvio caused it.

```bash
kedvio savings --cache
```

Pricing estimates need explicit assumptions and remain separate from output-compression estimates. No real-provider billing or universal cache-effectiveness claim follows from a synthetic client integration test.
