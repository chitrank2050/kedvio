---
title: "Storage Layout & Privacy Guarantees"
description: "Storage Layout & Privacy Guarantees usage, behavior and limits for the Kedvio CLI."
slug: "concepts/storage-and-privacy"
---

Kedvio separates ordinary installation state and configuration backups from opt-in aggregate metrics, output optimization and per-client transcript ingestion. Setup does not enable content collection. Setup/update and selected managed tools can use the network; local processing does not make every integration offline.

---

## Directory Layout (macOS Apple Silicon)

On macOS, Kedvio adheres to the platform standard application support directory (`~/Library/Application Support/Kedvio`):

```text
~/Library/Application Support/Kedvio/
├── runtimes/             # Isolated Python and Node toolchain runtimes
├── tools/               # Installed standalone tools (Serena, Context7, RTK)
├── receipts/            # Audit receipts of every config change per client
├── backups/             # Pre-modification backups for instant rollback
├── cache/               # Verified download archives (keyed by SHA-256)
├── artifacts/           # Local breadcrumb store for folded tool outputs
├── metrics.jsonl        # Local append-only token savings ledger
├── metrics.lock         # Process exclusivity lock for atomic writes
└── optimizer.enabled    # Opt-in marker for experimental output optimization
```

_(On Linux or custom environments, the root defaults to `~/.local/state/kedvio` or can be overridden via `KEDVIO_ROOT`.)_

---

## Privacy boundaries

### 1. Zero External Telemetry

Kedvio does not upload its local aggregate metrics as product analytics. Downloads, external documentation tools and coding clients have their own network behavior and privacy boundaries.

### 2. Zero-Trust Metrics Ledger

When metrics recording is enabled (`kedvio metrics enable`), Kedvio logs only aggregate numeric measurements:

- Timestamp (RFC 3339)
- Client identifier (`claude`, `codex`, `opencode`)
- Tool/Category identifier (`outline`, `rtk`, `optimizer`)
- Uncompressed bytes and compressed bytes

**What never touches the ledger:**

- Prompts and model responses
- Source code contents and file paths
- Command arguments and environment variables
- API keys, credentials, and tokens

### 3. Reversible Local Artifacts

When the explicitly enabled optimizer folds a massive log output (e.g. 10,000 lines of build errors), the raw output is stored strictly on your local disk in `artifacts/`. You can view or restore it at any time with `kedvio expand <id>`. Artifacts contain original output and may include command metadata or sensitive content. Disabling optimization stops future processing but retains existing artifacts. Pruning or deletion can make a handle unavailable. Explicit export, reading an artifact into a client, or an authorized MCP artifact grant can disclose content to that caller; artifacts are not an aggregate-only ledger.
