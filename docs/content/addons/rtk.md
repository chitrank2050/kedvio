---
title: "RTK (Command Output Compression)"
description: "RTK (Command Output Compression) usage, behavior and limits for the Kedvio CLI."
slug: "addons/rtk"
---

[RTK](https://github.com/rtk-ai/rtk) is a standalone CLI utility that intelligently compacts verbose terminal command outputs (such as `cargo test`, `git status`, `pytest`, `npm test`) before your agent reads them into context.

---

## How Kedvio Integrates RTK

1. **Native Sandboxed Binary:** Kedvio downloads and pins a native Apple Silicon RTK binary into `~/.kedvio/tools/rtk/current/rtk`.
2. **Transparent Command Rewriting:**
   - **Claude Code:** A native `PreToolUse` hook intercepts matching verbose shell commands and prefixes them with `rtk` (e.g. `cargo test` is executed as `rtk cargo test`).
   - **Codex & OpenCode:** Managed rules in workspace `AGENTS.md` instruct the agent to prefix verbose CLI tools directly.
3. **Sub-Millisecond Fail-Open Execution:** If the RTK binary is missing, disabled, or encounters an internal execution error, the original command executes unmodified. The agent session is never interrupted.
4. **Local Metrics Accounting:** When metrics recording is enabled (`kedvio metrics enable`), Kedvio tracks input and output byte sizes. View savings anytime via `kedvio savings --include-rtk` or interactively in `kedvio dashboard`.

## Diagnostic limits

Filtering can omit details such as exact file/line locations. Run the underlying command directly when complete diagnostics, source text or whitespace matter. Kedvio cannot recover information removed by RTK before its own optimizer receives the result. On already compact filtered output, another optimizer may add no reduction while still adding execution time.
