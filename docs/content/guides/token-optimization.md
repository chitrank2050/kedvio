# Context & Token Optimization Guide

Kedvio provides a dual-engine optimization architecture that reduces AI coding agent prompt and tool output tokens by 40% to 95%. This guide details how the optimization engines work, how to enable them for each client, and how Kedvio measures verified and estimated savings.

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

Kedvio deploys a native, sub-5ms transient hook that:

1. **Folds Repetitive Lines**: Collapses repeating failure logs (e.g., identical retry errors or progress loops) into compact counts (`... [42 repeated lines folded] ...`).
2. **Tabular TOON Encoding**: Converts only homogeneous flat scalar tables with safe headers when the result is smaller. Strings retain JSON quoting and escapes; nulls and scalar types remain distinct. Nested values, heterogeneous rows, duplicate keys, numbers whose serialized representation changes during parsing, and wrapper objects with sibling metadata retain their original output. This hook optimization is not a general reversible codec; `pack` does not use it.
3. **Reversible Breadcrumb Store**: Persists raw uncompressed outputs in `~/.kedvio/artifacts/` (or `~/Library/Application Support/Kedvio/artifacts/`). The agent receives a compact handle:

   ```text
   [output folded: 4,820 bytes -> 180 bytes. Run `kedvio expand 7a9f1c2d` to view full text]
   ```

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

When enabled, Kedvio appends lightweight event entries to the local offline metrics ledger. Recording is best-effort: unwritable state drops observations without affecting commands. Shared temporary files are never used for recording, automatic import, or reset:

- `timestamp`: RFC-3339 event time.
- `source`: Tool or hook (`outline`, `optimizer`, `rtk`).
- `input_bytes`: Uncompressed payload size.
- `output_bytes`: Filtered/compacted payload size.
- `measured_tokens`: Exact token counts when provided by client telemetry.

> [!NOTE]
> Prompts, file paths, command arguments, and secret keys never touch `metrics.jsonl`. Only byte counts and source identifiers are recorded.

### Dollar Savings Formula

Kedvio calculates estimated dollar savings based on the formula:
$$\text{USD Saved} = \frac{\text{Tokens Saved}}{1{,}000{,}000} \times \text{Cost per 1M Tokens}$$

The default cost basis is **$3.00 per million tokens** (standard input pricing for Claude 3.5 Sonnet). You can customize this rate:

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
| `kedvio optimize status`                 | Reports live status across all 3 supported clients        | Diagnostic  |
| `kedvio dashboard`                       | Launches interactive Ratatui TUI with live gauges         | Terminal UI |
| `kedvio savings`                         | Prints human-readable summary of local and RTK savings    | Reporting   |
| `kedvio savings --include-rtk`           | Integrates external RTK command compression metrics       | Reporting   |
| `kedvio outline <path>`                  | Emits lexical symbol outlines with approximate line spans | Core Tool   |
| `kedvio expand <id>`                     | Reverses an artifact handle to inspect raw tool output    | Inspection  |

## Qualified client mechanisms and shared encoding

The November 11 CLI acceptance records distinguish actual model-facing serialization from configuration status. Claude Code and OpenCode folding/retrieval are checked against a synthetic non-forwarding provider; Codex qualification checks delivery of managed guidance and makes no enforced-interception claim. See [CLI gap closure](../../evaluations/cli-gap-closure/acceptance.md) for exact versions, hashes and scope.

The managed OpenCode plugin now calls the pinned core's bounded scalar-table encoder for JSON candidates rather than maintaining a second JavaScript encoder. Unsupported, malformed, oversized, failed or timed-out encoding leaves the JSON original. The helper accepts at most 256 KiB of UTF-8 input; the plugin caps captured output at 512 KiB and waits at most 250 ms. This bound is not a sub-5ms latency claim. Unpinned legacy plugin templates decline TOON encoding. Repetition folding remains separate; general lossless TOON for workspace packing is still deferred.
