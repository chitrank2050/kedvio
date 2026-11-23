---
title: "Managing addons"
description: "Managing addons usage, behavior and limits for the Kedvio CLI."
slug: "addons/overview"
---

Use managed addons when their capabilities help the current task. Each client controls which registered tools it discovers and exposes to its model; registration size is not a reliable prompt-token count.

## Inspect and toggle tools

```bash
kedvio mcp list
kedvio mcp disable serena --client opencode
kedvio mcp enable serena --client opencode
```

Changes go through client adapters and ownership receipts. Check the intended client after reloading; a configuration change alone does not qualify native discovery or invocation.

## Compact embedded metadata

```bash
kedvio mcp compact --client claude
kedvio mcp uncompact --client claude
```

Compaction processes explicitly embedded tool metadata in supported JSON/JSONC configuration. Ordinary dynamic MCP registrations and Codex TOML remain unchanged. The operation preserves surrounding syntax and creates an original backup plus an ownership receipt before mutation. It does not edit schemas returned by a running server, prove compatibility for every tool or measure provider prompt savings.

Restore refuses configuration drift, incomplete receipts and unowned legacy backups. Retained `.kedvio-compact-recovery-*` files can contain full configuration; keep them private and clean up deliberately only after client writers stop.

## Choose the right capability

- [RTK](rtk.md): supported command-output filters.
- [Serena](serena.md): semantic code tools with their own language-server requirements.
- [Context7](context7.md): external documentation retrieval.
- [Codebase Memory](codebase-memory.md): indexed symbol and relationship queries.
- [MarkItDown](markitdown.md): document conversion.
- [Ponytail](ponytail.md): guidance for smaller, simpler code changes.
