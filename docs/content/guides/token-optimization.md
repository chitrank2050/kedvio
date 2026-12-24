---
title: "Context & Token Optimization Guide"
description: "Context & Token Optimization Guide usage, behavior and limits for the Kedvio CLI."
slug: "guides/token-optimization"
---

Kedvio provides client-specific guidance and opt-in output transformations. Reduction depends on the input and is not a provider-billing or answer-quality guarantee. This guide details how the optimization engines work, how to enable them for each client, and how Kedvio measures verified and estimated savings.

---

## The Dual Optimization Architecture

Different AI coding clients have fundamentally different execution environments:

| Client               | Runtime Architecture                                 | Kedvio Optimization Engine                                                                                                                                                 |
| :------------------- | :--------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Claude Code CLI**  | Interactive REPL with `PostToolUse` Bash hooks       | **Reactive Hook:** Intercepts large command stdout streams, folds repetitive logs, and encodes JSON arrays into compact TOON tables.                                       |
| **OpenCode CLI**     | Extensible client runtime with plugin event hooks    | **Plugin Middleware:** Deploys `kedvio-output-optimizer.js` to rewrite command responses in-flight before model ingestion.                                                 |
| **OpenAI Codex CLI** | Subprocess shell execution with instruction steering | **Proactive Steering:** Injects prefix rules into `~/.codex/AGENTS.md` and links `RTK.md` so the model proactively prefixes commands with `rtk` and runs `kedvio outline`. |

---

## 1. Proactive Optimization (Codex CLI)

### The Problem

Codex CLI executes shell commands directly in its subprocess environment and feeds stdout straight to the model. Because Codex lacks a post-tool output-rewriting hook, an external proxy or hook cannot silently alter tool responses after execution.

### The Mechanism

Kedvio optimizes Codex **proactively at the source** using **Instruction-Tier Steering**:

1. **`~/.codex/AGENTS.md`**: Kedvio maintains a managed instruction block that guides the agent to:
   - Prefix verbose commands (`cargo test`, `git status`, `vitest`, `pnpm`) with `rtk`.
   - Inspect symbol signatures using `kedvio outline <path>` before reading files over 150 lines.
   - Use `serena` or `codebase-memory` symbol lookups before broad codebase greps.
2. **`~/.codex/RTK.md`**: Provides the exact CLI command mapping table referenced by `@/Users/.../.codex/RTK.md`.

### Enabling Proactive Optimization

```bash
# Enable Codex proactive optimization
kedvio optimize enable --client codex

# Verify status
kedvio optimize status
```

---

## 2. Reactive Optimization (Claude Code & OpenCode)

### The Problem

Verbose test runners (e.g. `npm test`), build failures, and database queries often dump thousands of repetitive lines or bloated JSON arrays into the agent's context window, causing rapid context exhaustion and early auto-compaction.

### The Mechanism

Kedvio deploys bounded transient output processing that:

1. **Folds Repetitive Lines**: Collapses repeating failure logs (e.g., identical retry errors or progress loops) into compact counts (`... [42 repeated lines folded] ...`).
2. **Tabular TOON Encoding**: Converts only homogeneous flat scalar tables with safe headers when the result is smaller. The header is `[N]{columns}:` for a root array and `name[N]{columns}:` for an object whose only field `name` holds the array. Strings retain JSON quoting and escapes; nulls and scalar types remain distinct. Nested values, heterogeneous rows, duplicate keys, numbers whose serialized representation changes during parsing, and wrapper objects with sibling metadata retain their original output. This hook optimization is not a general reversible codec; `pack` does not use it.
3. **Reversible Breadcrumb Store**: Successful artifact storage persists raw outputs under `<Kedvio root>/artifacts/` (by default `~/Library/Application Support/Kedvio/artifacts/` on macOS). The agent receives a compact handle:

   ```text
   [output folded: 4,820 bytes -> 180 bytes. Run `kedvio expand 7a9f1c2d` to view full text]
   ```

If saving the original or its artifact metadata fails, the optimizer leaves client output unchanged rather than returning an unrecoverable replacement.

### Enabling Reactive Optimization

