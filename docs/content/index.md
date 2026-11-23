---
title: "Kedvio CLI documentation"
description: "Kedvio CLI setup, context workflows, recovery and reporting."
slug: "/"
---

Kedvio manages coding-agent integrations and provides focused workspace context, lexical outlines, bounded output transformations and local reporting. Start with the quickstart to install Kedvio and try its core commands. Add client integrations or local reporting only when you need them.

## Getting started

- [Quickstart](getting-started/quickstart.md): installation, preview and client setup.
- [Troubleshooting](troubleshooting.md): inspect failures, repair owned configuration and recover output.
- [CLI reference](reference/cli.md): commands and flags.

## Context workflows

- [Workspace packing](guides/workspace-packing.md): include/exclude patterns, changed files, estimated budgets and explanations.
- [Module maps](guides/module-maps.md): focused import-based navigation.
- [Symbol outlines](guides/symbol-outlines.md): lexical declarations and approximate source spans.
- [Output optimization](guides/token-optimization.md): per-client mechanisms and original retrieval.
- [Adaptive learning](guides/adaptive-learning.md): inspect repeated failure patterns.

## Client integrations

- [Claude Code](clients/claude-code.md)
- [Codex](clients/codex.md)
- [OpenCode](clients/opencode.md)
- [Scoped MCP clients](reference/mcp-clients.md)
- [Managed addons](addons/overview.md): [RTK](addons/rtk.md), [Serena](addons/serena.md), [Context7](addons/context7.md), [Codebase Memory](addons/codebase-memory.md), [MarkItDown](addons/markitdown.md), [Ponytail](addons/ponytail.md).

## Reporting and limits

- [Terminal dashboard](guides/dashboard.md)
- [Prompt caching and measurement](concepts/prompt-caching.md)
- [Transcript consent and cache reports](reference/transcripts.md)
- [Storage and privacy](concepts/storage-and-privacy.md)
- [Process architecture](concepts/zero-daemon-architecture.md)

Byte reductions, estimated tokens, provider-reported cache usage and estimated costs are different measurements. None alone proves a reduction in a provider invoice or an improvement in model answers. Reduction and execution time depend on the workload. Fixed warm Mac fixtures pass the approved core-hook p95 limits of 10ms passthrough and 50ms durable transformation; this is not a universal latency guarantee.

## Technical reference

- [Directory structure](reference/directory-structure.md)
- [Read-only stdio MCP tools](reference/mcp-server.md)
- [Structured management commands](reference/management.md)
