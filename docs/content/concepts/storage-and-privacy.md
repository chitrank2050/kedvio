---
title: "Storage Layout & Privacy Guarantees"
description: "Storage Layout & Privacy Guarantees usage, behavior and limits for the Kedvio CLI."
slug: "concepts/storage-and-privacy"
---

Kedvio separates ordinary installation state and configuration backups from opt-in aggregate metrics, output optimization and per-client transcript ingestion. Setup does not enable transcript ingestion or output artifact collection. The explicitly selected focused preset enables local aggregate metrics. Separately selected Codebase Memory maintains its own code index and daemon state; those are not Kedvio aggregate metrics. It is excluded from the recommended bundle, and its detached local daemon is disclosed before apply. Disabling its client registration does not promise deletion of upstream state or immediate daemon shutdown. Setup/update and selected managed tools can use the network; local processing does not make every integration offline.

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
├── metrics.jsonl        # Local bounded aggregate savings ledger
├── metrics.corrupt.*    # Original of a damaged ledger, kept before a rewrite
├── metrics.lock         # Process exclusivity lock for atomic writes
└── optimizer.enabled    # Opt-in marker for experimental output optimization
```

Set `KEDVIO_ROOT` to a full path to select a different data directory. An empty value counts as unset, and a relative path is refused.

---

## Privacy boundaries

### 1. Zero External Telemetry

Kedvio does not upload its local aggregate metrics as product analytics. Downloads, external documentation tools and coding clients have their own network behavior and privacy boundaries.

### 2. Zero-Trust Metrics Ledger

On macOS, when a sandbox blocks writes to the normal ledger, Kedvio can stage opted-in aggregate events in the user's private temporary directory. The dashboard and savings report include those events. Reset and prune apply to staged events too. A writable dashboard moves staged events into the regular ledger and saves the latest sandbox RTK totals. macOS can purge activity that the dashboard has not yet saved. In Codex, the managed RTK wrapper can also use a private temporary RTK database. RTK controls its own command history there. Kedvio reads RTK command history only for `kedvio savings --include-rtk-commands`, read-only, and reports labels without arguments. Use `kedvio dashboard` to view its totals and `kedvio metrics reset --all` to reset both tools’ counters.

When metrics recording is enabled (`kedvio metrics enable`), Kedvio logs only aggregate numeric measurements:

- Timestamp (RFC 3339)
- Client identifier (`claude`, `codex`, `opencode`)
- Tool/Category identifier (`outline`, `rtk`, `optimizer`; for MCP tool calls, the server and tool names)
- Uncompressed bytes and compressed bytes
- For MCP tool calls recorded with `kedvio metrics tool-calls enable`: the response's text size, the reported duration and whether the call failed. The ledger keeps at most 3,000 of these, dropping the oldest first, so they never push other sources out. They are costs, not savings, and are left out of `kedvio savings` and the dashboard

Transcript reading, a separate opt-in per client, keeps counts per response and a content-free timeline: the minute each response was observed, an unlinkable stand-in for its session, the model and context window when reported, and compactions with their sizes. It shows when you worked and how long sessions ran, never what was said. See [provider transcript counts](../reference/transcripts.md).

**What never touches the ledger:**

- Prompts and model responses
- Source code contents and file paths
- Command arguments, MCP tool arguments and MCP responses
- Environment variables
- API keys, credentials, and tokens

### 3. Reversible Local Artifacts

Enabling the Claude Code output optimizer also opts into retaining the exact original stdout in private local `artifacts/` files whenever it replaces output with folded lines or compacted JSON. Originals may contain credentials, source, personal data or other sensitive content printed by the tool. You can recover them with `kedvio expand <id>` using the full content ID or its unique prefix. If the original cannot be stored, the hook leaves the client output unchanged.

New optimizer artifacts omit the tool command from metadata. Older artifacts may still contain command metadata; enabling or disabling optimization does not migrate or delete them. Omitting command metadata does not redact commands or secrets that the tool itself printed in stdout.

Originals are deleted 7 days after they were last saved, or oldest first once they pass 50 MB in total. This is checked at most once an hour, when a new original is saved, so nothing is deleted while optimization is off; disabling it preserves existing artifacts. `kedvio artifacts limits --days <1-90> --max-mb <10-500>` changes both limits, which are kept in `artifacts.limits.json`. If that file is damaged, nothing is deleted automatically until the limits are set again. `kedvio artifacts prune`, repair cleanup or deletion also remove originals. `kedvio expand` can no longer return a deleted original. Explicit export, reading an artifact into a client, or an authorized MCP artifact grant can disclose content to that caller; artifacts are not an aggregate-only ledger.
