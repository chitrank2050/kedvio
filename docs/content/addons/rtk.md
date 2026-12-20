---
title: "RTK (Command Output Compression)"
description: "RTK (Command Output Compression) usage, behavior and limits for the Kedvio CLI."
slug: "addons/rtk"
---

[RTK](https://github.com/rtk-ai/rtk) is a standalone CLI utility that intelligently compacts verbose terminal command outputs (such as `cargo test`, `git status`, `pytest`, `npm test`) before your agent reads them into context.

---

## How Kedvio Integrates RTK

1. **Isolated Native Installation:** Kedvio downloads and pins a native Apple Silicon RTK binary into `~/Library/Application Support/Kedvio/tools/rtk/current/rtk` on macOS (or the explicit `KEDVIO_ROOT`).
2. **Transparent Command Rewriting:**
   - **Claude Code:** A native `PreToolUse` hook intercepts matching verbose shell commands and prefixes them with `rtk` (e.g. `cargo test` is executed as `rtk cargo test`).
   - **Codex & OpenCode:** Kedvio-managed client instructions recommend the `rtk` prefix. Fresh setup also initializes native RTK guidance or the OpenCode plugin when it would not overwrite an existing file.
3. **Bounded Hook Fallback:** The Claude rewrite hook leaves unsupported commands unchanged and declines rewriting when its RTK probe fails. This does not guarantee that every later filtered command execution succeeds or has sub-millisecond latency.
4. **Separate Aggregate Reporting:** `kedvio savings --include-rtk` explicitly requests RTK aggregate estimates; `kedvio dashboard` does so in the terminal dashboard. Command rewrite length is not output savings, and Kedvio does not import raw RTK history. `kedvio savings --include-rtk-commands` separately lists RTK's own commands read-only, labelled from fixed lists of programs and subcommands, never arguments, with a ranking by tokens saved. Commands that the installed RTK leaves out of its totals are listed but marked, and their tokens are not added to the ranking.

## Diagnostic limits

Filtering can omit details such as exact file/line locations. Run the underlying command directly when complete diagnostics, source text or whitespace matter. Kedvio cannot recover information removed by RTK before its own optimizer receives the result. On already compact filtered output, another optimizer may add no reduction while still adding execution time.

## Storage and upgrades

RTK manages its own local storage independently of Kedvio aggregate metrics. Newly deployed Kedvio wrappers preserve RTK defaults and an explicit `RTK_DB_PATH`; they do not redirect history to a shared `/tmp` database. Existing wrappers require an explicitly reviewed RTK repair to deploy this correction. Repair does not migrate or delete legacy shared history; inspect any legacy files deliberately.

Configuration initialization uses a disposable RTK database so setup does not alter existing RTK history. Ordinary RTK commands retain their configured storage behavior. Removal deletes native instruction/plugin files only when Kedvio recorded ownership and their contents are unchanged; pre-existing or customized files are preserved.
