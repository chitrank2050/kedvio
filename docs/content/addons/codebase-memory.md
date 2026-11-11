---
title: "Codebase Memory MCP Integration Guide"
description: "Codebase Memory MCP Integration Guide usage, behavior and limits for the Kedvio CLI."
slug: "addons/codebase-memory"
---

Codebase Memory is a native high-performance code intelligence MCP server (`codebase-memory-mcp`) that maintains a persistent semantic graph of your repository's symbols, imports, and call sites.

---

## Why Codebase Memory

Standard AI coding assistants rely on broad `grep` or file listings to find where functions are called. On medium-to-large codebases, searching across directories dumps thousands of irrelevant search lines into context.

Codebase Memory provides index-backed graph retrieval:

- **Instant Call-Site Lookup:** Quickly answers _"Where is `MetricsLedger::load` called across the project?"_
- **Persistent Local Cache:** Stores the symbol index locally in `~/.kedvio/cache/codebase-memory/` (or macOS Application Support) without external cloud uploads.
- **Prompt Token Savings:** Replaces 50-file grep explorations with targeted symbol coordinates.

---

## Installation & Management

Kedvio installs the prebuilt Apple Silicon native binary (`aarch64-apple-darwin`) with verified SHA-256 checksums:

```bash
# Enable Codebase Memory across clients
kedvio mcp enable codebase-memory

# Enable specifically for Codex
kedvio mcp enable codebase-memory --client codex

# Check active status
kedvio mcp list
```

---

## Configuration Reference

Codebase Memory runs as a standalone binary with a dedicated local cache directory:

```bash
codebase-memory-mcp
```

Environment variables configured automatically by Kedvio:

- `CBM_CACHE_DIR`: Directory where repository symbol databases are cached (`~/.kedvio/cache/codebase-memory`).

---

## Disabling to Conserve Context

For small, single-file edits where symbol graph indexing is unnecessary:

```bash
# Temporarily disable Codebase Memory
kedvio mcp disable codebase-memory

# Turn back on when exploring large multi-package monorepos
kedvio mcp enable codebase-memory
```
