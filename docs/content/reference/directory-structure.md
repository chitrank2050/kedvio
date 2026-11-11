---
title: "Storage & Directory Layout Reference"
description: "Storage & Directory Layout Reference usage, behavior and limits for the Kedvio CLI."
slug: "reference/directory-structure"
---

This document details the exact filesystem paths managed by Kedvio on macOS Apple Silicon.

---

## Root Layout (`~/Library/Application Support/Kedvio`)

On macOS, Kedvio stores all local data in the standard platform application support directory:

```text
~/Library/Application Support/Kedvio/
├── runtimes/             # Isolated Python and Node toolchain runtimes
│   ├── python/           # Managed Python 3.12 runtime
│   └── node/             # Managed Node.js v22 runtime
│
├── tools/               # Installed standalone tools
│   ├── rtk/              # Rust Token Killer binary & symlinks
│   ├── serena/           # Serena LSP virtualenv & binaries
│   ├── context7/         # Context7 node_modules & index.js
│   ├── codebase-memory/  # Codebase Memory prebuilt native binary
│   └── markitdown/       # MarkItDown isolated virtualenv
│
├── receipts/            # Audit receipts of every config mutation per client
│   ├── claude_*.json
│   ├── codex_*.json
│   └── opencode_*.json
│
├── backups/             # Pre-modification backups for rollback
│
├── cache/               # Verified download archives (keyed by SHA-256)
│
├── artifacts/           # Local breadcrumb store for folded tool outputs
│
├── metrics.jsonl        # Local append-only token savings ledger
├── metrics.lock         # Process exclusivity lock for atomic writes
└── optimizer.enabled    # Opt-in marker for experimental output optimization
```

---

## Environment Overrides

| Variable      | Description                              | Default (macOS)                        |
| :------------ | :--------------------------------------- | :------------------------------------- |
| `KEDVIO_ROOT` | Overrides the entire root data directory | `~/Library/Application Support/Kedvio` |
| `NO_COLOR`    | Disables colored terminal output         | Unset                                  |
