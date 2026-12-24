---
title: "Storage & Directory Layout Reference"
description: "Storage & Directory Layout Reference usage, behavior and limits for the Kedvio CLI."
slug: "reference/directory-structure"
---

This reference lists common Kedvio storage paths on macOS Apple Silicon. Optional features create their files only when used.

---

## Root Layout (`~/Library/Application Support/Kedvio`)

On macOS, the default root for Kedvio-managed storage is the platform application support directory:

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
├── receipts/            # Versioned tool install and client-ownership receipts
│   └── <tool>-<version>.json  # Version punctuation is normalized, e.g. ponytail-1_0_0.json
│
├── backups/             # Backups retained for recovery and rollback
├── staging/             # In-flight installs and checksum-verified downloads
├── cache/               # Integration caches, such as converted documents and CBM indexes
├── artifacts/           # Local breadcrumb store for folded tool outputs
├── logs/                # Managed log directory
│
├── state.json           # Local installation state
├── lock                 # CLI process-exclusivity lock
├── metrics.jsonl        # Optional, bounded aggregate savings ledger
├── metrics.lock         # Serializes metrics access
├── metrics.enabled      # Aggregate-metrics opt-in marker
├── transcripts/         # Separately opted-in transcript-accounting state
├── artifacts.limits.json # Your limits for saved outputs, when changed
├── artifacts.pruned     # Time of the last automatic clean-up
└── optimizer.enabled    # Opt-in marker for experimental output optimization
```

`cache/` is not a SHA-keyed archive store. Installer downloads are staged under `staging/` and verified before use. Cache retention depends on the integration and explicit cleanup actions; this layout does not imply automatic expiry. Native client plugin stores and configuration files remain outside the Kedvio root.

---

## Environment Overrides

| Variable      | Description                              | Default (macOS)                        |
| :------------ | :--------------------------------------- | :------------------------------------- |
| `KEDVIO_ROOT` | Overrides the entire root data directory | `~/Library/Application Support/Kedvio` |
| `NO_COLOR`    | Disables colored terminal output         | Unset                                  |