```bash
# Enable Claude Code Bash hook
kedvio optimize enable --client claude

# Enable OpenCode plugin
kedvio optimize enable --client opencode
```

---

## 3. Real-Time Telemetry & Savings Calculations

### Metrics Ledger (`metrics.jsonl`)

When enabled, Kedvio appends lightweight event entries to the local offline metrics ledger. Recording is best effort. On macOS, Kedvio can [stage opted-in events in private temporary storage](../concepts/storage-and-privacy.md) if the ledger is unwritable. If neither location is writable, commands continue without recording the event. The normal ledger is:

- `timestamp`: RFC-3339 event time.
- `source`: Tool or hook (`outline`, `optimizer`, `rtk`).
- `input_bytes`: Uncompressed payload size.
- `output_bytes`: Filtered/compacted payload size.
- `measured_input_tokens` and `measured_output_tokens`: optional provider-reported counts, when available; ordinary byte observations do not imply these fields are populated.

> [!NOTE]
> Prompts, file paths, command arguments, and secret keys never touch `metrics.jsonl`. Only byte counts and source identifiers are recorded.

### Estimated Cost Formula

Kedvio can show the list price of the tokens it trimmed. This is not a measured saving on your bill: prompt caching, extra turns and output tokens all change what you pay.
$$\text{List price} = \frac{\text{Tokens Saved}}{1{,}000{,}000} \times \text{Cost per 1M Tokens}$$

The default estimate uses **$3.00 per million tokens**, a configurable assumption rather than verified current provider pricing. You can customize this rate:

```bash
kedvio savings --cost-per-million 15.00
kedvio dashboard --cost-per-million 15.00
```

---

## 4. CLI Reference Table

| Command                                  | Action                                                    | Scope       |
| :--------------------------------------- | :-------------------------------------------------------- | :---------- |
| `kedvio optimize enable --client <name>` | Enables optimization for `claude`, `opencode`, or `codex` | Global      |
| `kedvio optimize disable`                | Removes hooks, plugins, and managed steering blocks       | Global      |
| `kedvio optimize status`                 | Reports configured mechanisms for supported clients       | Diagnostic  |
| `kedvio dashboard`                       | Launches interactive Ratatui TUI with live gauges         | Terminal UI |
| `kedvio savings`                         | Prints human-readable summary of local and RTK savings    | Reporting   |
| `kedvio savings --include-rtk`           | Integrates external RTK command compression metrics       | Reporting   |
| `kedvio outline <path>`                  | Emits lexical symbol outlines with approximate line spans | Core Tool   |
| `kedvio expand <id>`                     | Reverses an artifact handle to inspect raw tool output    | Inspection  |

## Qualified client mechanisms and shared encoding

The November 11 CLI acceptance records distinguish actual model-facing serialization from configuration status. Claude Code and OpenCode folding/retrieval are checked against a synthetic non-forwarding provider; Codex qualification checks delivery of managed guidance and makes no enforced-interception claim. The qualified fixture versions are Claude Code 2.1.285, OpenCode 1.18.34 and Codex CLI 0.160.0. Broader versions, real-provider billing and model answer quality remain unqualified.

The managed OpenCode plugin now calls the pinned core's bounded scalar-table encoder for JSON candidates rather than maintaining a second JavaScript encoder. Unsupported, malformed, oversized, failed or timed-out encoding leaves the JSON original. The helper accepts at most 256 KiB of UTF-8 input; the plugin caps captured output at 512 KiB and waits at most 250 ms. This bound is not a sub-5ms latency claim. Unpinned legacy plugin templates decline TOON encoding. Repetition folding remains separate; general lossless TOON for workspace packing is still deferred.

## Scoped latency acceptance

The approved warm Mac core-hook acceptance limits are p95 ≤10ms for passthrough and ≤50ms for durable transformations. Measurements use fixed synthetic inputs with metrics enabled/disabled, reused/distinct artifact IDs, three warm-ups and 50 samples per case. Exact original retrieval remains required before accepting transformed results; persistence is unchanged. This is a local acceptance contract, not a cold-cache, every-input, other-machine or native-client scheduling guarantee. The separate OpenCode 250ms helper deadline remains a fallback bound, not typical execution time.
